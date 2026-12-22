//! `DRAW-16` Drawing fills too little of the sheet, or runs into the frame or the title block

use super::{HEADING_SIZE, location, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::Pt;
use erc_model::geometry::Rect;
use std::collections::BTreeSet;

pub struct Draw16;

pub(super) const FRAME_MARGIN: Param = Param {
    name: "drawing.frame.margin",
    default: 12.0,
    unit: "mm",
    doc: "from the edge of the paper to the inner line of the frame, KiCad's default drawing sheet by default",
    choices: &[],
};

pub(super) const TITLE_WIDTH: Param = Param {
    name: "drawing.frame.title_width",
    default: 108.0,
    unit: "mm",
    doc: "width of the title block in the bottom right corner of the frame",
    choices: &[],
};

pub(super) const TITLE_HEIGHT: Param = Param {
    name: "drawing.frame.title_height",
    default: 32.0,
    unit: "mm",
    doc: "height of the title block in the bottom right corner of the frame",
    choices: &[],
};

const FILL_MIN: Param = Param {
    name: "fill_min",
    default: 0.3,
    unit: "",
    doc: "smallest share of the area inside the frame that the box around the circuit may cover",
    choices: &[],
};

/// Items a finding names; the others are counted
const ITEMS_SHOWN: usize = 3;

static META: CheckMeta = CheckMeta {
    id: "DRAW-16",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[
        FILL_MIN,
        FRAME_MARGIN,
        TITLE_WIDTH,
        TITLE_HEIGHT,
        HEADING_SIZE,
    ],
};

/// The paper of a sheet as its frame divides it
pub(super) struct Page {
    /// Inside the frame
    pub inside: Rect,
    /// The title block, in the bottom right corner of `inside`
    pub title: Rect,
}

impl Page {
    /// `None` for a paper of unknown size, or too small for the frame and the title block
    pub fn of(cx: &Ctx, meta: &CheckMeta, scene: &Scene) -> Option<Page> {
        let (w, h) = scene.geometry.paper_size;
        let size = |p: &Param| nm(cx, meta, p).max(0);
        let margin = size(&FRAME_MARGIN);
        let (width, height) = (size(&TITLE_WIDTH), size(&TITLE_HEIGHT));
        let inside = Rect {
            min: Pt::new(margin, margin),
            max: Pt::new(w - margin, h - margin),
        };
        if inside.width() <= width || inside.height() <= height {
            return None;
        }
        let corner = Pt::new(inside.max.x - width, inside.max.y - height);
        Some(Page {
            inside,
            title: Rect::of(corner, inside.max),
        })
    }
}

/// Whether a text is a Spec note's: its first word, a colon after it or not
fn is_spec(text: &str) -> bool {
    let word = text.trim_start().split([':', ' ', '\n']).next();
    word.is_some_and(|w| w.eq_ignore_ascii_case("Spec"))
}

/// The box around a sheet's circuit: symbols, sheet symbols, wires and labels with their texts, section headings and
/// Spec notes. Other notes, tables and free text are left out. `None` for a sheet without a symbol or a sheet symbol.
pub(super) fn circuit(cx: &Ctx, meta: &CheckMeta, scene: &Scene) -> Option<Rect> {
    let of = |k: K| scene.items.iter().filter(move |i| i.kind == k);
    let g = scene.geometry;
    of(K::Body).chain(of(K::Sheet)).next()?;
    let heading = nm(cx, meta, &HEADING_SIZE);
    let headings: Vec<&Item> = of(K::Text)
        .zip(&g.texts)
        .filter(|(_, t)| t.text.size.0 == heading)
        .map(|(i, _)| i)
        .collect();
    // A Spec note belongs to a heading's group, or a group of its own holds its box and the word
    let marks: Vec<&Item> = of(K::Text)
        .zip(&g.texts)
        .filter(|(_, t)| t.text.size.0 == heading || is_spec(&t.text.text))
        .map(|(i, _)| i)
        .collect();
    let specs = of(K::TextBox)
        .zip(&g.text_boxes)
        .filter(|(i, b)| is_spec(&b.text.text) || marks.iter().any(|m| scene.grouped(i, m)))
        .map(|(i, _)| i);
    let drawn = scene
        .items
        .iter()
        .filter(|i| !matches!(i.kind, K::Text | K::TextBox | K::Table));
    drawn
        .chain(headings)
        .chain(specs)
        .map(|i| i.rect)
        .reduce(Rect::union)
}

/// The items a rule picks, one per symbol or sheet symbol: its texts and pins are the same thing to move
fn picked<'s>(scene: &'s Scene, rule: impl Fn(Rect) -> bool) -> Vec<&'s Item> {
    let mut seen = BTreeSet::new();
    scene
        .items
        .iter()
        .filter(|i| rule(i.rect))
        .filter(|i| {
            seen.insert(if i.uuid.is_empty() {
                i.name.as_str()
            } else {
                i.uuid.as_str()
            })
        })
        .collect()
}

