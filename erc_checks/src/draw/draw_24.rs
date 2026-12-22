//! `DRAW-24` Text smaller than 1.27 mm

use super::{nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding, Location};
use erc_analysis::scene::{Item, ItemKind as K, Scene, mm};
use erc_model::Pt;
use erc_model::geometry::{DrawnField, DrawnPin, DrawnSymbol, Text};

pub struct Draw24;

const MIN_SIZE: Param = Param {
    name: "min_size",
    default: 1.27,
    unit: "mm",
    doc: "least character height of a shown text",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-24",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[MIN_SIZE],
};

/// One shown text with its character height in nanometres
struct Shown<'s> {
    /// `Value`, `pin name`, `cell`; `height` where the drawn thing is the text
    what: &'s str,
    size: i64,
    at: Pt,
}

impl<'s> Shown<'s> {
    /// `None` for a text with nothing to read
    fn of(what: &'s str, t: &Text) -> Option<Shown<'s>> {
        (!t.text.trim().is_empty()).then_some(Shown {
            what,
            size: t.size.0,
            at: t.bbox.center(),
        })
    }

    fn field(f: &'s DrawnField) -> Option<Shown<'s>> {
        Shown::of(&f.name, &f.text).filter(|_| !f.hidden)
    }

    /// A pin name is one line, so its box across the reading direction is the character height
    fn pin_name(p: &DrawnPin) -> Option<Shown<'s>> {
        let b = p.name_box.filter(|_| !p.hidden && p.name != "~")?;
        Some(Shown {
            what: "pin name",
            size: if p.outward.is_horizontal() {
                b.height()
            } else {
                b.width()
            },
            at: b.center(),
        })
    }
}

/// One drawn thing with its shown texts: what one finding is about
struct Drawn<'s> {
    name: String,
    uuid: &'s str,
    line: Option<u32>,
    texts: Vec<Shown<'s>>,
}

impl<'s> Drawn<'s> {
    fn of(item: &'s Item, texts: impl IntoIterator<Item = Shown<'s>>) -> Drawn<'s> {
        Drawn {
            name: item.name.clone(),
            uuid: &item.uuid,
            line: item.line,
            texts: texts.into_iter().collect(),
        }
    }

    fn symbol(s: &'s DrawnSymbol) -> Drawn<'s> {
        let fields = s.fields.iter().filter_map(Shown::field);
        Drawn {
            name: if s.power {
                format!("power {}", s.value)
            } else {
                format!("{} text", s.reference)
            },
            uuid: &s.uuid,
            line: s.line,
            texts: fields
                .chain(s.pins.iter().filter_map(Shown::pin_name))
                .collect(),
        }
    }
}

/// Everything on a sheet that shows text
fn drawn<'s>(scene: &'s Scene) -> Vec<Drawn<'s>> {
    let g = scene.geometry;
    let of = |kind| scene.items.iter().filter(move |i: &&Item| i.kind == kind);
    let labels = of(K::Label)
        .zip(&g.labels)
        .map(|(i, l)| Drawn::of(i, Shown::of("height", &l.text)));
    let texts = of(K::Text)
        .zip(&g.texts)
        .map(|(i, t)| Drawn::of(i, Shown::of("height", &t.text)));
    let boxes = of(K::TextBox)
        .zip(&g.text_boxes)
        .map(|(i, t)| Drawn::of(i, Shown::of("height", &t.text)));
    let tables = of(K::Table).zip(&g.tables).map(|(i, t)| {
        let cells = t.cells.iter();
        Drawn::of(i, cells.filter_map(|c| Shown::of("cell", &c.text)))
    });
    let sheets = of(K::Sheet).zip(&g.sheets).map(|(i, s)| {
        let fields = s.fields.iter().filter_map(Shown::field);
        let pins = s.pins.iter();
        Drawn::of(
            i,
            fields.chain(pins.filter_map(|p| Shown::of("pin name", &p.text))),
        )
    });
    let symbols = g.symbols.iter().map(Drawn::symbol);
    symbols
        .chain(labels)
        .chain(texts)
        .chain(boxes)
        .chain(tables)
        .chain(sheets)
        .collect()
}

/// `Value 1 mm, 3 pin names from 0.9 mm`
fn describe(cx: &Ctx, small: &[Shown]) -> String {
    let mut groups: Vec<(&str, usize, i64)> = Vec::new();
    for t in small {
        match groups.iter_mut().find(|(what, ..)| *what == t.what) {
            Some((_, count, least)) => {
                *count += 1;
                *least = t.size.min(*least);
            }
            None => groups.push((t.what, 1, t.size)),
        }
    }
    let parts: Vec<String> = groups
        .into_iter()
        .map(|(what, count, least)| {
            let size = cx.units().len(least);
            if count == 1 {
                format!("{what} {size}")
            } else {
                format!("{count} {what}s from {size}")
            }
        })
        .collect();
    parts.join(", ")
}

impl Check for Draw24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Sizes are compared to 0.01 mm, as the message writes them: a size converted from mils is not a finding
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let least = nm(cx, &META, &MIN_SIZE);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            for mut d in drawn(scene) {
                d.texts.retain(|t| mm(t.size) < mm(least));
                let Some(first) = d.texts.first() else {
                    continue;
                };
                out.push(
                    cx.finding(&META)
                        .subject(sheet)
                        .item(sheet, d.name.clone())
                        .key(d.uuid)
                        .location(Location {
                            file: scene.geometry.file.clone(),
                            what: d.name.clone(),
                            line: d.line,
                            at: Some((mm(first.at.x), mm(first.at.y))),
                            related: None,
                        })
                        .message(format!(
                            "{}: {}, smaller than {}",
                            d.name,
                            describe(cx, &d.texts),
                            cx.units().len(least)
                        ))
                        .fix(format!(
                            "set the text to {} or larger",
                            cx.units().len(least)
                        ))
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw24));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        // R3's small field is hidden; U1 has the same pins as U2 with names of 1.27 mm
        assert_eq!(
            crate::testing::fingerprints(&super::Draw24, "draw-24_small_text"),
            [
                "DRAW-24:item R2 text|sheet /",
                "DRAW-24:item U2 text|sheet /",
                "DRAW-24:item label SMALL|sheet /",
                "DRAW-24:item power GND|sheet /",
                "DRAW-24:item text \"Small print\"|sheet /",
                "DRAW-24:item text box \"A small note.\"|sheet /"
            ]
        );
    }
}
