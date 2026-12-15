//! The pairs of items that matter to `DRAW-7`, `DRAW-9` and `DRAW-34`, with what each check exempts

use super::{
    CLEARANCE_PACKED, CLEARANCE_PART, CLEARANCE_POWER, CLEARANCE_SPACING, CLEARANCE_TEXT, at,
    location, near_point, nm, sheet_subject,
};
use crate::meta::CheckMeta;
use crate::{Ctx, Finding};
use draw_check::{overlap_area, shortfall, sweep};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::{DrawnWire, Shape};
use std::borrow::Cow;

/// Whether a pair can never be a finding: two wires, two pins, two things of one symbol as the library drew them,
/// a wire on the thing it connects to (a part's pin, a sheet's pin; not the body of a one-pin symbol, whose wire
/// should end at the pin's tip), a label along its own wire or on its own pin, two
/// things grouped on purpose (a note heading and its box)
pub(super) fn exempt(scene: &Scene, a: &Item, b: &Item) -> bool {
    if (a.kind.is_wire() && b.kind.is_wire()) || (a.kind == K::Pin && b.kind == K::Pin) {
        return true;
    }
    if own(a, b) && a.kind != K::Field && b.kind != K::Field {
        return true;
    }
    if scene.grouped(a, b) {
        return true;
    }
    let joined = a.tie.is_some() && a.tie == b.tie;
    let (first, second) = if a.kind.is_wire() { (a, b) } else { (b, a) };
    match (first.kind, second.kind) {
        (K::Wire, K::Pin | K::Power)
        | (K::Label, K::Pin | K::Power)
        | (K::Pin | K::Power, K::Label) => joined,
        (K::Wire, K::Body) => on_part(scene, first, second) && !one_pin(scene, second),
        (K::Wire | K::Bus, K::Sheet) => on_sheet_pin(scene, first, second),
        (K::Wire, K::Label) => joined && along(scene, first, second),
        (K::Bus, K::Label) => names_bus(scene, first, second) && along(scene, first, second),
        _ => false,
    }
}

/// Whether the wire `w` is tied to a pin of the part `body`
fn on_part(scene: &Scene, w: &Item, body: &Item) -> bool {
    w.tie
        .zip(body.owner)
        .is_some_and(|(tie, part)| scene.ties[tie].pins.iter().any(|p| p.symbol == part))
}

/// Whether the body is of a symbol with one pin shown (a test point pad, a mounting hole): nothing of its own net
/// needs to run through it
fn one_pin(scene: &Scene, body: &Item) -> bool {
    let symbol = body.owner.and_then(|o| scene.geometry.symbols.get(o));
    symbol.is_some_and(|s| s.pins.iter().filter(|p| !p.hidden).count() == 1)
}

/// Whether the wire `w` ends on a pin of the sheet box `sheet` and stays outside the box: it comes in from the pin's
/// side
fn on_sheet_pin(scene: &Scene, w: &Item, sheet: &Item) -> bool {
    let Some(s) = sheet.owner.and_then(|i| scene.geometry.sheets.get(i)) else {
        return false;
    };
    let wires = scene.geometry.wires.iter();
    let Some(seg) = wires
        .chain(&scene.geometry.buses)
        .find(|g| g.uuid == w.uuid && g.bbox() == w.rect)
    else {
        return false;
    };
    s.pins.iter().any(|p| {
        let (dx, dy) = p.side.step();
        let outward = |q: erc_model::Pt| (q.x - p.at.x) * dx + (q.y - p.at.y) * dy >= 0;
        (seg.a == p.at || seg.b == p.at) && outward(seg.a) && outward(seg.b)
    })
}

/// Whether one of the two is wired to the symbol the other belongs to; its fields do not count, they are placed by
/// hand and can be in the way of the part's own wires
fn tied(scene: &Scene, a: &Item, b: &Item) -> bool {
    let on = |t: &Item, o: &Item| {
        let symbol_thing = !matches!(o.kind, K::Field | K::Sheet | K::SheetPin | K::SheetField);
        symbol_thing
            && t.tie
                .zip(o.owner)
                .is_some_and(|(tie, part)| scene.ties[tie].pins.iter().any(|p| p.symbol == part))
    };
    on(a, b) || on(b, a)
}

