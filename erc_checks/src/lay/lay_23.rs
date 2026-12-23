//! `LAY-23` Silk over pads or vias, text too small for the fab, bottom text not mirrored

use super::copper::{Copper, bbox, measured_copper};
use super::lay_6_marks::{places, polyline};
use super::{NM_PER_MM, SIDES, on_layer, prefix, side_name};
use crate::meta::*;
use crate::text::{and_list, designators, first_of};
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_model::layout::{BoardText, Footprint, FootprintId, Layout, Pt, Shape, Side};
use erc_model::{PartId, Provenance, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay23;

static META: CheckMeta = CheckMeta {
    id: "LAY-23",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "text_height",
            default: 1.0,
            unit: "mm",
            doc: "least height of a silk text the fab prints readably",
            choices: &[],
        },
        Param {
            name: "overlap",
            default: 0.2,
            unit: "mm",
            doc: "length of a silk line on a pad from which it counts",
            choices: &[],
        },
    ],
};

/// The distance between two places a silk line is looked at, nm
const STEP_NM: f64 = 50_000.0;

/// How deep inside the pad silk must run to count, nm: a line along the edge of the pad does not
const DEPTH_NM: f64 = 50_000.0;

/// A shortfall the message would not show, nm
const ROUNDING_NM: i64 = 1_000;

/// The most texts a message quotes, and the longest text quoted whole, characters
const QUOTED_MAX: usize = 4;
const QUOTE_LEN_MAX: usize = 20;

/// The opening of a pad in the solder mask, taken as its copper
struct Opening {
    footprint: FootprintId,
    copper: Vec<Copper>,
    around: Rect,
}

/// How deep `p` is inside a piece of copper, nm; negative outside
fn depth(copper: &Copper, p: Pt) -> f64 {
    let mut points = copper.points.clone();
    if copper.closed {
        points.extend(copper.points.first().copied());
    }
    let line = Copper {
        points,
        radius: 0,
        closed: false,
    };
    let at = Copper {
        points: vec![p],
        radius: 0,
        closed: false,
    };
    let to_line = line.nearest(&at).map_or(f64::INFINITY, |n| n.gap);
    let radius = copper.radius as f64;
    if copper.closed && super::lay_12::holds(&copper.points, p) {
        to_line + radius
    } else {
        radius - to_line
    }
}

impl Opening {
    fn holds(&self, p: Pt) -> bool {
        self.around.contains(p) && self.copper.iter().any(|c| depth(c, p) >= DEPTH_NM)
    }

    /// How much of a drawn shape lies on the pad, nm; a filled area over its middle counts as wide as the pad
    fn under(&self, shape: &Shape, line: &[Pt]) -> f64 {
        let along = places(line, STEP_NM)
            .into_iter()
            .filter(|p| self.holds(*p))
            .count() as f64
            * STEP_NM;
        if shape.filled && super::lay_12::holds(line, self.around.center()) {
            let (w, h) = (
                self.around.max.x - self.around.min.x,
                self.around.max.y - self.around.min.y,
            );
            return along.max(w.min(h) as f64);
        }
        along
    }
}

/// The open pads of one side
fn openings(layout: &Layout, side: Side) -> Vec<Opening> {
    layout
        .pads
        .iter()
        .filter(|p| {
            p.kind != "np_thru_hole" && on_layer(p, side, "Cu") && on_layer(p, side, "Mask")
        })
        .filter_map(|p| {
            let copper = measured_copper(p)?;
            let around = bbox(&copper)?;
            Some(Opening {
                footprint: p.footprint,
                copper,
                around,
            })
        })
        .collect()
}

/// The footprints on whose pads silk lies
#[derive(Default)]
struct OnPads {
    lines: BTreeSet<FootprintId>,
    texts: BTreeSet<FootprintId>,
}

