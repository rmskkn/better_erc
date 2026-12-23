//! `SER-22` 1-Wire with parasitically powered devices and only a weak pull-up

use crate::lvl::level_links::Network;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::OneWire;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser22;

static META: CheckMeta = CheckMeta {
    id: "SER-22",
    category: "SER",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// A 1-Wire device that has the data line as its only supply
struct Parasite<'c> {
    part: PartId,
    data_pin: PinId,
    needs: &'c OneWire,
    source: Provenance,
    /// The line's voltage at the device while it takes its highest current
    volts: f64,
    /// The level and resistance of the pull-ups the device sees
    pull_up: (f64, f64),
}

impl Check for Ser22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The 1-Wire lines with devices whose supply pin is on a ground, where the pull-ups cannot hold the line up at
    /// the current of one device's conversion. Quiet where a transistor or switch leads from the line to anywhere but
    /// a ground, where an IC other than the devices and their controller is on it, or without a controller on the
    /// board: a strong pull-up may be there.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut lines: BTreeMap<BTreeSet<NetId>, Vec<Parasite>> = BTreeMap::new();
        for (part, entry) in &cx.part_data().entries {
            let Some(needs) = &entry.data.one_wire else {
                continue;
            };
            let source = Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            };
            if let Some((nets, parasite)) = starved(cx, *part, needs, source) {
                lines.entry(nets).or_default().push(parasite);
            }
        }
        lines
            .iter()
            .filter_map(|(nets, parasites)| finding(cx, nets, parasites))
            .collect()
    }
}

/// A device without a supply of its own that the pull-ups of its line cannot feed, with the nets of the line
fn starved<'c>(
    cx: &Ctx,
    part: PartId,
    needs: &'c OneWire,
    source: Provenance,
) -> Option<(BTreeSet<NetId>, Parasite<'c>)> {
    let b = cx.board();
    if let Some(supply) = &needs.supply {
        let pins = named_pins(cx.view(), part, std::slice::from_ref(supply));
        let grounded = |p: &PinId| b.pin(*p).net.is_some_and(|n| cx.power().is_ground(n));
        if pins.is_empty() || !pins.iter().all(grounded) {
            return None;
        }
    }
    let data_pin = *named_pins(cx.view(), part, std::slice::from_ref(&needs.data)).first()?;
    let net = b.pin(data_pin).net?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let network = Network::around(cx, net)?;
    if may_pull_hard(cx, &network.nets) {
        return None;
    }
    let pull_up = network.level_with(cx, None, net, &|rail| cx.power_tree().volts(rail))?;
    let volts = pull_up.0 - needs.current * pull_up.1;
    (volts < needs.volts_min).then(|| {
        (
            network.nets.iter().copied().collect(),
            Parasite {
                part,
                data_pin,
                needs,
                source,
                volts: volts.max(0.0),
                pull_up,
            },
        )
    })
}

/// Whether something on the line may be a strong pull-up, or nothing on it is known to be the controller
fn may_pull_hard(cx: &Ctx, nets: &[NetId]) -> bool {
    let b = cx.board();
    let switched = nets.iter().any(|net| {
        cx.conduction().edges_at(*net).any(|e| {
            matches!(
                e.element,
                Element::Transistor { .. }
                    | Element::Switch
                    | Element::PassGate
                    | Element::Buffered
                    | Element::Isolated
            ) && !cx.power().is_ground(e.far(*net))
        })
    });
    let parts: BTreeSet<PartId> = nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p))
        .collect();
    let programmable = |p: &PartId| cx.classes().get(*p).is_programmable();
    let one_wire = |p: &PartId| {
        cx.part_data()
            .get(*p)
            .is_some_and(|entry| entry.data.one_wire.is_some())
    };
    let other_ic = parts
        .iter()
        .any(|p| cx.classes().get(*p).is_ic() && !programmable(p) && !one_wire(p));
    switched || other_ic || !parts.iter().any(programmable)
}

fn finding(cx: &Ctx, nets: &BTreeSet<NetId>, parasites: &[Parasite]) -> Option<Finding> {
    let b = cx.board();
    let worst = parasites
        .iter()
        .min_by(|x, y| x.volts.total_cmp(&y.volts))?;
    let line = b.pin(worst.data_pin).net?;
    let (rail, ohms) = worst.pull_up;
    let names: Vec<String> = parasites
        .iter()
        .map(|p| {
            let designator = &b.part(p.part).designator;
            match &p.needs.supply {
                Some(supply) => format!("{designator} ({supply} on ground)"),
                None => designator.clone(),
            }
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .net(line)
        .parts(parasites.iter().map(|p| p.part))
        .related_nets(nets.iter().copied())
        .message(format!(
            "The 1-Wire line {} is the only supply of {}, and its pull-up of {} to {} leaves {} at the {} that {} takes in a conversion or a memory write: it needs {}",
            b.net(line).name,
            and_list(&names),
            format_si(ohms, Unit::Ohm),
            format_si(rail, Unit::Volt),
            format_si((worst.volts * 100.0).round() / 100.0, Unit::Volt),
            format_si(worst.needs.current, Unit::Ampere),
            designators(cx, [worst.part]),
            format_si(worst.needs.volts_min, Unit::Volt),
        ))
        .input("pull_up", ohms)
        .input("volts", rail)
        .fix("a third wire that supplies the devices, or a P-channel MOSFET from the rail to the line that the controller turns on for the length of a conversion; a port that drives the line high in that time does the same if it holds the voltage at this current");
    for p in parasites {
        let name = &b.part(p.part).designator;
        f = f
            .fact(
                format!("{name} current without a supply"),
                format!(
                    "{} ({})",
                    format_si(p.needs.current, Unit::Ampere),
                    p.needs.doc
                ),
                p.source.clone(),
            )
            .input(format!("{name}.current"), p.needs.current)
            .input(format!("{name}.volts_min"), p.needs.volts_min);
    }
    Some(f.build())
}

inventory::submit!(Registered(&Ser22));

#[cfg(test)]
mod tests {
    #[test]
    fn devices_fed_by_the_line() {
        // U2 and U3 have only R1. Right: U4 with its own supply, U5 on a line with the P-channel MOSFET Q1
        let found = crate::testing::fingerprints(&super::Ser22, "ser-22_parasitic_power");
        assert_eq!(found, ["SER-22:net /TEMP_BUS|part U2|part U3"], "{found:?}");
    }
}
