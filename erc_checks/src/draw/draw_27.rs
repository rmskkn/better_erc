//! `DRAW-27` Colour set by hand on wires, labels or text: it carries meaning a black and white print loses

use super::draw_32::legend_kind;
use super::{location, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::Colour;
use erc_model::{LabelKind, Pt};
use std::collections::BTreeMap;

pub struct Draw27;

const PRINT: Param = Param {
    name: "drawing.print",
    default: 0.0,
    unit: "",
    doc: "how the schematic is printed; black_and_white reports colours set by hand",
    choices: &["colour", "black_and_white"],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-27",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::Project(PRINT.name)],
    overlaps: &[],
    params: &[PRINT],
};

/// What a colour is set on, one and several of it
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum What {
    Wire,
    Bus,
    Label,
    Text,
}

impl What {
    fn counted(self, n: usize) -> String {
        let (one, many) = match self {
            What::Wire => ("wire", "wires"),
            What::Bus => ("bus", "buses"),
            What::Label => ("label", "labels"),
            What::Text => ("text", "texts"),
        };
        format!("{n} {}", if n == 1 { one } else { many })
    }
}

/// An item with a colour of its own
struct Coloured<'s> {
    what: What,
    item: &'s Item,
    at: Pt,
    colour: Colour,
}

/// Whether a text says its note kind in words: the kind alone (`Caution`) or before a colon (`TODO: fit R5`)
fn names_kind(text: &str) -> bool {
    let head = text.split_once(':').map(|(head, _)| head);
    legend_kind(text).is_some() || head.is_some_and(|h| legend_kind(h).is_some())
}

/// The wires, buses, labels and free texts of a sheet that set a colour, in file order by what they are. A text in a
/// group with a text box or of a note kind by its words is left out: the box and its kind are `DRAW-32`'s.
fn coloured<'s>(scene: &'s Scene) -> Vec<Coloured<'s>> {
    let g = scene.geometry;
    let of = |k: K| scene.items.iter().filter(move |i| i.kind == k);
    let mut out = Vec::new();
    let mut add = |what, item: &'s Item, at, colour: Option<Colour>| {
        out.extend(colour.map(|colour| Coloured {
            what,
            item,
            at,
            colour,
        }));
    };
    for (i, w) in of(K::Wire).zip(&g.wires) {
        add(What::Wire, i, i.rect.center(), w.stroke.colour);
    }
    for (i, b) in of(K::Bus).zip(&g.buses) {
        add(What::Bus, i, i.rect.center(), b.stroke.colour);
    }
    for (i, l) in of(K::Label).zip(&g.labels) {
        // A directive label shows a net class, which the netlist has
        if l.kind != LabelKind::Directive {
            add(What::Label, i, l.at, l.text_colour);
        }
    }
    for (i, t) in of(K::Text).zip(&g.texts) {
        let in_note = of(K::TextBox).any(|b| scene.grouped(i, b));
        if !in_note && !names_kind(&t.text.text) {
            add(What::Text, i, i.rect.center(), t.text_colour);
        }
    }
    out
}

impl Check for Draw27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// With `drawing.print` at `black_and_white`, one finding per sheet and colour, over everything that sets it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        if cx.choice(&META, PRINT.name) != "black_and_white" {
            return Vec::new();
        }
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            let mut by_colour: BTreeMap<String, Vec<Coloured>> = BTreeMap::new();
            for c in coloured(scene) {
                by_colour.entry(c.colour.to_string()).or_default().push(c);
            }
            for (colour, items) in by_colour {
                let mut count: BTreeMap<What, usize> = BTreeMap::new();
                let mut f = cx
                    .finding(&META)
                    .subject(sheet)
                    .item(sheet, format!("colour {colour}"));
                for c in &items {
                    *count.entry(c.what).or_default() += 1;
                    f = f.location(location(scene, c.item, c.at));
                }
                let counts: Vec<String> = count.iter().map(|(w, n)| w.counted(*n)).collect();
                let first = &items[0];
                out.push(
                    f.message(format!(
                        "{colour} set by hand on {}, first {} at {}",
                        counts.join(", "),
                        first.item.name,
                        cx.units().xy(first.at.x, first.at.y)
                    ))
                    .fix("say it in a name, a heading or a net class, and take the colour off")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw27));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RunOptions;
    use crate::testing::{fingerprints_with, report_with};

    const SHEET: &str = "draw-27_hand_set_colour";

    fn printed(how: &str) -> RunOptions {
        let mut opts = RunOptions::default();
        opts.config.set_text(PRINT.name, how).unwrap();
        opts
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            fingerprints_with(&Draw27, SHEET, &printed("black_and_white")),
            [
                "DRAW-27:item colour rgb(0, 0, 255)|sheet /",
                "DRAW-27:item colour rgb(255, 0, 0)|sheet /"
            ]
        );
        assert!(fingerprints_with(&Draw27, SHEET, &printed("colour")).is_empty());
    }

    #[test]
    fn says_it_did_not_run_unless_set() {
        let report = report_with(&Draw27, SHEET, &RunOptions::default());
        assert!(report.findings.is_empty());
        let needs: Vec<_> = report.not_run().map(|n| n.need.clone()).collect();
        assert_eq!(needs, ["project file: drawing.print"]);
    }

    #[test]
    fn note_kinds_in_words() {
        assert!(names_kind("Caution") && names_kind("TODO: fit R5"));
        assert!(!names_kind("Check polarity") && !names_kind("Ratio: 3"));
    }
}