impl OnPads {
    /// Looks at the shapes and texts on one side's silk
    fn look<'l>(
        &mut self,
        side: Side,
        openings: &[Opening],
        shapes: impl IntoIterator<Item = &'l Shape>,
        texts: impl IntoIterator<Item = &'l BoardText>,
        overlap: f64,
    ) {
        for shape in shapes.into_iter().filter(|s| on_silk(&s.layer, side)) {
            let line = polyline(&shape.geom);
            let Some(around) = Rect::around(line.iter().copied()) else {
                continue;
            };
            for o in openings.iter().filter(|o| o.around.touches(around)) {
                if o.under(shape, &line) >= overlap {
                    self.lines.insert(o.footprint);
                }
            }
        }
        for text in texts
            .into_iter()
            .filter(|t| !t.hidden && on_silk(&t.layer, side))
        {
            for o in openings.iter().filter(|o| o.holds(text.at)) {
                self.texts.insert(o.footprint);
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.texts.is_empty()
    }

    fn pads(&self) -> BTreeSet<FootprintId> {
        self.lines.union(&self.texts).copied().collect()
    }

    /// Takes out what lies on the pads of `own`
    fn take(&mut self, own: FootprintId) -> OnPads {
        let taken = |from: &mut BTreeSet<FootprintId>| -> BTreeSet<FootprintId> {
            from.take(&own).into_iter().collect()
        };
        OnPads {
            lines: taken(&mut self.lines),
            texts: taken(&mut self.texts),
        }
    }

    fn add(&mut self, other: OnPads) {
        self.lines.extend(other.lines);
        self.texts.extend(other.texts);
    }

    /// `silk lines`, `silk text` or both
    fn what(&self) -> &'static str {
        match (self.lines.is_empty(), self.texts.is_empty()) {
            (false, false) => "silk lines and text",
            (true, false) => "silk text",
            _ => "silk lines",
        }
    }
}

fn on_silk(layer: &str, side: Side) -> bool {
    layer
        .strip_suffix(".SilkS")
        .is_some_and(|s| s == prefix(side))
}

/// Who draws the silk on pads
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Owner<'l> {
    /// A library footprint over its own pads
    Itself(&'l str),
    /// A library footprint over the pads of others
    Beside(&'l str),
    Board,
}

/// The silk on pads of one owner, over all placements of a library footprint
#[derive(Default)]
struct Group {
    owners: BTreeSet<PartId>,
    found: OnPads,
}

/// The silk that lies on pads, by who draws it. A footprint kept out of the BOM (a logo, a jumper) may draw over
/// its own pads on purpose.
fn on_pads<'l>(cx: &Ctx, layout: &'l Layout) -> BTreeMap<Owner<'l>, Group> {
    let overlap = cx.param(&META, "overlap") * NM_PER_MM;
    let mut out: BTreeMap<Owner, Group> = BTreeMap::new();
    let mut add = |owner: Owner<'l>, part: Option<PartId>, found: OnPads| {
        if !found.is_empty() {
            let group = out.entry(owner).or_default();
            group.owners.extend(part);
            group.found.add(found);
        }
    };
    for side in SIDES {
        let openings = openings(layout, side);
        for (i, f) in layout.footprints.iter().enumerate() {
            let mut found = OnPads::default();
            found.look(side, &openings, &f.graphics, &f.texts, overlap);
            let itself = found.take(FootprintId::from_index(i));
            add(Owner::Beside(&f.lib_id), f.part, found);
            if !f.attrs.exclude_from_bom && !f.attrs.board_only {
                add(Owner::Itself(&f.lib_id), f.part, itself);
            }
        }
        let mut found = OnPads::default();
        found.look(side, &openings, &layout.graphics, &layout.texts, overlap);
        add(Owner::Board, None, found);
    }
    out
}

fn board_file(layout: &Layout) -> Provenance {
    Provenance::Board {
        file: layout.file.clone(),
    }
}

/// The designators of footprints, as the board file has them, each once
fn references(layout: &Layout, footprints: &BTreeSet<FootprintId>) -> String {
    let names: BTreeSet<&str> = footprints
        .iter()
        .map(|id| layout.footprint(*id).reference.as_str())
        .collect();
    and_list(&names.into_iter().collect::<Vec<_>>())
}