/// Whether the label names the bus the line `w` is a piece of: its anchor lies on a line joined to `w`
fn names_bus(scene: &Scene, w: &Item, label: &Item) -> bool {
    let labels = &scene.geometry.labels;
    let Some(at) = labels.iter().find(|l| l.uuid == label.uuid).map(|l| l.at) else {
        return false;
    };
    let (mut joined, mut rest): (Vec<&DrawnWire>, Vec<&DrawnWire>) = scene
        .geometry
        .buses
        .iter()
        .partition(|b| b.segment().contains(at));
    let mut next = 0;
    while let Some(&line) = joined.get(next) {
        if line.uuid == w.uuid && line.bbox() == w.rect {
            return true;
        }
        let touching = |b: &&DrawnWire| {
            let (s, t) = (b.segment(), line.segment());
            s.contains(line.a) || s.contains(line.b) || t.contains(b.a) || t.contains(b.b)
        };
        let (more, left) = rest.into_iter().partition(touching);
        joined.extend::<Vec<_>>(more);
        rest = left;
        next += 1;
    }
    false
}

/// Whether the wire `w` runs the way the label's text does
fn along(scene: &Scene, w: &Item, label: &Item) -> bool {
    let labels = &scene.geometry.labels;
    labels
        .iter()
        .find(|l| l.uuid == label.uuid)
        .is_some_and(|l| l.runs.is_horizontal() == (w.rect.height() == 0))
}

/// Two things of one symbol, or of one sheet symbol
fn own(a: &Item, b: &Item) -> bool {
    let sheet = |i: &Item| matches!(i.kind, K::Sheet | K::SheetPin | K::SheetField);
    a.owner.is_some() && a.owner == b.owner && sheet(a) == sheet(b)
}

/// A field wholly inside its own body, or a caption wholly inside a sheet box, sits in free room; on the edge it
/// collides with the outline
fn in_free_room(a: &Item, b: &Item) -> bool {
    let inside = |t: &Item, r: &Item| {
        let room = (t.kind == K::Field && r.kind == K::Body && own(t, r))
            || (t.kind == K::Text && r.kind == K::Sheet);
        room && r.rect.contains(t.rect.min) && r.rect.contains(t.rect.max)
    };
    inside(a, b) || inside(b, a)
}

/// A body, pin, pin text or field each, of two different parts; power symbols and sheets are not parts here
fn two_parts(a: &Item, b: &Item) -> bool {
    let of_part = |i: &Item| {
        i.owner.is_some()
            && matches!(
                i.kind,
                K::Body | K::Pin | K::PinName | K::PinNumber | K::Field
            )
    };
    of_part(a) && of_part(b) && a.owner != b.owner
}

/// Two text boxes side by side with a shared edge: one unit in two columns
fn one_unit(a: &Item, b: &Item) -> bool {
    a.kind == K::TextBox && b.kind == K::TextBox && a.rect.touches(b.rect)
}

/// Pairs of items by a test, each pair of things once; the wires of one tie count as one wire, keeping the piece
/// with the largest overlap
fn pairs<'s>(
    scene: &'s Scene<'_>,
    mut hit: impl FnMut(&Item, &Item) -> Option<i64>,
) -> Vec<(&'s Item, &'s Item, i64)> {
    let items = &scene.items;
    let group = |i: usize| {
        if items[i].kind == K::Wire {
            // Past every item index, one group per tie
            items.len() + items[i].tie.unwrap_or(0)
        } else {
            i
        }
    };
    let hits = sweep(
        items.len(),
        group,
        |a, b| exempt(scene, &items[a], &items[b]),
        |a, b| hit(&items[a], &items[b]),
    );
    hits.into_iter()
        .map(|h| (&items[h.a], &items[h.b], h.score))
        .collect()
}

/// `DRAW-7`: a wire through a body, a power symbol or a pin stub it is not on. `DRAW-9`: every other bare overlap
pub(super) fn bare<'s>(scene: &'s Scene, wire_through: bool) -> Vec<(&'s Item, &'s Item, i64)> {
    pairs(scene, |a, b| bare_hit(a, b, wire_through))
}

