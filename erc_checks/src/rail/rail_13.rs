//! `RAIL-13` Boost converter output not isolated when disabled

use crate::bkf::bkf_4_reverse::{Backfed, backfed, stated};
use crate::losses::rail_of;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::{NetId, PartId, Provenance};
use std::collections::BTreeSet;

pub struct Rail13;

static META: CheckMeta = CheckMeta {
    id: "RAIL-13",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// What joins the output of a disabled boost converter to its input
struct Path {
    /// The inductors and diodes, empty for a rectifier inside the part
    parts: BTreeSet<PartId>,
    source: Provenance,
}

impl Check for Rail13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The boost converters whose output is off while their input is on, with something on the output that takes power
    /// then: those with a diode outside the part, and those whose part data says that they leave the input connected
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Boost)
            .filter_map(|c| {
                let (input, output) = (c.power_input?, c.output?);
                let path = path(cx, c, input, output)?;
                let mut fed = backfed(cx, c.part, output, input)?;
                fed.takers.retain(|part| !switched(cx, *part));
                (!fed.takers.is_empty()).then(|| finding(cx, c, &path, &fed))
            })
            .collect()
    }
}

/// A load switch behind the converter keeps the output off its load
fn switched(cx: &Ctx, part: PartId) -> bool {
    cx.power_tree()
        .of_part(part)
        .any(|c| c.kind == ConverterKind::LoadSwitch)
}

fn path(cx: &Ctx, c: &Converter, input: NetId, output: NetId) -> Option<Path> {
    let node = c.switch_node?;
    let supply = rail_of(cx, input, Some(c.part));
    let at_node = || cx.conduction().edges_at(node);
    let inductors: BTreeSet<PartId> = at_node()
        .filter(|e| e.element == Element::Inductor && supply.contains(&e.far(node)))
        .map(|e| e.part)
        .collect();
    if inductors.is_empty() {
        return None;
    }
    let diodes: BTreeSet<PartId> = at_node()
        .filter(|e| e.element == Element::Diode && e.a == node && e.b == output)
        .map(|e| e.part)
        .collect();
    if !diodes.is_empty() {
        return Some(Path {
            parts: inductors.union(&diodes).copied().collect(),
            source: Provenance::Derived {
                rule: "an inductor and a diode in series".to_owned(),
            },
        });
    }
    let entry = cx.part_data().get(c.part)?;
    let disconnect = entry.data.load_disconnect.as_ref()?;
    (!disconnect.is).then(|| Path {
        parts: inductors,
        source: stated(disconnect),
    })
}

fn finding(cx: &Ctx, c: &Converter, path: &Path, fed: &Backfed) -> Finding {
    let b = cx.board();
    let why = &fed.why.value;
    let (off, on) = (&b.net(why.off).name, &b.net(why.on).name);
    cx.finding(&META)
        .part(c.part)
        .nets([why.off, why.on])
        .related_parts(path.parts.iter().copied())
        .related_parts(fed.takers.iter().copied())
        .related_parts(why.parts(b))
        .related_pins(why.pins())
        .message(format!(
            "{off} is meant to be off when {}, but {} still joins it to {on}: {} gets the input voltage less a diode drop",
            why.reason(b),
            designators(cx, path.parts.iter().copied().chain([c.part])),
            designators(cx, fed.takers.iter().copied()),
        ))
        .fact(
            format!("{off} off while {on} is on"),
            &why.state,
            fed.why.source.clone(),
        )
        .fact("path while disabled", "input to output", path.source.clone())
        .input("state", &why.state)
        .fix("a boost converter that disconnects its load while it is disabled, or a load switch behind it")
        .build()
}

inventory::submit!(Registered(&Rail13));

#[cfg(test)]
mod tests {
    #[test]
    fn disabled_boost_converters() {
        // U1 is switched off by U9 with a diode from its inductor to the output. Right: U2 (disconnects its load), U3
        // (always on), U4 (a load switch behind it), U5 (its rectifier inside and no part data)
        let found = crate::testing::fingerprints(&super::Rail13, "rail-13_disabled_boost");
        assert_eq!(found, ["RAIL-13:net +3V7|net +5V_A|part U1"], "{found:?}");
    }
}