fn pads_finding(cx: &Ctx, layout: &Layout, owner: Owner, group: &Group) -> Finding {
    let what = group.found.what();
    let named = |lib_id: &str| match group.owners.len() {
        0 => lib_id.to_owned(),
        _ => format!(
            "{lib_id} ({})",
            designators(cx, group.owners.iter().copied())
        ),
    };
    let under = group.found.pads();
    let pads = references(layout, &under);
    let (message, key) = match owner {
        Owner::Itself(lib_id) => (
            format!("{}: {what} on its own pads", named(lib_id)),
            format!("own {lib_id}"),
        ),
        Owner::Beside(lib_id) => (
            format!("{}: {what} on pads of {pads}", named(lib_id)),
            format!("beside {lib_id}"),
        ),
        Owner::Board => (
            format!("{what} of the board on pads of {pads}"),
            "board".to_owned(),
        ),
    };
    let finding = cx.finding(&META).parts(group.owners.iter().copied());
    let finding = if group.owners.is_empty() {
        finding.subject(Subject::Board(cx.board_id))
    } else {
        finding
    };
    finding
        .related_parts(under.iter().filter_map(|id| layout.footprint(*id).part))
        .key(key)
        .message(format!(
            "{message}: the fab clips it there, or it is printed where solder goes"
        ))
        .fact("silk", format!("on pads of {pads}"), board_file(layout))
        .input("pads", &pads)
        .fix("keep silk 0.2 mm clear of pads; move the text or the parts")
        .build()
}

/// `"REV B"`, a long text cut short and its lines joined
fn quote(text: &str) -> String {
    let line = text.replace("\\n", " ").replace('\n', " ");
    if line.chars().count() <= QUOTE_LEN_MAX {
        return format!("\"{line}\"");
    }
    let start: String = line.chars().take(QUOTE_LEN_MAX).collect();
    format!("\"{start}...\"")
}

/// Texts of the board and its footprints with one fault
struct Faulty<'l>(Vec<(&'l BoardText, Option<&'l Footprint>)>);

impl<'l> Faulty<'l> {
    /// The visible texts `wrong` picks
    fn of(layout: &'l Layout, wrong: impl Fn(&BoardText) -> bool) -> Option<Faulty<'l>> {
        let own = layout.texts.iter().map(|t| (t, None));
        let placed = layout
            .footprints
            .iter()
            .flat_map(|f| f.texts.iter().map(move |t| (t, Some(f))));
        let found: Vec<_> = own
            .chain(placed)
            .filter(|(t, _)| !t.hidden && !t.text.trim().is_empty() && wrong(t))
            .collect();
        (!found.is_empty()).then_some(Faulty(found))
    }

    fn quoted(&self) -> String {
        let shown = |t: &BoardText, f: Option<&Footprint>| match f {
            Some(f) => t
                .text
                .replace("${REFERENCE}", &f.reference)
                .replace("${VALUE}", &f.value),
            None => t.text.clone(),
        };
        let quoted: BTreeSet<String> = self.0.iter().map(|(t, f)| quote(&shown(t, *f))).collect();
        first_of(&quoted.into_iter().collect::<Vec<_>>(), QUOTED_MAX)
    }

    fn parts(&self) -> impl Iterator<Item = PartId> + '_ {
        self.0.iter().filter_map(|(_, f)| f.and_then(|f| f.part))
    }

    /// `1 text`, `3 texts`
    fn count(&self) -> String {
        match self.0.len() {
            1 => "1 text".to_owned(),
            n => format!("{n} texts"),
        }
    }
}

/// The silk texts below the least height, one finding for the board
fn small(cx: &Ctx, layout: &Layout) -> Option<Finding> {
    let least = (cx.param(&META, "text_height") * NM_PER_MM).round() as i64;
    let found = Faulty::of(layout, |t| {
        SIDES.iter().any(|s| on_silk(&t.layer, *s)) && t.size > 0 && t.size < least - ROUNDING_NM
    })?;
    let lowest = found.0.iter().map(|(t, _)| t.size).min()?;
    let (least, lowest) = (cx.units().len(least), cx.units().len(lowest));
    let quoted = found.quoted();
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_parts(found.parts())
            .key("height")
            .message(format!(
                "{} on the silk lower than {least}, down to {lowest}: {quoted}",
                found.count()
            ))
            .fact("lowest text", &lowest, board_file(layout))
            .fact("least height", &least, cx.param_source(&META, "text_height"))
            .input("texts", &quoted)
            .input("lowest text", &lowest)
            .input("least height", &least)
            .fix("make the text as high as the fab's minimum, or set text_height to what the fab prints")
            .build(),
    )
}