/// What of `a` counts against `b`: a text box wholly around `b`, or against a wire, only its text (the border marks
/// what the note covers), a body its drawn shapes, anything else its box; `None` when nothing does
fn outline<'a>(a: &'a Item, b: &Item) -> Option<Outline<'a>> {
    if a.kind == K::TextBox && (a.rect.encloses(b.rect) || b.kind.is_wire()) {
        return a.text.map(|t| Cow::Owned(vec![Shape::Box(t)]));
    }
    if a.shapes.is_empty() {
        Some(Cow::Owned(vec![Shape::Box(a.rect)]))
    } else {
        Some(Cow::Borrowed(&a.shapes))
    }
}

/// What of an item counts against another, as [`outline`] gives it
type Outline<'a> = Cow<'a, [Shape]>;

/// The outlines of two items whose boxes are closer than `limit`: their boxes are never closer than what is drawn
/// in them
fn outlines<'a>(a: &'a Item, b: &'a Item, limit: i64) -> Option<(Outline<'a>, Outline<'a>)> {
    if a.rect.separation(b.rect) >= limit {
        return None;
    }
    Some((outline(a, b)?, outline(b, a)?))
}

/// The shared area of a pair that is not exempt, for `DRAW-7` when `wire_through`, else for `DRAW-9`
pub(super) fn bare_hit(a: &Item, b: &Item, wire_through: bool) -> Option<i64> {
    let by_wire =
        (a.kind.is_wire() && !b.kind.is_text()) || (b.kind.is_wire() && !a.kind.is_text());
    if by_wire != wire_through || in_free_room(a, b) {
        return None;
    }
    let (sa, sb) = outlines(a, b, 0)?;
    overlap_area(&sa, &sb)
}

/// How much room two parts need between them (`drawing.clearance.spacing`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spacing {
    /// Parts packed on purpose: two parts' bodies, pins and fields keep only the packed margin
    Tight,
    /// Every item keeps its own margin
    Sparse,
}

/// The clearance margins of `DRAW-34`, in nanometres
#[derive(Clone, Copy, Debug)]
pub(super) struct Margins {
    pub part: i64,
    pub power: i64,
    pub text: i64,
    /// Around a part's body, pins and fields against another part's, in tight spacing
    pub packed: i64,
    pub spacing: Spacing,
}

impl Margins {
    pub(super) fn of(cx: &Ctx, meta: &CheckMeta) -> Margins {
        let spacing = match cx.choice(meta, CLEARANCE_SPACING.name) {
            "sparse" => Spacing::Sparse,
            _ => Spacing::Tight,
        };
        Margins {
            part: nm(cx, meta, &CLEARANCE_PART),
            power: nm(cx, meta, &CLEARANCE_POWER),
            text: nm(cx, meta, &CLEARANCE_TEXT),
            packed: nm(cx, meta, &CLEARANCE_PACKED),
            spacing,
        }
    }

    /// The margins of the two items against each other. Two texts share one margin, the larger: labels and pin
    /// names on neighbouring grid rows are as far apart as text is set. A power symbol counts as text here, its box
    /// is mostly its name: two ground symbols at 5.08 mm pitch need one margin between their names, not two.
    fn between(self, a: &Item, b: &Item) -> (i64, i64) {
        let text_like = |i: &Item| i.kind.is_text() || i.kind == K::Power;
        if self.spacing == Spacing::Tight && two_parts(a, b) {
            (self.packed, self.packed)
        } else if text_like(a) && text_like(b) {
            (self.around(a).max(self.around(b)), 0)
        } else {
            (self.around(a), self.around(b))
        }
    }

    fn around(self, i: &Item) -> i64 {
        match i.kind {
            K::Body | K::Pin | K::Sheet => self.part,
            K::Power => self.power,
            K::Wire | K::Bus => 0,
            _ => self.text,
        }
    }
}

/// `DRAW-34`: boxes that overlap only with their margins; the score is how far they fall short, closest first
pub(super) fn close<'s>(
    cx: &Ctx,
    meta: &CheckMeta,
    scene: &'s Scene,
) -> Vec<(&'s Item, &'s Item, i64)> {
    close_with(scene, Margins::of(cx, meta))
}

