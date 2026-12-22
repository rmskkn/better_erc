//! `SER-18` SPI chip select shared by two slaves, or a slave whose MISO does not tri-state on a shared MISO

use super::spi_lines::{SpiSlave, signal_lines, spi_slaves};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeMap;

pub struct Ser18;

static META: CheckMeta = CheckMeta {
    id: "SER-18",
    category: "SER",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Ser18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Slaves with one chip select, one clock and one MISO between them, which all answer at once; and a logic part
    /// that drives a slave's MISO all the time. A daisy chain, or slaves that answer on lines of their own, share a
    /// chip select on purpose, as do slaves told apart by address pins.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let slaves = spi_slaves(cx);
        let mut out = shared_selects(cx, &slaves);
        out.extend(always_driven(cx, &slaves));
        out
    }
}

/// A slave with the nets of its bus lines
struct Lines<'s> {
    slave: &'s SpiSlave,
    select: PinId,
    selects: Vec<NetId>,
    clocks: Vec<NetId>,
    outputs: Vec<NetId>,
}

fn meet(a: &[NetId], b: &[NetId]) -> bool {
    a.iter().any(|n| b.contains(n))
}

impl Lines<'_> {
    fn fights(&self, other: &Lines) -> bool {
        self.slave.part != other.slave.part
            && meet(&self.selects, &other.selects)
            && meet(&self.clocks, &other.clocks)
            && meet(&self.outputs, &other.outputs)
    }
}

/// Whether the part has address pins, by which several of its kind share a chip select
fn is_addressed(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    b.part(part).pins.iter().any(|p| {
        cx.pins().what(*p) == Some(PinUse::Address)
            || matches!(b.pin(*p).name.as_str(), "A0" | "AD0" | "ADDR0")
    })
}

fn shared_selects(cx: &Ctx, slaves: &[SpiSlave]) -> Vec<Finding> {
    let drives = |p: &PinId| cx.pins().drive(*p) != Some(Drive::OpenDrain);
    let mut groups: Vec<Vec<Lines>> = Vec::new();
    for slave in slaves.iter().filter(|s| !is_addressed(cx, s.part)) {
        let outputs: Vec<PinId> = slave.outputs.iter().copied().filter(drives).collect();
        for select in &slave.selects {
            let lines = Lines {
                slave,
                select: *select,
                selects: signal_lines(cx, &[*select]),
                clocks: signal_lines(cx, &slave.clocks),
                outputs: signal_lines(cx, &outputs),
            };
            let fighting = groups
                .iter()
                .position(|g| g.iter().any(|other| other.fights(&lines)));
            match fighting {
                Some(i) => groups[i].push(lines),
                None => groups.push(vec![lines]),
            }
        }
    }
    groups
        .iter()
        .filter(|g| g.len() > 1)
        .filter_map(|g| shared_select(cx, g))
        .collect()
}

/// The finding on slaves that answer together
fn shared_select(cx: &Ctx, group: &[Lines]) -> Option<Finding> {
    let b = cx.board();
    let [first, second, ..] = group else {
        return None;
    };
    let net = connected(cx, first.select)?;
    let miso = first.outputs.iter().find(|n| second.outputs.contains(n))?;
    let who = designators(cx, group.iter().map(|l| l.slave.part));
    let mut f = cx
        .finding(&META)
        .net(net)
        .parts(group.iter().map(|l| l.slave.part))
        .related_nets([*miso])
        .message(format!(
            "{who} share the chip select {} and the data line {}: they answer at the same time and their outputs drive against each other",
            b.net(net).name,
            b.net(*miso).name
        ))
        .fix("a chip select of its own for each slave");
    for line in group {
        if let Some(what) = cx.pins().get(line.select).and_then(|p| p.what.as_ref()) {
            f = f.fact(
                pin_list(cx, &[line.select]),
                "active-low chip select",
                what.source.clone(),
            );
        }
    }
    Some(f.build())
}

/// Outputs of logic parts without an output enable on the MISO of a slave
fn always_driven(cx: &Ctx, slaves: &[SpiSlave]) -> Vec<Finding> {
    let b = cx.board();
    // The slaves that answer on each net
    let mut answers: BTreeMap<NetId, Vec<PartId>> = BTreeMap::new();
    for slave in slaves {
        for net in slave.outputs.iter().filter_map(|p| connected(cx, *p)) {
            answers.entry(net).or_default().push(slave.part);
        }
    }
    let mut out = Vec::new();
    for (net, parts) in answers {
        if cx.power().is_power_net(net) {
            continue;
        }
        let drivers: Vec<PinId> = net_pins(b, net)
            .filter(|p| {
                let part = b.pin(*p).part;
                cx.fitted(part)
                    && matches!(cx.classes().get(part), PartClass::Logic { .. })
                    && cx.pins().drive(*p) == Some(Drive::PushPull)
                    && cx
                        .pins()
                        .of_part(cx.view(), part, |u| {
                            matches!(u, PinUse::OutputEnable { .. })
                        })
                        .next()
                        .is_none()
            })
            .collect();
        for pin in drivers {
            let Some(drive) = cx.pins().get(pin).and_then(|p| p.drive.as_ref()) else {
                continue;
            };
            out.push(
                cx.finding(&META)
                    .net(net)
                    .pin(pin)
                    .related_parts(parts.iter().copied())
                    .message(format!(
                        "{} drives {} all the time, and {} answers on the same line: the two outputs drive against each other",
                        pin_list(cx, &[pin]),
                        b.net(net).name,
                        designators(cx, parts.iter().copied())
                    ))
                    .fact(b.pin_name(pin), "push-pull output", drive.source.clone())
                    .fix("a tri-state buffer (74LVC1G125) enabled by this part's chip select, or a data line of its own")
                    .build(),
            );
        }
    }
    out
}

inventory::submit!(Registered(&Ser18));

#[cfg(test)]
mod tests {
    #[test]
    fn shared_chip_selects() {
        // U2 and U3 share all lines, U8 is a shift register on their MISO. Right: the chain U4, U5, U6 and U7 with
        // a data line each, U10 behind the tri-state buffer U9
        let found = crate::testing::fingerprints(&super::Ser18, "ser-18_shared_chip_select");
        assert_eq!(
            found,
            [
                "SER-18:net /CS_AB|part U2|part U3",
                "SER-18:net /SPI_MISO|pin U8.9",
            ],
            "{found:?}"
        );
    }
}
