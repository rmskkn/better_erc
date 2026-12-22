//! `HS-6` USB D+ pull-up doubled or missing

use super::pair_links::{MAX_HOPS, UsbPort, line_paths, usb_ports};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::names::Half;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Hs6;

static META: CheckMeta = CheckMeta {
    id: "HS-6",
    category: "HS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        MAX_HOPS,
        Param {
            name: "series_max",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistor that is still in series with the line, not a pull",
            choices: &[],
        },
        Param {
            name: "pull_max",
            default: 10e3,
            unit: "ohm",
            doc: "the largest resistor to a rail or a GPIO that counts as a pull-up of the line",
            choices: &[],
        },
        Param {
            name: "tolerance",
            default: 0.2,
            unit: "",
            doc: "how far a pull-up may be from the value the datasheet asks for, as a fraction of it",
            choices: &[],
        },
    ],
};

/// A resistor that holds a data line up
struct PullUp {
    part: PartId,
    ohms: f64,
    /// The net of the data line it is on
    line: NetId,
    /// The rail, or the net of the GPIO or transistor that switches it
    to: NetId,
}

/// What hangs on one data line between a transceiver and the far end
struct Loads {
    pull_ups: Vec<PullUp>,
    /// Nothing on the line that could hold it up unseen: a resistor without a value, a transistor, another IC
    clear: bool,
}

impl Check for Hs6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The resistors from the data lines of a USB transceiver to a rail, a GPIO or a transistor, against what its
    /// part data says of the D+ pull-up. A pull-up on D- makes a low-speed device, so a D+ pull-up is only missing
    /// where neither line has one.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut judged: BTreeSet<PinId> = BTreeSet::new();
        let mut out = Vec::new();
        for port in usb_ports(cx, cx.param(&META, "max_hops") as usize) {
            if port.lines.iter().any(|l| judged.contains(&l.pin)) {
                continue;
            }
            let Some(figure) = figure(cx, port.phy) else {
                continue;
            };
            let Some(wanted) = figure.typ else { continue };
            let finding = if wanted == 0.0 {
                doubled(cx, &port, figure)
            } else {
                missing(cx, &port, figure, wanted)
            };
            judged.extend(port.lines.iter().map(|l| l.pin));
            out.extend(finding);
        }
        out
    }
}

/// The external pull-up a transceiver asks for, 0 with one built in
fn figure<'a>(cx: &'a Ctx, part: PartId) -> Option<&'a Figure> {
    cx.part_data().get(part)?.data.figures.get("usb_pull_up")
}

/// What hangs on the lines of a port with this half
fn loads(cx: &Ctx, port: &UsbPort, half: Half) -> Loads {
    let b = cx.board();
    let power = cx.power();
    let series_max = cx.param(&META, "series_max");
    let pull_max = cx.param(&META, "pull_max");
    let max_hops = cx.param(&META, "max_hops") as usize;
    let nets: BTreeSet<NetId> = port
        .lines
        .iter()
        .filter(|l| l.half == half)
        .flat_map(|l| line_paths(cx, l.net, &[Mode::Logic], max_hops))
        .filter(|p| p.ohms.is_some_and(|o| o <= series_max))
        .map(|p| p.end)
        .collect();
    let mut out = Loads {
        pull_ups: Vec::new(),
        clear: true,
    };
    for &line in &nets {
        for edge in cx.conduction().edges_at(line) {
            let Element::Resistor(ohms) = edge.element else {
                continue;
            };
            let to = edge.far(line);
            let Some(ohms) = ohms else {
                out.clear = false;
                continue;
            };
            let holds_up = power.is_rail(to) || (!power.is_ground(to) && switched(cx, to));
            let new = out.pull_ups.iter().all(|p| p.part != edge.part);
            if ohms > series_max && ohms <= pull_max && holds_up && !nets.contains(&to) && new {
                out.pull_ups.push(PullUp {
                    part: edge.part,
                    ohms,
                    line,
                    to,
                });
            }
        }
        out.clear &= net_pins(b, line).all(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            part == port.phy
                || part == port.far
                || !cx.fitted(part)
                || class == PartClass::AnalogSwitch
                || !(class.is_ic() || class.is_transistor() || class == PartClass::Unknown)
        });
    }
    out
}

/// Whether a part that can hold a net up, an IC's output or a transistor, is on it
fn switched(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net).any(|p| {
        let part = b.pin(p).part;
        let class = cx.classes().get(part);
        cx.fitted(part) && (class.is_ic() || class.is_transistor())
    })
}