/// [`close`] with the margins given
pub(super) fn close_with<'s>(scene: &'s Scene, m: Margins) -> Vec<(&'s Item, &'s Item, i64)> {
    let mut found = pairs(scene, |a, b| close_hit(scene, m, a, b));
    found.sort_by_key(|p| std::cmp::Reverse(p.2));
    found
}

/// How far a pair that is not exempt falls short of its margins, when the boxes stay apart bare
pub(super) fn close_hit(scene: &Scene, m: Margins, a: &Item, b: &Item) -> Option<i64> {
    if own(a, b) || tied(scene, a, b) || one_unit(a, b) || own_net(scene, a, b) {
        return None;
    }
    let (ma, mb) = m.between(a, b);
    let (a, b) = (room_of(a, b)?, room_of(b, a)?);
    let (sa, sb) = outlines(&a, &b, ma + mb)?;
    shortfall(&sa, &sb, (ma, mb))
}

/// A label beside a wire or bus of its own net: it names that line, closeness says nothing wrong. Not a wire of its
/// net that runs past a local label's text at its start or end, as at a tee under the label: the text keeps its
/// margin from that wire on its sides
fn own_net(scene: &Scene, a: &Item, b: &Item) -> bool {
    let names = |l: &Item, w: &Item| match (l.kind, w.kind) {
        (K::Label, K::Wire) => l.tie.is_some() && l.tie == w.tie && !passes_text(scene, w, l),
        (K::Label, K::Bus) => names_bus(scene, w, l),
        _ => false,
    };
    names(a, b) || names(b, a)
}

/// Whether the wire `w` runs across a local label's text and beside it, overlapping the band the text stands in,
/// as a wire through the anchor or one that ends there from the text's side does; a wire that comes to the anchor
/// from the other side and turns along the label only meets the text's baseline
fn passes_text(scene: &Scene, w: &Item, label: &Item) -> bool {
    let labels = &scene.geometry.labels;
    let Some(l) = labels.iter().find(|l| l.uuid == label.uuid) else {
        return false;
    };
    let (r, t) = (w.rect, l.bbox);
    l.kind == erc_model::LabelKind::Local
        && if l.runs.is_horizontal() {
            r.width() == 0 && r.min.y < t.max.y && r.max.y > t.min.y
        } else {
            r.height() == 0 && r.min.x < t.max.x && r.max.x > t.min.x
        }
}

/// What of `a` keeps room from `b`: a text box only its text against what is not text, its border may run close
/// by, as around a wire it points at; `None` for an empty text box there
fn room_of<'a>(a: &'a Item, b: &Item) -> Option<Cow<'a, Item>> {
    if a.kind != K::TextBox || b.kind.is_text() {
        return Some(Cow::Borrowed(a));
    }
    // KiCad wraps a text box's text inside it
    let text = a.text?.intersection(a.rect)?;
    Some(Cow::Owned(Item {
        rect: text,
        shapes: Vec::new(),
        ..a.clone()
    }))
}

/// A finding on the pair, naming both with their positions
pub(super) fn finding(
    cx: &Ctx,
    meta: &'static CheckMeta,
    scene: &Scene,
    a: &Item,
    b: &Item,
    what: String,
    fix: &str,
) -> Finding {
    let sheet = sheet_subject(cx, scene);
    let (pa, pb) = (near_point(a, b.rect), near_point(b, a.rect));
    cx.finding(meta)
        .subject(sheet)
        .scene_item(sheet, a)
        .scene_item(sheet, b)
        .location(location(scene, a, pa))
        .location(location(scene, b, pb))
        .message(format!("{} {what} {}", at(cx, a, pa), at(cx, b, pb)))
        .fix(fix)
        .build()
}

#[cfg(test)]
mod tests {
    use crate::draw::draw_9::Draw9;
    use crate::draw::draw_34::Draw34;
    use crate::testing::{fingerprints_of, fingerprints_of_with};

    /// What `check` finds on `schematic` in sparse spacing, where every item keeps its own margin
    fn sparse(check: &'static dyn crate::Check, schematic: &str) -> Vec<String> {
        let mut opts = crate::RunOptions::default();
        opts.config
            .set_text("drawing.clearance.spacing", "sparse")
            .unwrap();
        fingerprints_of_with(check, schematic, &opts)
    }

