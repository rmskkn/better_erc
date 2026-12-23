//! `DBG-15` Board revision and variant not readable by firmware

use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{NetId, PartId, PinId, VariantId, View};
use std::collections::{BTreeMap, BTreeSet};

pub struct Dbg15;

static META: CheckMeta = CheckMeta {
    id: "DBG-15",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

impl Check for Dbg15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two assembly variants that differ in an IC an MCU drives and gets no answer from, with no strap or divider on
    /// a pin of that MCU that differs with it. All variants are read, whichever is checked; a design with one variant
    /// has the base design as the other build.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut builds: Vec<View> = (0..b.variants.len())
            .map(|i| b.view(Some(VariantId::from_index(i))))
            .collect();
        if builds.len() == 1 {
            builds.insert(0, b.view(None));
        }
        if builds.len() < 2 {
            return Vec::new();
        }
        cx.components()
            .filter(|part| cx.classes().get(*part).is_programmable())
            .filter_map(|mcu| unreadable(cx, mcu, &builds))
            .collect()
    }
}

/// Two builds that differ in ICs an MCU drives, and those with the pins that drive them
struct Pair {
    builds: (usize, usize),
    parts: BTreeMap<PartId, BTreeSet<PinId>>,
}

fn unreadable(cx: &Ctx, mcu: PartId, builds: &[View]) -> Option<Finding> {
    let served = served(cx, mcu);
    let marks = marks(cx, mcu);
    let mut pairs = Vec::new();
    for (i, x) in builds.iter().enumerate() {
        for (j, y) in builds.iter().enumerate().skip(i + 1) {
            if !(x.fitted(mcu) && y.fitted(mcu)) {
                continue;
            }
            let told = |part: &PartId| {
                x.fitted(*part) != y.fitted(*part)
                    || x.fitted(*part) && x.value_text(*part) != y.value_text(*part)
            };
            if marks.iter().any(told) {
                continue;
            }
            let parts: BTreeMap<PartId, BTreeSet<PinId>> = served
                .iter()
                .filter(|(part, _)| x.fitted(**part) != y.fitted(**part))
                .map(|(part, pins)| (*part, pins.clone()))
                .collect();
            if !parts.is_empty() {
                pairs.push(Pair {
                    builds: (i, j),
                    parts,
                });
            }
        }
    }
    (!pairs.is_empty()).then(|| finding(cx, mcu, builds, &pairs))
}

/// The nets of an MCU's port pins, with those pins
fn ports(cx: &Ctx, mcu: PartId) -> BTreeMap<NetId, PinId> {
    let b = cx.board();
    b.part(mcu)
        .pins
        .iter()
        .filter(|pin| {
            cx.pins().what(**pin) == Some(PinUse::Gpio)
                || cx.pins().drive(**pin) == Some(Drive::Bidirectional)
        })
        .filter_map(|pin| Some((b.pin(*pin).net?, *pin)))
        .filter(|(net, _)| !cx.power().is_power_net(*net))
        .collect()
}

/// The ICs, fitted or not, whose pins on the MCU's nets are inputs, all of them, with the MCU's pins there. Firmware
/// can ask a part that answers whether it is there.
fn served(cx: &Ctx, mcu: PartId) -> BTreeMap<PartId, BTreeSet<PinId>> {
    let b = cx.board();
    let mut out: BTreeMap<PartId, BTreeSet<PinId>> = BTreeMap::new();
    let mut answers = BTreeSet::new();
    for (net, port) in ports(cx, mcu) {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            let class = cx.classes().get(part);
            if part == mcu || !class.is_ic() || class.is_programmable() {
                continue;
            }
            if cx.pins().drive(pin) == Some(Drive::Input) {
                out.entry(part).or_default().insert(port);
            } else {
                answers.insert(part);
            }
        }
    }
    out.retain(|part, _| !answers.contains(part));
    out
}

/// The resistors and jumpers, fitted or not, from the MCU's nets to a rail or a ground
fn marks(cx: &Ctx, mcu: PartId) -> BTreeSet<PartId> {
    let b = cx.board();
    ports(cx, mcu)
        .into_keys()
        .flat_map(|net| net_pins(b, net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| {
            let class = cx.classes().get(*part);
            (class.is_resistor() || class.is_dc_tie())
                && b.part(*part)
                    .pins
                    .iter()
                    .filter_map(|p| b.pin(*p).net)
                    .any(|net| cx.power().is_power_net(net))
        })
        .collect()
}

fn finding(cx: &Ctx, mcu: PartId, builds: &[View], pairs: &[Pair]) -> Finding {
    let who = designators(cx, [mcu]);
    let name = |i: usize| match builds[i].variant_name() {
        Some(name) => format!("`{name}`"),
        None => "the base design".to_owned(),
    };
    let told: Vec<String> = pairs
        .iter()
        .map(|pair| {
            let (x, y) = pair.builds;
            format!(
                "{} and {} differ in {}",
                name(x),
                name(y),
                designators(cx, pair.parts.keys().copied())
            )
        })
        .collect();
    let mut f = cx.finding(&META).part(mcu);
    for (part, pins) in pairs.iter().flat_map(|pair| &pair.parts) {
        f = f.related_parts([*part]).related_pins(pins.iter().copied());
    }
    f.message(format!(
        "{}, driven by {who}, and no strap or divider on a pin of {who} differs with them: the firmware cannot tell which build it runs on",
        and_list(&told)
    ))
    .fix("a resistor on a free pin that only one of the builds fits, or a divider on an ADC pin with a value per build")
    .candidate()
    .build()
}

inventory::submit!(Registered(&Dbg15));

#[cfg(test)]
mod tests {
    #[test]
    fn builds_that_look_the_same() {
        // U1 enables U2, which only one build has. Right: U3 the same with a strap that goes with it, U5 with a
        // sensor on its I2C bus that it can ask for
        let found = crate::testing::fingerprints(&super::Dbg15, "dbg-15_builds");
        assert_eq!(found, ["DBG-15:part U1"], "{found:?}");
    }
}