fn name(half: Half) -> &'static str {
    match half {
        Half::Pos => "D+",
        Half::Neg => "D-",
    }
}

/// `R1 (1.5 kΩ)`
fn valued(cx: &Ctx, pull: &PullUp) -> String {
    format!(
        "{} ({})",
        cx.board().part(pull.part).designator,
        format_si(pull.ohms, Unit::Ohm)
    )
}

/// The finding on external pull-ups at a transceiver with one built in
fn doubled(cx: &Ctx, port: &UsbPort, figure: &Figure) -> Option<Finding> {
    let b = cx.board();
    let mut pulls: Vec<(Half, PullUp)> = Vec::new();
    for half in [Half::Pos, Half::Neg] {
        pulls.extend(
            loads(cx, port, half)
                .pull_ups
                .into_iter()
                .map(|p| (half, p)),
        );
    }
    if pulls.is_empty() {
        return None;
    }
    let phy = &b.part(port.phy).designator;
    let what: Vec<String> = pulls
        .iter()
        .map(|(half, p)| {
            format!(
                "{} pulls {} up to {}",
                valued(cx, p),
                name(*half),
                b.net(p.to).name
            )
        })
        .collect();
    let mut finding = cx
        .finding(&META)
        .part(port.phy)
        .parts(pulls.iter().map(|(_, p)| p.part))
        .nets(pulls.iter().map(|(_, p)| p.line))
        .related_nets(pulls.iter().map(|(_, p)| p.to))
        .message(format!(
            "{phy} has its USB pull-up built in, but {}: the device cannot disconnect while the resistor stays on",
            what.join("; ")
        ))
        .fact(
            format!("{phy} D+ pull-up"),
            "built in",
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        );
    for (_, p) in &pulls {
        finding = finding.input(format!("{}.ohms", b.part(p.part).designator), p.ohms);
    }
    let parts = designators(cx, pulls.iter().map(|(_, p)| p.part));
    Some(finding.fix(format!("remove {parts}")).build())
}

/// The finding on a transceiver without the pull-up it asks for, or with one of another value
fn missing(cx: &Ctx, port: &UsbPort, figure: &Figure, wanted: f64) -> Option<Finding> {
    let b = cx.board();
    let plus = loads(cx, port, Half::Pos);
    let minus = loads(cx, port, Half::Neg);
    let allowed = cx.param(&META, "tolerance") * wanted;
    let right = plus
        .pull_ups
        .iter()
        .any(|p| (p.ohms - wanted).abs() <= allowed);
    if right || !minus.pull_ups.is_empty() || !plus.clear || !minus.clear {
        return None;
    }
    let phy = &b.part(port.phy).designator;
    let asks = format_si(wanted, Unit::Ohm);
    let message = if plus.pull_ups.is_empty() {
        format!(
            "{phy} has no USB D+ pull-up built in and nothing pulls the line up: a host never sees the device"
        )
    } else {
        let values: Vec<String> = plus.pull_ups.iter().map(|p| valued(cx, p)).collect();
        format!(
            "{phy} needs {asks} from USB D+ to 3.3 V, but the pull-up is {}",
            values.join(", ")
        )
    };
    let finding = cx
        .finding(&META)
        .part(port.phy)
        .parts(plus.pull_ups.iter().map(|p| p.part))
        .nets(
            port.lines
                .iter()
                .filter(|l| l.half == Half::Pos)
                .map(|l| l.net),
        )
        .message(message)
        .fact(
            format!("{phy} D+ pull-up"),
            &asks,
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        )
        .input("usb_pull_up", wanted)
        .fix(format!(
            "{asks} from D+ to 3.3 V, switched by a GPIO or by VBUS so that it is on only while the host is there"
        ));
    Some(finding.build())
}

inventory::submit!(Registered(&Hs6));

#[cfg(test)]
mod tests {
    #[test]
    fn pull_ups_against_the_datasheet() {
        // U1 has one built in and R1 beside it, U3 needs one and has none, U4 has 10 kΩ in its place. Right: U2
        // with the built-in one alone, U5 with 1.5 kΩ to the rail, U6 with 1.5 kΩ to its GPIO
        let found = crate::testing::fingerprints(&super::Hs6, "hs-6_usb_pull_up");
        assert_eq!(
            found,
            [
                "HS-6:net /U1_DP|part R1|part U1",
                "HS-6:net /U3_DP|part U3",
                "HS-6:net /U4_DP|part R2|part U4",
            ],
            "{found:?}"
        );
    }
}