    /// A sheet with these library symbols and items
    fn sheet(items: &str) -> String {
        let field = |name: &str| {
            format!(
                "(property \"{name}\" \"\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))"
            )
        };
        let fields = ["Reference", "Value", "Footprint", "Datasheet"]
            .map(field)
            .join("");
        let pin = |at: &str| {
            format!(
                "(pin passive line (at {at}) (length 2.54) (name \"~\" (effects (font (size 1.27 1.27)))) \
                 (number \"1\" (effects (font (size 1.27 1.27)))))"
            )
        };
        format!(
            "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
             (uuid \"e9000000-0000-4000-8000-000000000000\") (paper \"A4\") (lib_symbols \
             (symbol \"Test:R\" (pin_numbers (hide yes)) (pin_names (hide yes)) {fields} \
             (symbol \"R_0_1\" (rectangle (start -1.016 -2.54) (end 1.016 2.54) (stroke (width 0.254) (type default)) (fill (type none)))) \
             (symbol \"R_1_1\" {} {})) \
             (symbol \"Test:C\" (pin_numbers (hide yes)) (pin_names (hide yes)) {fields} \
             (symbol \"C_0_1\" (polyline (pts (xy -2.032 0.762) (xy 2.032 0.762)) (stroke (width 0.508) (type default)) (fill (type none))) \
             (polyline (pts (xy -2.032 -0.762) (xy 2.032 -0.762)) (stroke (width 0.508) (type default)) (fill (type none)))) \
             (symbol \"C_1_1\" {} {})) \
             (symbol \"Test:Probe\" (pin_numbers (hide yes)) (pin_names (hide yes)) {fields} \
             (symbol \"Probe_0_1\" (polyline (pts (xy 0 0) (xy 0.5 0) (xy 3 2.5) (xy 3 3) (xy 2.5 3) (xy 0 0.5) (xy 0 0)) \
             (stroke (width 0) (type default)) (fill (type background)))) \
             (symbol \"Probe_1_1\" (pin passive line (at 0 0 90) (length 0) (name \"1\" (effects (font (size 1.27 1.27)))) \
             (number \"1\" (effects (font (size 1.27 1.27)))))))) \
             {items} (sheet_instances (path \"/\" (page \"1\"))))",
            pin("0 5.08 270"),
            pin("0 -5.08 90"),
            pin("0 3.81 270"),
            pin("0 -3.81 90"),
        )
    }

    /// A placed symbol of `lib` with reference `reference` at `x`, `y`
    fn symbol(lib: &str, reference: &str, x: f64, y: f64, n: u32) -> String {
        format!(
            "(symbol (lib_id \"Test:{lib}\") (at {x} {y} 0) (unit 1) (in_bom yes) (on_board yes) \
             (uuid \"e9000000-0000-4000-8000-0000000001{n:02}\") \
             (property \"Reference\" \"{reference}\" (at {x} {y} 0) (effects (font (size 1.27 1.27)) (hide yes))) \
             (property \"Value\" \"x\" (at {x} {y} 0) (effects (font (size 1.27 1.27)) (hide yes))) \
             (instances (project \"t\" (path \"/e9000000-0000-4000-8000-000000000000\" (reference \"{reference}\") (unit 1)))))"
        )
    }

    /// A text box `Note` with its corner at `x`, `y`
    fn text_box(x: f64, y: f64, w: f64, h: f64) -> String {
        format!(
            "(text_box \"Note\" (exclude_from_sim no) (at {x} {y} 0) (size {w} {h}) \
             (stroke (width 0.1524) (type dot)) (fill (type none)) \
             (effects (font (size 1.27 1.27)) (justify left top)) (uuid \"e9000000-0000-4000-8000-000000000200\"))"
        )
    }

    #[test]
    fn shapes_are_never_stricter_than_the_box() {
        // Bodies exactly the two part margins (2 x 1.27 mm) apart, edge to edge of the library boxes: a resistor's
        // rectangle and a capacitor's thick plates, whose strokes do not count
        let at = |r2: f64| {
            let r = symbol("R", "R1", 60.0, 60.0, 1) + &symbol("R", "R2", r2, 60.0, 2);
            sheet(&(r + &symbol("C", "C1", 54.412, 60.0, 3)))
        };
        assert_eq!(sparse(&Draw34, &at(64.572)), Vec::<String>::new());
        assert_eq!(
            sparse(&Draw34, &at(64.472)),
            ["DRAW-34:item R1 body|item R2 body|sheet /"]
        );
        // Tight spacing holds two parts only to the packed margin
        assert_eq!(fingerprints_of(&Draw34, &at(64.472)), Vec::<String>::new());
    }

    #[test]
    fn bodies_count_by_what_they_draw() {
        // Diagonal bars 2.54 mm apart: their boxes overlap, the bars do not
        let apart = sheet(
            &(symbol("Probe", "TP1", 50.0, 50.0, 1) + &symbol("Probe", "TP2", 52.54, 50.0, 2)),
        );
        assert_eq!(fingerprints_of(&Draw9, &apart), Vec::<String>::new());
        let onto = sheet(
            &(symbol("Probe", "TP1", 50.0, 50.0, 1) + &symbol("Probe", "TP2", 50.3, 50.0, 2)),
        );
        assert_eq!(
            fingerprints_of(&Draw9, &onto),
            ["DRAW-9:item TP1 body|item TP2 body|sheet /"]
        );
    }

    #[test]
    fn a_bus_meets_its_own_label_and_sheet_pin() {
        let bus = |x1: f64, y1: f64, x2: f64, y2: f64, n: u32| {
            format!(
                "(bus (pts (xy {x1} {y1}) (xy {x2} {y2})) (stroke (width 0) (type default)) \
                 (uuid \"e9000000-0000-4000-8000-0000000003{n:02}\"))"
            )
        };
        let label = |x: f64, y: f64| {
            format!(
                "(label \"{{SDA SCL}}\" (at {x} {y} 0) (effects (font (size 1.27 1.27)) (justify left bottom)) \
                 (uuid \"e9000000-0000-4000-8000-000000000400\"))"
            )
        };
        let child = "(sheet (at 81.28 45.72) (size 25.4 12.7) (stroke (width 0.1524) (type solid)) \
             (fill (color 0 0 0 0)) (uuid \"e9000000-0000-4000-8000-000000000500\") \
             (property \"Sheetname\" \"Child\" (at 81.28 45 0) (effects (font (size 1.27 1.27)) (justify left bottom))) \
             (property \"Sheetfile\" \"child.kicad_sch\" (at 81.28 59 0) (effects (font (size 1.27 1.27)) (justify left top))) \
             (pin \"{SDA SCL}\" bidirectional (at 81.28 50.8 180) (uuid \"e9000000-0000-4000-8000-000000000501\") \
             (effects (font (size 1.27 1.27)) (justify left))))";
        let line = bus(60.96, 50.8, 81.28, 50.8, 1) + &bus(60.96, 50.8, 60.96, 71.12, 2);
        let drawn = sheet(&(line.clone() + &label(63.5, 50.8) + child));
        assert_eq!(fingerprints_of(&Draw9, &drawn), Vec::<String>::new());
        assert_eq!(sparse(&Draw34, &drawn), Vec::<String>::new());
        // Another bus through the label's text
        let crossed = sheet(&(line + &label(63.5, 50.8) + &bus(66.04, 43.18, 66.04, 49.8, 3)));
        assert_eq!(fingerprints_of(&Draw9, &crossed).len(), 1);
    }

    #[test]
    fn a_text_box_around_parts_counts_by_its_text() {
        let parts = symbol("R", "R1", 60.0, 60.0, 1) + &symbol("R", "R2", 70.0, 60.0, 2);
        let around = sheet(&(parts.clone() + &text_box(55.0, 50.0, 20.0, 20.0)));
        assert_eq!(fingerprints_of(&Draw9, &around), Vec::<String>::new());
        // The border through the middle of both bodies
        let across = sheet(&(parts + &text_box(55.0, 60.0, 20.0, 10.0)));
        assert_eq!(
            fingerprints_of(&Draw9, &across),
            [
                "DRAW-9:item R1 body|item text box \"Note\"|sheet /",
                "DRAW-9:item R2 body|item text box \"Note\"|sheet /",
            ]
        );
    }
}
