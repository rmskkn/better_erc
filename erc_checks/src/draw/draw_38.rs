//! `DRAW-38` Leader line crossing a wire, a part, a label or text

use super::draw_37_leaders::{Leader, leaders};
use super::{location, near_point, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::{Rect, Segment, Shape};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw38;

const TARGET_REACH: Param = Param {
    name: "target_reach",
    default: 1.27,
    unit: "mm",
    doc: "how near a leader's tip a part, a label or a text is what it points at",
    choices: &[],
};

const WIRE_REACH: Param = Param {
    name: "wire_reach",
    default: 2.54,
    unit: "mm",
    doc: "how near a leader's tip a wire is what it points at",
    choices: &[],
};

const TEXT_INSET: Param = Param {
    name: "text_inset",
    default: 0.254,
    unit: "mm",
    doc: "how far into the box of a text a leader has to run to cross it",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-38",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[TARGET_REACH, WIRE_REACH, TEXT_INSET],
};

/// The settings, in nanometres
#[derive(Clone, Copy)]
struct Limits {
    target: i64,
    wire: i64,
    inset: i64,
}

/// Whether a straight piece of a leader runs through an item other than a wire
fn runs_through(leg: Segment, item: &Item, inset: i64) -> bool {
    let line = Shape::Line { a: leg.a, b: leg.b };
    let boxed = |r: Rect| {
        r.width() > 2 * inset
            && r.height() > 2 * inset
            && Shape::Box(r.grown(-inset)).separation(&line) < 0
    };
    match item.kind {
        K::Body if item.shapes.is_empty() => boxed(item.rect),
        K::Body => item.shapes.iter().any(|s| s.separation(&line) < 0),
        K::Pin => leg.crosses(Segment::new(item.rect.min, item.rect.max)),
        K::TextBox => item.text.is_some_and(boxed),
        K::Power
        | K::Field
        | K::Label
        | K::Text
        | K::Table
        | K::Sheet
        | K::SheetPin
        | K::SheetField => boxed(item.rect),
        // Inside or beside the body, which counts itself; wires are measured by their segments
        K::PinName | K::PinNumber | K::Wire | K::Bus => false,
    }
}

/// What a leader runs through, in the scene's order, without its note box and what it points at
fn crossed<'s>(scene: &'s Scene, leader: &Leader, limits: Limits) -> Vec<&'s Item> {
    let Some(tip) = leader.tip() else {
        return Vec::new();
    };
    let near = |i: &Item| i.rect.grown(limits.target).contains(tip);
    let of_symbol = |i: &Item| matches!(i.kind, K::Body | K::Pin | K::Field | K::Power);
    let targets: BTreeSet<usize> = scene
        .items
        .iter()
        .filter(|i| matches!(i.kind, K::Body | K::Pin | K::Power) && near(i))
        .filter_map(|i| i.owner)
        .collect();
    let own = |i: &Item| {
        let target = of_symbol(i) && i.owner.is_some_and(|o| targets.contains(&o));
        let note = leader.note;
        target || near(i) || scene.grouped(note, i) || note.rect.encloses(i.rect)
    };
    let through = scene.items.iter().filter(|i| {
        !std::ptr::eq(*i, leader.note)
            && leader.legs().any(|l| runs_through(l, i, limits.inset))
            && !own(i)
    });
    let g = scene.geometry;
    let of_kind = |kind: K| scene.items.iter().filter(move |i| i.kind == kind);
    let wires = of_kind(K::Wire).zip(&g.wires);
    let over = wires
        .chain(of_kind(K::Bus).zip(&g.buses))
        .filter(|(_, w)| {
            let s = w.segment();
            leader.legs().any(|l| l.crosses(s)) && s.distance_to(tip) > limits.wire as f64
        })
        .map(|(i, _)| i);
    through.chain(over).collect()
}

impl Check for Draw38 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per note box, what its leaders run through
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limits = Limits {
            target: nm(cx, &META, &TARGET_REACH),
            wire: nm(cx, &META, &WIRE_REACH),
            inset: nm(cx, &META, &TEXT_INSET),
        };
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            // In file order; the UUID parts two notes of a file without line numbers
            let mut notes: BTreeMap<(Option<u32>, &str), Vec<Leader>> = BTreeMap::new();
            for leader in leaders(scene) {
                let key = (leader.note.line, leader.note.uuid.as_str());
                notes.entry(key).or_default().push(leader);
            }
            for led in notes.values() {
                let Some(first) = led.first() else {
                    continue;
                };
                let mut f = cx
                    .finding(&META)
                    .subject(sheet)
                    .scene_item(sheet, first.note);
                let mut names: Vec<&str> = Vec::new();
                for leader in led {
                    let line = Rect::around(leader.points.iter().copied()).unwrap_or_default();
                    for item in crossed(scene, leader, limits) {
                        if !names.contains(&item.name.as_str()) {
                            names.push(&item.name);
                        }
                        f = f.location(location(scene, item, near_point(item, line)));
                    }
                }
                if names.is_empty() {
                    continue;
                }
                out.push(
                    f.message(format!(
                        "leader of {} runs through {}",
                        first.note.name,
                        names.join(", ")
                    ))
                    .fix("bend it around them in orthogonal or 45 degree pieces, or move the note")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw38));

#[cfg(test)]
mod tests {
    use super::Draw38;
    use crate::testing::{fingerprints, report_with};

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            fingerprints(&Draw38, "draw-38_leader_crossings"),
            [
                "DRAW-38:item text box \"Leader over a part\"|sheet /",
                "DRAW-38:item text box \"Leader over a wire\"|sheet /",
            ]
        );
    }

    #[test]
    fn names_what_it_crosses() {
        let name = "draw-38_leader_crossings";
        let report = report_with(&Draw38, name, &crate::RunOptions::default());
        let over_part = report
            .findings
            .iter()
            .find(|f| f.message.contains("over a part"))
            .expect("the leader over a part is found");
        assert!(
            over_part.message.contains("R3 body"),
            "{}",
            over_part.message
        );
        assert!(!over_part.message.contains("R4"), "{}", over_part.message);
    }
}
