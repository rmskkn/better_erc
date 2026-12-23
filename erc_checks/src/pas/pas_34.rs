//! `PAS-34` Ferrite bead where an inductance is needed

use super::paspower_circuit::{bead_codes, switches};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pas34;

static META: CheckMeta = CheckMeta {
    id: "PAS-34",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["DEC-4"],
    params: &[],
};

impl Check for Pas34 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Beads that take the place of a converter's inductor, then parts whose value is an inductance and whose order
    /// code is a bead
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let stages: Vec<Stage> = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| switches(c))
            .filter_map(|c| stage(cx, c))
            .collect();
        let told: BTreeSet<PartId> = stages.iter().map(|s| s.bead).collect();
        let mislabelled = cx
            .view()
            .fitted_components()
            .filter(|p| cx.classes().get(*p) == PartClass::Inductor && !told.contains(p))
            .filter_map(|p| stated_inductance(cx, p));
        stages
            .iter()
            .map(|s| in_stage(cx, s))
            .chain(mislabelled)
            .collect()
    }
}

/// A bead alone between a converter's switching node and a rail
struct Stage {
    converter: PartId,
    bead: PartId,
    node: NetId,
    rail: NetId,
}

/// `None` with an inductor at the switching node: a bead beside one slows edges or feeds a snubber
fn stage(cx: &Ctx, c: &Converter) -> Option<Stage> {
    let node = c.switch_node?;
    let is_bead = |part: PartId| match cx.classes().get(part) {
        PartClass::FerriteBead => true,
        PartClass::Inductor => !bead_codes(cx, part).is_empty(),
        _ => false,
    };
    let windings: Vec<_> = cx
        .conduction()
        .edges_at(node)
        .filter(|e| matches!(e.element, Element::Inductor | Element::Ferrite))
        .collect();
    if !windings.iter().all(|e| is_bead(e.part)) {
        return None;
    }
    let edge = windings.iter().find(|e| cx.power().is_rail(e.far(node)))?;
    Some(Stage {
        converter: c.part,
        bead: edge.part,
        node,
        rail: edge.far(node),
    })
}

fn in_stage(cx: &Ctx, s: &Stage) -> Finding {
    let b = cx.board();
    let name = &b.part(s.bead).designator;
    let who = &b.part(s.converter).designator;
    cx.finding(&META)
        .parts([s.bead, s.converter])
        .related_nets([s.node, s.rail])
        .message(format!(
            "{name} between the switching node {} of {who} and {} is a ferrite bead: it saturates and turns the ripple current into heat instead of storing its energy",
            b.net(s.node).name,
            b.net(s.rail).name,
        ))
        .fact(
            format!("{name} is a ferrite bead"),
            kind_text(cx, s.bead),
            kind_source(cx, s.bead),
        )
        .fix("a power inductor of the value the converter's datasheet asks for, with a saturation current above the peak current")
        .build()
}

/// What says that a part is a bead: its order codes, else its symbol
fn kind_text(cx: &Ctx, part: PartId) -> String {
    match bead_codes(cx, part).as_slice() {
        [] => "by its symbol".to_owned(),
        codes => and_list(codes),
    }
}

fn kind_source(cx: &Ctx, part: PartId) -> Provenance {
    if bead_codes(cx, part).is_empty() {
        cx.classes().fact(part).source.clone()
    } else {
        Provenance::Derived {
            rule: "the maker's part numbering".to_owned(),
        }
    }
}

/// The finding on a part whose Value is written in henries and that has the order code of a bead
fn stated_inductance(cx: &Ctx, part: PartId) -> Option<Finding> {
    let value = cx.values().get(part);
    let henries = value.value.filter(|_| {
        value.unit == Some(Unit::Henry)
            && value
                .text
                .split_whitespace()
                .any(|word| word.ends_with(['H', 'h']))
    })?;
    let codes = bead_codes(cx, part);
    if codes.is_empty() {
        return None;
    }
    let name = &cx.board().part(part).designator;
    Some(
        cx.finding(&META)
            .part(part)
            .message(format!(
                "{name} is {} by its value, and its order code {} is a ferrite bead, which has no specified inductance",
                format_si(henries, Unit::Henry),
                and_list(&codes),
            ))
            .fact(
                format!("{name} order code"),
                and_list(&codes),
                Provenance::Derived {
                    rule: "the maker's part numbering".to_owned(),
                },
            )
            .input("value", henries)
            .input("codes", codes.join(" "))
            .fix("the order code of an inductor of that value, or the bead's impedance as the value if a bead is meant")
            .build(),
    )
}

inventory::submit!(Registered(&Pas34));

#[cfg(test)]
mod tests {
    #[test]
    fn beads_as_inductors() {
        // L1 is drawn as a bead at a switching node, L3 as an inductor with a bead's order code, L5 has one as its
        // second order code. Right: L2, FB40 (in front of the inductor L4), L6 (its value is an impedance), FB7 (a
        // bead between two rails)
        let found = crate::testing::fingerprints(&super::Pas34, "pas-34_beads_as_inductors");
        assert_eq!(
            found,
            [
                "PAS-34:part L1|part U1",
                "PAS-34:part L3|part U3",
                "PAS-34:part L5",
            ],
            "{found:?}"
        );
    }
}
