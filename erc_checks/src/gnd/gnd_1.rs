//! `GND-1` Split grounds without an isolated circuit

use super::designators;
use super::isolation::Isolation;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_parts, part_nets};
use erc_analysis::power::PowerSignal;
use erc_analysis::power_tree::ConverterKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Gnd1;

static META: CheckMeta = CheckMeta {
    id: "GND-1",
    category: "GND",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "min_parts",
        default: 2.0,
        unit: "parts",
        doc: "fewest fitted parts on a ground, those that join it to another left out, to count it as a ground of its own and not a sense line",
        choices: &[],
    }],
};

impl Check for Gnd1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The named grounds of one domain, where there are several: a net tie, 0 Ω, ferrite or the like joins them, or
    /// an IC with ground pins on both, and no barrier part keeps them apart. Chassis and earth are no split ground,
    /// and grounds that nothing joins are GND-3's. The local ground of one regulator is no split either.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let isolation = Isolation::of(cx);
        let mut out = Vec::new();
        for domain in isolation.undivided(cx) {
            let joining: BTreeSet<PartId> = isolation
                .joints
                .iter()
                .filter(|(_, grounds)| !grounds.is_disjoint(&domain))
                .map(|(part, _)| *part)
                .collect();
            let grounds: Vec<NetId> = domain
                .into_iter()
                .filter(|n| is_ground_of_its_own(cx, *n, &joining))
                .filter(|n| !is_regulator_ground(cx, *n, &isolation))
                .collect();
            if grounds.len() < 2 {
                continue;
            }
            let between: BTreeSet<PartId> = isolation
                .joints
                .iter()
                .filter(|(_, on)| on.iter().filter(|g| grounds.contains(g)).count() > 1)
                .map(|(part, _)| *part)
                .collect();
            // Joined through the chassis or a sense line alone
            let shown = if between.is_empty() { joining } else { between };
            let names: Vec<&str> = grounds.iter().map(|n| b.net(*n).name.as_str()).collect();
            out.push(
                cx.finding(&META)
                    .nets(grounds)
                    .related_parts(shown.iter().copied())
                    .message(format!(
                        "{} are split but not isolated from each other, joined by {}: every signal between their sides returns through that joint instead of under its own trace",
                        and_list(&names),
                        designators(cx, shown)
                    ))
                    .fix("one ground net and one plane, with the analog and the digital parts in areas of their own; split only across an isolation barrier (Ott, Electromagnetic Compatibility Engineering, 17.1 to 17.4, pages 660 to 669; TI SLYT512, pages 1 and 2)")
                    .build(),
            );
        }
        out
    }
}

/// A ground somebody named, with enough parts on it besides `joining` to be more than a sense line
fn is_ground_of_its_own(cx: &Ctx, net: NetId, joining: &BTreeSet<PartId>) -> bool {
    let named = cx.power().grounds.get(&net).is_some_and(|g| {
        g.signals
            .iter()
            .any(|s| s.value != PowerSignal::GroundPin && s.value != PowerSignal::PowerPin)
    });
    let parts = net_parts(cx.board(), &[net])
        .into_iter()
        .filter(|p| cx.fitted(*p) && !joining.contains(p))
        .count();
    named && parts as f64 >= cx.param(&META, "min_parts")
}

/// Whether a ground is the local one of a single regulator, as its datasheet asks for: the regulator and its own parts
/// alone are on it, and one joint takes it to the ground of the regulator's other pins
fn is_regulator_ground(cx: &Ctx, ground: NetId, isolation: &Isolation) -> bool {
    let b = cx.board();
    let on: BTreeSet<PartId> = net_parts(b, &[ground])
        .into_iter()
        .filter(|p| cx.fitted(*p))
        .collect();
    let mut regulators = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| !matches!(c.kind, ConverterKind::LoadSwitch | ConverterKind::Charger))
        .map(|c| c.part)
        .filter(|p| on.contains(p));
    let Some(regulator) = regulators.next() else {
        return false;
    };
    if regulators.any(|p| p != regulator) {
        return false;
    }
    let pins = part_nets(b, regulator);
    let ties: BTreeMap<PartId, &BTreeSet<NetId>> = isolation
        .joints
        .iter()
        .filter(|(part, grounds)| *part != regulator && grounds.contains(&ground))
        .map(|(part, grounds)| (*part, grounds))
        .collect();
    let one_joint = ties.len() <= 1
        && ties.values().all(|grounds| {
            let mut far = grounds.iter().filter(|g| **g != ground);
            far.all(|g| pins.contains(g))
        });
    one_joint
        && on
            .iter()
            .filter(|p| **p != regulator && !ties.contains_key(p))
            .all(|p| serves(cx, *p, &pins, &mut BTreeSet::from([ground])))
}

/// Whether a part is a passive one of the regulator with these nets: its other end is on a pin of the regulator, or on
/// a net that leads to more such parts and nowhere else (the middle of a compensation network)
fn serves(cx: &Ctx, part: PartId, pins: &BTreeSet<NetId>, seen: &mut BTreeSet<NetId>) -> bool {
    let class = cx.classes().get(part);
    let passive = class.is_resistor()
        || class.is_thermistor()
        || class.is_capacitor()
        || class == PartClass::TestPoint;
    passive
        && part_nets(cx.board(), part).into_iter().all(|net| {
            if pins.contains(&net) || !seen.insert(net) {
                return true;
            }
            !cx.power().is_power_net(net)
                && net_parts(cx.board(), &[net])
                    .into_iter()
                    .filter(|p| cx.fitted(*p))
                    .all(|p| serves(cx, p, pins, seen))
        })
}

inventory::submit!(Registered(&Gnd1));

#[cfg(test)]
mod tests {
    #[test]
    fn split_grounds() {
        // NT1 joins AGND to GND. Not reported: GND_ISO behind U1, GND_K with one part, CHASSIS behind R3
        assert_eq!(
            crate::testing::fingerprints(&super::Gnd1, "gnd-1_split_grounds"),
            ["GND-1:net AGND|net GND"]
        );
    }

    #[test]
    fn local_ground_of_one_regulator_is_no_split() {
        // Quiet: AGND_1 of U1 with its divider, soft start and compensation, joined by NT1. Reported: AGND_2 with the
        // sensor U4 on it beside U2, AGND_3 of U3 joined at two points
        assert_eq!(
            crate::testing::fingerprints(&super::Gnd1, "gnd-1_regulator_grounds"),
            ["GND-1:net AGND_2|net AGND_3|net GND"]
        );
    }

    #[test]
    fn isolated_grounds_are_no_split() {
        for schematic in [
            "gnd-4_net_across_barrier",
            "gnd-5_parts_across_barrier",
            "i2c-18_isolated_segment",
        ] {
            assert_eq!(
                crate::testing::fingerprints(&super::Gnd1, schematic),
                Vec::<String>::new(),
                "{schematic}"
            );
        }
    }
}
