//! `DRAW-37` Note box about one part, far from it, with no leader to it

use super::draw_37_leaders::leaders;
use super::{location, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use std::collections::BTreeSet;

pub struct Draw37;

const BESIDE: Param = Param {
    name: "beside",
    default: 10.0,
    unit: "mm",
    doc: "a note box no farther than this from its part stands beside it and needs no leader",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-37",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[BESIDE],
};

/// The words of a text that could be references
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// The one part a note is about: its text starts with the part's reference, after its kind if it names one
/// (`Critical: Q1 ...`), and names no other part of the sheet. A list that starts with a part goes on to other
/// things, so it is about none.
fn about<'t>(text: &'t str, references: &BTreeSet<&str>) -> Option<&'t str> {
    if text.trim_start().starts_with(['*', '-', '•']) {
        return None;
    }
    let mut starts = text
        .split_whitespace()
        .filter(|w| w.contains(char::is_alphanumeric));
    let mut first = starts.next()?;
    if first.ends_with(':') && !references.contains(first.trim_end_matches(':')) {
        first = starts.next()?;
    }
    let part = words(first).next().filter(|w| references.contains(w))?;
    let mut named = words(text).filter(|w| references.contains(w));
    named.all(|w| w == part).then_some(part)
}

/// The gap from a note to the nearest thing drawn of a part, all its units on the sheet counted; `None` when the
/// note frames the part or is grouped with it
fn gap(scene: &Scene, note: &Item, reference: &str) -> Option<i64> {
    let symbols = &scene.geometry.symbols;
    let drawn = scene.items.iter().filter(|i| {
        matches!(i.kind, K::Body | K::Pin | K::Field)
            && i.owner.is_some_and(|s| symbols[s].reference == reference)
    });
    let mut least = None;
    for item in drawn {
        if note.rect.encloses(item.rect) || scene.grouped(note, item) {
            return None;
        }
        let d = note.rect.gap(item.rect);
        least = Some(least.map_or(d, |l: i64| l.min(d)));
    }
    least
}

impl Check for Draw37 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the note boxes about one part of the sheet that stand away from it and have no leader, together
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let beside = nm(cx, &META, &BESIDE);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            let parts = g.symbols.iter().filter(|s| !s.power);
            let references: BTreeSet<&str> = parts.map(|s| s.reference.as_str()).collect();
            let led = leaders(scene);
            let boxes = scene.items.iter().filter(|i| i.kind == K::TextBox);
            let far: Vec<(&Item, &str, i64)> = boxes
                .zip(&g.text_boxes)
                .filter(|(note, _)| !led.iter().any(|l| std::ptr::eq(l.note, *note)))
                .filter_map(|(note, b)| {
                    let part = about(&b.text.text, &references)?;
                    let d = gap(scene, note, part).filter(|d| *d > beside)?;
                    Some((note, part, d))
                })
                .collect();
            if far.is_empty() {
                continue;
            }
            let sheet = sheet_subject(cx, scene);
            let list: Vec<String> = far
                .iter()
                .map(|(note, part, d)| {
                    format!("{} ({part}, {} away)", note.name, cx.units().len(*d))
                })
                .collect();
            let what = match far.len() {
                1 => "note about a part".to_owned(),
                n => format!("{n} notes about a part"),
            };
            let named = far
                .iter()
                .filter_map(|(_, part, _)| cx.board().part_by_designator(part));
            let mut f = cx.finding(&META).subject(sheet).related_parts(named);
            for (note, _, _) in &far {
                f = f
                    .scene_item(sheet, note)
                    .location(location(scene, note, note.rect.min));
            }
            out.push(
                f.message(format!(
                    "{what} on the sheet, away from it and with no leader to it: {}",
                    list.join(", ")
                ))
                .fix("draw a dotted leader from the note to the part, or move the note beside it")
                .candidate()
                .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw37));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_about_the_part_it_starts_with() {
        let on_sheet = BTreeSet::from(["R1", "R2", "Q3"]);
        let about = |t| about(t, &on_sheet);
        assert_eq!(about("R1 must stay an anti-surge part."), Some("R1"));
        assert_eq!(about("R1: keep 10k"), Some("R1"));
        assert_eq!(
            about("Critical:\n--\nQ3 needs copper. Q3 gets hot."),
            Some("Q3")
        );
        assert_eq!(about("R1 and R2 set the gain"), None);
        assert_eq!(about("R1/R2 set the gain"), None);
        assert_eq!(about("Swap R1 for a larger one"), None);
        assert_eq!(
            about("* R1 sets the gain\n* The rail is off at reset"),
            None
        );
        assert_eq!(about("R10 is on another sheet"), None);
        assert_eq!(about(""), None);
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&Draw37, "draw-37_note_without_leader"),
            ["DRAW-37:item text box \"R1 must stay an anti-sur...\"|sheet /"]
        );
    }
}