/// The texts on a side's silk or copper that read backwards from that side, one finding per side
fn backwards(cx: &Ctx, layout: &Layout, side: Side) -> Option<Finding> {
    let found = Faulty::of(layout, |t| {
        t.mirrored != (side == Side::Back)
            && t.layer
                .split_once('.')
                .is_some_and(|(s, kind)| s == prefix(side) && matches!(kind, "SilkS" | "Cu"))
    })?;
    let side = side_name(side);
    let quoted = found.quoted();
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_parts(found.parts())
            .key(format!("mirror {side}"))
            .message(format!(
                "{} on the {side} side reading backwards: {quoted}",
                found.count()
            ))
            .fact("texts", &quoted, board_file(layout))
            .input("texts", &quoted)
            .fix("bottom text is mirrored and top text is not: set the mirror flag, or move the text to its side")
            .build(),
    )
}

impl Check for Lay23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Silk lines that run over at least `overlap` of a pad open in the solder mask, and silk texts placed on one:
    /// a finding per library footprint that draws them, one for its own pads and one for pads of others, and one
    /// for the board's own silk. Silk texts lower than `text_height`, in one finding. Texts on the silk or copper
    /// of a side that read backwards from it, in one finding per side.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        on_pads(cx, layout)
            .into_iter()
            .map(|(owner, group)| pads_finding(cx, layout, owner, &group))
            .chain(small(cx, layout))
            .chain(SIDES.into_iter().filter_map(|s| backwards(cx, layout, s)))
            .collect()
    }
}

inventory::submit!(Registered(&Lay23));

#[cfg(test)]
mod tests {
    use super::{Opening, depth, quote};
    use crate::testing::{fingerprints, fingerprints_with, with_project};
    use erc_model::layout::{FootprintId, Geom, Shape};
    use erc_model::pt_mm;

    const SCHEMATIC: &str = "lay-23_silk_print";

    // R1: a silk line across its own pads. R2: its designator on a pad of C1. A 0.7 mm text on the top, a text on
    // the bottom that is not mirrored. Right: C1, C2 (silk beside the pads), R3 (its silk ends at the pad's edge), a
    // mirrored text on the bottom, a 0.7 mm text on the fab layer.
    #[test]
    fn silk_and_texts() {
        let found = fingerprints(&super::Lay23, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LAY-23:board lay-23_silk_print",
                "LAY-23:board lay-23_silk_print",
                "LAY-23:part R1",
                "LAY-23:part R2"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_fab_that_prints_small_text() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-23.text_height", "0.7").unwrap();
        let found = fingerprints_with(&super::Lay23, SCHEMATIC, &opts);
        assert_eq!(found.len(), 3, "{found:?}");
    }

    #[test]
    fn filled_silk_over_a_pad() {
        let copper = super::Copper::area(vec![
            pt_mm(0.0, 0.0),
            pt_mm(2.0, 0.0),
            pt_mm(2.0, 1.0),
            pt_mm(0.0, 1.0),
        ]);
        assert!((depth(&copper, pt_mm(1.0, 0.5)) - 500_000.0).abs() < 1.0);
        assert!(depth(&copper, pt_mm(1.0, 1.5)) < 0.0);
        let pad = Opening {
            footprint: FootprintId::from_index(0),
            around: copper.bbox().unwrap(),
            copper: vec![copper],
        };
        let shape = |filled| Shape {
            layer: "F.SilkS".into(),
            geom: Geom::Rect(pt_mm(-1.0, -1.0), pt_mm(3.0, 3.0)),
            width: 0,
            filled,
        };
        let over = |s: &Shape| pad.under(s, &super::polyline(&s.geom));
        assert!((over(&shape(true)) - 1e6).abs() < 1.0);
        assert!(over(&shape(false)).abs() < 1.0);
    }

    #[test]
    fn quotes() {
        assert_eq!(quote("REV\nB"), "\"REV B\"");
        assert_eq!(
            quote("a text of more than twenty"),
            "\"a text of more than ...\""
        );
    }
}