/// One finding on the items that run into a part of the drawing sheet
fn into_finding(cx: &Ctx, scene: &Scene, items: &[&Item], what: &str, fix: &str) -> Finding {
    let sheet = sheet_subject(cx, scene);
    let mut f = cx.finding(&META).subject(sheet).item(sheet, what);
    for i in items {
        f = f
            .key(i.uuid.clone())
            .location(location(scene, i, i.rect.center()));
    }
    let names: Vec<&str> = items
        .iter()
        .take(ITEMS_SHOWN)
        .map(|i| i.name.as_str())
        .collect();
    let more = match items.len().saturating_sub(ITEMS_SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    f.message(format!("into the {what}: {}{more}", names.join(", ")))
        .fix(fix)
        .build()
}

impl Check for Draw16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, up to three findings: the circuit's box covers less than `fill_min` of the area inside the frame,
    /// items not wholly inside the frame, and items inside it that share area with the title block
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let fill_min = cx.param(&META, FILL_MIN.name);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let Some(Page { inside, title }) = Page::of(cx, &META, scene) else {
                continue;
            };
            if let Some(r) = circuit(cx, &META, scene) {
                let area = |r: Rect| r.width() as f64 * r.height() as f64;
                let fill = area(r) / area(inside);
                if fill < fill_min {
                    let u = cx.units();
                    out.push(
                        cx.finding(&META)
                            .subject(sheet_subject(cx, scene))
                            .message(format!(
                                "the circuit covers {:.0} % of the {} sheet inside its frame, less than {:.0} %: {} by {}",
                                fill * 100.0,
                                scene.geometry.paper,
                                fill_min * 100.0,
                                u.len(r.width()),
                                u.len(r.height())
                            ))
                            .fix("take a smaller paper, or give the circuit more room")
                            .build(),
                    );
                }
            }
            let within = |r: Rect| inside.contains(r.min) && inside.contains(r.max);
            let frame = picked(scene, |r| !within(r));
            if !frame.is_empty() {
                let fix = "move it inside the frame, or take a larger paper";
                out.push(into_finding(cx, scene, &frame, "frame", fix));
            }
            let block = picked(scene, |r| within(r) && r.overlaps(title));
            if !block.is_empty() {
                let fix = "move it clear of the title block, or take a larger paper";
                out.push(into_finding(cx, scene, &block, "title block", fix));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw16));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheets() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw16, "draw-16_fill_and_frame"),
            [
                "DRAW-16:item frame|sheet /Frame/",
                "DRAW-16:item title block|sheet /Title/",
                "DRAW-16:sheet /Small/"
            ]
        );
    }

    #[test]
    fn spec_notes() {
        assert!(super::is_spec("Spec: gain 20") && super::is_spec("Spec\nGain 20"));
        assert!(!super::is_spec("Special case") && !super::is_spec("Information: Spec"));
    }
}
