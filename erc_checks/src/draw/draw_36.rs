//! `DRAW-36` Near-miss alignment: label anchors, power symbols, tie verticals or part edges on one side of a part
//! or within a window, off a shared column or row by more than zero and less than the snap distance, when one of
//! them can move onto the other's line and leave a drawing that works

use super::section::{Section, sections};
use super::{
    ALIGN_REACH, ALIGN_SNAP, ALIGN_WINDOW, HEADING_SIZE, SECTION_REACH, location, nm, sheet_subject,
};
use crate::meta::*;
use crate::{Ctx, Finding};
use draw_check::{Axis, Line, Mark, Miss, Segment, line_up};
use erc_analysis::power::{NameRole, read_name};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::{Dir, Rect};
use erc_model::{EcadPinType, LabelKind, Pt};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw36;

static META: CheckMeta = CheckMeta {
    id: "DRAW-36",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &["DRAW-10"],
    params: &[
        ALIGN_WINDOW,
        ALIGN_SNAP,
        ALIGN_REACH,
        HEADING_SIZE,
        SECTION_REACH,
    ],
};

/// An item by name and UUID: two labels of one name are two items
type ItemKey<'s> = (&'s str, &'s str);

fn item_key(item: &Item) -> ItemKey<'_> {
    (&item.name, &item.uuid)
}

/// What may line up with what: labels with labels, power symbols with power symbols, tie wires with tie wires,
/// parts with parts
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    /// Labels line up with labels of their own kind: local labels sit on stubs, ports in port columns
    Label(LabelKind),
    Power,
    Wire,
    Part,
}

/// A thing that can line up, with the lines it offers on an axis
struct Liner<'s> {
    item: &'s Item,
    class: Class,
    /// Where the lines come from: an anchor has one, a body its two edges, its centre and its pins, compared like
    /// with like
    lines: Vec<Mark>,
}

/// The kind of line a pin of a part gives. Parts of different sizes with pins on one line are lined up, so a shared
/// pin line clears the pair; pins off each other say nothing, a pin pitch is no near miss.
const PIN_LINE: u8 = 3;

/// The kind of line a body's centre gives. Bodies of different sizes cannot have both edges on one line, so an edge
/// agreeing clears the pair but only their centres can miss.
const CENTRE_LINE: u8 = 1;

fn liners<'s>(scene: &'s Scene, axis: Axis) -> Vec<Liner<'s>> {
    let g = scene.geometry;
    let mut out = Vec::new();
    let mut labels = g.labels.iter();
    for item in &scene.items {
        let lines = match item.kind {
            K::Label => {
                let l = labels.next().expect("one item per label");
                (Class::Label(l.kind), vec![(0, l.at)])
            }
            K::Power => {
                let s = item.owner.map(|o| &g.symbols[o]);
                let at = s.and_then(|s| s.pins.first()).map(|p| p.at);
                (Class::Power, vec![(0, at.unwrap_or(item.rect.center()))])
            }
            K::Wire => {
                let across = match axis {
                    Axis::X => item.rect.width(),
                    Axis::Y => item.rect.height(),
                };
                if across != 0 {
                    continue;
                }
                (Class::Wire, vec![(0, item.rect.min)])
            }
            K::Body => {
                let r = item.rect;
                let mut lines = vec![(0, r.min), (CENTRE_LINE, r.center()), (2, r.max)];
                let pins = item.owner.iter().flat_map(|o| &g.symbols[*o].pins);
                lines.extend(pins.map(|p| (PIN_LINE, p.at)));
                (Class::Part, lines)
            }
            _ => continue,
        };
        out.push(Liner {
            item,
            class: lines.0,
            lines: lines.1,
        });
    }
    out
}

/// The smallest non-zero offset between two liners' lines, when no pair of their lines agrees exactly: centres
/// always count, pins never, edges and anchors unless two parts differ in size across the axis
fn miss(axis: Axis, a: &Liner, b: &Liner, snap: i64) -> Option<Miss> {
    let span = |l: &Liner| match axis {
        Axis::X => l.item.rect.width(),
        Axis::Y => l.item.rect.height(),
    };
    let like = a.class != Class::Part || span(a) == span(b);
    axis.miss(&a.lines, &b.lines, snap, |k| {
        k == CENTRE_LINE || (k != PIN_LINE && like)
    })
}

/// One side of a miss: the liner, where it is on the axis, and whether it can move onto the other's line
type Side<'l, 's> = (&'l Liner<'s>, i64, bool);

/// Whether a liner other than a part is already in line with a neighbour of its class within `window`: moving it
/// onto another line would only trade one line for the other
fn in_line(axis: Axis, liners: &[Liner], l: &Liner, window: i64) -> bool {
    l.class != Class::Part
        && liners.iter().any(|o| {
            let apart = axis.apart(l.item.rect, o.item.rect);
            let near =
                o.class == l.class && o.item.name != l.item.name && (0..=window).contains(&apart);
            near && l.lines.iter().any(|(k, p)| {
                o.lines
                    .iter()
                    .any(|(ko, po)| ko == k && axis.of(*po) == axis.of(*p))
            })
        })
}

/// Two liners that miss each other, by how much
struct Missed<'l, 's> {
    a: Side<'l, 's>,
    b: Side<'l, 's>,
    off: i64,
}

/// The parts each label, power symbol or wire is tied to, by symbol and the side its pin leaves the body
fn sides(scene: &Scene, item: &Item) -> Vec<(usize, Dir)> {
    let Some(tie) = item.tie else {
        return Vec::new();
    };
    let g = scene.geometry;
    let parts = scene.ties[tie].pins.iter();
    parts
        .filter(|p| !g.symbols[p.symbol].power)
        .map(|p| (p.symbol, g.symbols[p.symbol].pins[p.pin].outward))
        .collect()
}

/// Where a liner's tie runs along the axis's line through `at`: the span its wires on that line cover across it,
/// with `at` itself
fn run_along(scene: &Scene, item: &Item, axis: Axis, at: Pt) -> (i64, i64) {
    let g = scene.geometry;
    let on_line = axis.of(at);
    let along = |p: Pt| match axis {
        Axis::X => p.y,
        Axis::Y => p.x,
    };
    let mut span = (along(at), along(at));
    let wires = item.tie.into_iter().flat_map(|t| &scene.ties[t].wires);
    for w in wires.map(|w| &g.wires[*w]) {
        if axis.of(w.a) == on_line && axis.of(w.b) == on_line {
            span.0 = span.0.min(along(w.a)).min(along(w.b));
            span.1 = span.1.max(along(w.a)).max(along(w.b));
        }
    }
    span
}

/// Whether lining up two liners would run one's wire into the other's: two ties side by side on neighbouring
/// lines that overlap are spacing, and one moved onto the other's line would join or cross them
fn would_join(scene: &Scene, axis: Axis, a: &Liner, b: &Liner) -> bool {
    if a.item.tie.is_none() || a.item.tie == b.item.tie {
        return false;
    }
    let (sa, sb) = (
        run_along(scene, a.item, axis, a.lines[0].1),
        run_along(scene, b.item, axis, b.lines[0].1),
    );
    sa.0 <= sb.1 && sb.0 <= sa.1
}

/// Whether a liner moved across its line by `d` leaves a drawing that works. A wire takes the wires joined at its
/// ends along, stretched or shortened; a label or a power symbol slides along its wire or stretches it. The move
/// fails when it would bend a wire at a label or power symbol, drag a wire off a part's pin or a sheet pin (that
/// moves the part), touch or cross another tie, run wire over a pin, meet three others at one point (a four-way
/// junction), or put a new wire or a label it carries over another tie's text, symbol, sheet or wire ([`blocked`]).
/// Parts are not moved.
fn movable(scene: &Scene, axis: Axis, l: &Liner, d: i64) -> bool {
    let g = scene.geometry;
    if l.class == Class::Part {
        return true;
    }
    let Some(tie) = l.item.tie.map(|t| &scene.ties[t]) else {
        return false;
    };
    let moving = match l.class {
        Class::Wire => g.wires.iter().position(|w| w.uuid == l.item.uuid),
        _ => None,
    };
    let seg = |i: &usize| g.wires[*i].segment();
    let rest: Vec<Segment> = tie
        .wires
        .iter()
        .filter(|i| Some(**i) != moving)
        .map(seg)
        .collect();
    let pins_at = |p: Pt| scene.pins().filter(|(_, pin)| pin.at == p).count();
    // The new wire drawn and, at each place the move ends on, the wire ends and pins it brings there
    let mut pieces = Vec::new();
    let mut ends = Vec::new();
    // The boxes of the labels and power symbol the move takes along, where they land
    let mut carried = Vec::new();
    let shift = |r: Rect| Rect::of(axis.shifted(r.min, d), axis.shifted(r.max, d));
    if let Some(i) = moving {
        let w = seg(&i);
        let fixed = |p: Pt| {
            let part_pin = scene
                .pins()
                .any(|(r, pin)| pin.at == p && !g.symbols[r.symbol].power);
            part_pin || g.sheets.iter().flat_map(|s| &s.pins).any(|sp| sp.at == p)
        };
        if fixed(w.a) || fixed(w.b) {
            return false;
        }
        pieces.push(Segment::new(axis.shifted(w.a, d), axis.shifted(w.b, d)));
        for e in [w.a, w.b] {
            let to = axis.shifted(e, d);
            let joined = rest.iter().any(|s| s.contains(e));
            let covered = rest.iter().any(|s| s.contains(e) && s.contains(to));
            let stub = joined && !covered;
            if stub {
                pieces.push(Segment::new(e, to));
            }
            ends.push((to, 1 + usize::from(stub) + pins_at(e)));
        }
        let labels = tie.labels.iter().map(|i| &g.labels[*i]);
        for lb in labels.filter(|lb| w.contains(lb.at)) {
            let mut items = scene.items.iter();
            let item = items.find(|it| it.kind == K::Label && it.uuid == lb.uuid);
            carried.extend(item.map(|it| shift(it.rect)));
        }
    } else {
        let p = l.lines[0].1;
        let to = axis.shifted(p, d);
        if !rest.iter().any(|s| axis.runs_across(*s) && s.contains(p)) {
            return false;
        }
        let covered = rest.iter().any(|s| s.contains(p) && s.contains(to));
        if !covered {
            pieces.push(Segment::new(p, to));
        }
        let pin = usize::from(l.class == Class::Power);
        ends.push((to, pin + usize::from(!covered)));
        carried.push(shift(l.item.rect));
    }
    for (p, brought) in ends {
        let wires: usize = rest
            .iter()
            .map(|s| {
                if p == s.a || p == s.b {
                    1
                } else {
                    2 * usize::from(s.contains(p))
                }
            })
            .sum();
        if wires + pins_at(p) + brought >= 4 {
            return false;
        }
    }
    let own_wire = |i: usize| tie.wires.contains(&i);
    // Another tie's pin anywhere on it, its own pin anywhere but at an end, or wire over a pin's stub
    let over_pin = |piece: Segment| {
        let mut pins = scene.pins();
        pins.any(|(r, pin)| {
            let (sx, sy) = pin.outward.step();
            let back = |k: i64| Pt::new(pin.at.x - sx * k, pin.at.y - sy * k);
            let end = pin.at == piece.a || pin.at == piece.b;
            let point = piece.contains(pin.at) && (!end || !tie.pins.contains(&r));
            point || (pin.length > 1 && piece.touches(Segment::new(back(1), back(pin.length))))
        })
    };
    let other_label = |piece: Segment| {
        let mut labels = g.labels.iter().enumerate();
        labels.any(|(i, lb)| !tie.labels.contains(&i) && piece.contains(lb.at))
    };
    let own = l.item.tie.expect("a tie, looked up above");
    let clear = pieces.into_iter().all(|piece| {
        let mut wires = g.wires.iter().enumerate();
        let crosses = wires.any(|(i, w)| !own_wire(i) && piece.touches(w.segment()));
        !crosses && !over_pin(piece) && !other_label(piece) && !blocked(scene, own, piece.bbox())
    });
    clear && carried.into_iter().all(|r| !blocked(scene, own, r))
}

/// Whether `r` shares area with something not on the tie `own`: a text (a note box by its text), a part's body or
/// pin, a power symbol, a sheet box, a wire
fn blocked(scene: &Scene, own: usize, r: Rect) -> bool {
    scene.items.iter().any(|i| {
        let rect = match i.kind {
            _ if i.tie == Some(own) => None,
            K::TextBox => i.text,
            K::Body | K::Pin | K::Power | K::Sheet | K::Wire | K::Bus => Some(i.rect),
            k if k.is_text() => Some(i.rect),
            _ => None,
        };
        rect.is_some_and(|x| r.overlaps(x))
    })
}

/// Whether two wires both end on pins of one symbol: they sit at its pin pitch, nothing to line up
fn one_symbol(scene: &Scene, a: &Item, b: &Item) -> bool {
    let symbols = |i: &Item| {
        let g = scene.geometry;
        let tie = i.tie.map(|t| &scene.ties[t]);
        let pins = tie.into_iter().flat_map(|t| &t.pins);
        pins.filter(|p| !g.symbols[p.symbol].power)
            .map(|p| p.symbol)
            .collect::<Vec<_>>()
    };
    let (sa, sb) = (symbols(a), symbols(b));
    sa.iter().any(|s| sb.contains(s))
}

/// Whether two parts are worth lining up: of one size across the axis, or wired to each other by a signal (a net
/// without a power symbol). Unrelated parts of different sizes only happen to stand near each other.
fn akin(scene: &Scene, axis: Axis, a: &Liner, b: &Liner) -> bool {
    let span = |l: &Liner| match axis {
        Axis::X => l.item.rect.width(),
        Axis::Y => l.item.rect.height(),
    };
    if span(a) == span(b) {
        return true;
    }
    let g = scene.geometry;
    let (Some(pa), Some(pb)) = (a.item.owner, b.item.owner) else {
        return false;
    };
    scene.ties.iter().any(|t| {
        let has = |s: usize| t.pins.iter().any(|p| p.symbol == s);
        has(pa) && has(pb) && !t.pins.iter().any(|p| g.symbols[p.symbol].power)
    })
}

/// Whether a part passes along the axis's line: its pins leave both ways along the line and none across it, as a
/// resistor or a diode drawn upright does in a column. Two such parts stacked on one line are a chain, whatever
/// their sizes, rotations or nets.
fn passes_along(scene: &Scene, axis: Axis, item: &Item) -> bool {
    let Some(s) = item.owner.map(|o| &scene.geometry.symbols[o]) else {
        return false;
    };
    let leaves = |d: Dir| s.pins.iter().any(|p| p.outward == d);
    let (ways, across) = match axis {
        Axis::X => ([Dir::Up, Dir::Down], [Dir::Left, Dir::Right]),
        Axis::Y => ([Dir::Left, Dir::Right], [Dir::Up, Dir::Down]),
    };
    ways.into_iter().all(leaves) && !across.into_iter().any(leaves)
}

/// Whether two parts stand at the same rotation, half a turn apart counting as the same: their outlines then lie
/// the same way. A part a quarter turn off has the edges and centre of another outline: a test point at 180 degrees
/// and one at 90 degrees never line up body to body.
fn same_turn(scene: &Scene, a: &Item, b: &Item) -> bool {
    let turn = |i: &Item| {
        i.owner
            .map(|o| scene.geometry.symbols[o].rotation.rem_euclid(180))
    };
    turn(a) == turn(b)
}

/// What lines up inside a section, with the side a ladder is pulled to: rows of ground and of supply symbols with
/// rail labels, columns of input and of output ports
struct Ladder<'s> {
    what: &'static str,
    axis: Axis,
    /// The line is the one furthest this way when no line has more members
    low_wins: bool,
    members: Vec<(i64, &'s Item)>,
}

/// The ports and symbols of a section by what they are
fn ladders<'s>(scene: &'s Scene, section: &Section<'s>) -> [Ladder<'s>; 4] {
    let g = scene.geometry;
    let ladder = |what, axis, low_wins| Ladder {
        what,
        axis,
        low_wins,
        members: Vec::new(),
    };
    let mut out = [
        ladder("ground symbols", Axis::Y, false),
        ladder("supplies", Axis::Y, true),
        ladder("input ports", Axis::X, true),
        ladder("output ports", Axis::X, false),
    ];
    let labels: Vec<&Item> = scene.items.iter().filter(|i| i.kind == K::Label).collect();
    for item in &section.items {
        match item.kind {
            K::Power => {
                let Some(s) = item.owner.map(|o| &g.symbols[o]) else {
                    continue;
                };
                let at = s.pins.first().map_or(s.at, |p| p.at);
                let ground = matches!(read_name(&s.value, false).role, NameRole::Ground(_));
                out[usize::from(!ground)].members.push((at.y, *item));
            }
            K::Label => {
                let i = labels.iter().position(|l| std::ptr::eq(*l, *item));
                let Some(l) = i.map(|i| &g.labels[i]) else {
                    continue;
                };
                let rail = matches!(read_name(&l.text.text, false).role, NameRole::Rail(_));
                if rail && (!l.runs.is_horizontal() || rises(scene, l.at)) {
                    out[1].members.push((l.at.y, *item));
                } else if l.runs.is_horizontal() && !loops(scene, item) {
                    // A local label's text runs along its stub to the block, a flag away from it
                    let inward = l.kind == LabelKind::Local;
                    let left = (l.runs == Dir::Right) == inward;
                    out[if left { 2 } else { 3 }].members.push((l.at.x, *item));
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether a vertical wire meets the point: a rail label there tops a riser, on a horizontal stub alone it is a
/// port, as on a connector's pin
fn rises(scene: &Scene, at: Pt) -> bool {
    let wires = &scene.geometry.wires;
    wires
        .iter()
        .any(|w| w.a.x == w.b.x && w.segment().contains(at))
}

/// Whether the label's wires run from an output of one part back into the same part and nowhere else, as an
/// amplifier's feedback loop does: the label names the loop, it is no port of the section. Two contacts of one relay
/// tied together are no loop.
fn loops(scene: &Scene, label: &Item) -> bool {
    let Some(pins) = label.tie.map(|t| &scene.ties[t].pins) else {
        return false;
    };
    let symbols = &scene.geometry.symbols;
    let output = |p: &erc_analysis::scene::PinRef| {
        symbols[p.symbol]
            .pins
            .get(p.pin)
            .is_some_and(|d| d.etype == EcadPinType::Output)
    };
    pins.len() >= 2 && pins.iter().all(|p| p.symbol == pins[0].symbol) && pins.iter().any(output)
}

/// A finding on the members of a section that form a ladder off their row or column
fn ladder_finding(
    cx: &Ctx,
    scene: &Scene,
    section: &Section,
    ladder: &Ladder,
    line: &Line<&Item>,
) -> Finding {
    let sheet = sheet_subject(cx, scene);
    let n = ladder.axis.name();
    let what = ladder.what;
    let off: Vec<String> = line
        .off
        .iter()
        .map(|(v, i)| format!("{} at {n} {}", i.name, cx.units().coord(*v)))
        .collect();
    let at = |i: &Item| i.rect.center();
    let mut f = cx
        .finding(&META)
        .subject(sheet)
        .item(sheet, format!("section {} {what}", section.title))
        .key(n);
    for (_, i) in &line.off {
        f = f.location(location(scene, i, at(i))).key(i.uuid.clone());
    }
    f.message(format!(
        "section {}: {what} line up at {n} {}, off it: {}",
        section.title,
        cx.units().coord(line.at),
        off.join(", ")
    ))
    .fix("put them on one line, or clearly apart")
    .build()
}

/// A wire is pointed at its middle: its ends are corners other wires share
fn point(l: &Liner) -> Pt {
    match l.class {
        Class::Wire => l.item.rect.center(),
        _ => l.lines[0].1,
    }
}

/// An item off its group's line: where it is, and the items on the line it misses with by how much
type Off<'l, 's> = (&'l Liner<'s>, i64, Vec<(&'l Liner<'s>, i64)>);

/// The findings of one axis's misses on a sheet. Misses that share an item are a group; the line most of the
/// group's items are on is its line, and each item off it is one finding against the items on it. A group with no
/// such line, or a miss between two items off it, is reported as the pair.
fn group_findings(cx: &Ctx, scene: &Scene, axis: Axis, missed: Vec<Missed>) -> Vec<Finding> {
    // Groups by joining misses that share an item
    let mut group: Vec<usize> = (0..missed.len()).collect();
    fn root(group: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while group[r] != r {
            r = group[r];
        }
        group[i] = r;
        r
    }
    let mut first: BTreeMap<ItemKey, usize> = BTreeMap::new();
    for (i, m) in missed.iter().enumerate() {
        for l in [m.a.0, m.b.0] {
            let j = *first.entry(item_key(l.item)).or_insert(i);
            let (ri, rj) = (root(&mut group, i), root(&mut group, j));
            group[ri] = rj;
        }
    }
    let mut groups: BTreeMap<usize, Vec<&Missed>> = BTreeMap::new();
    for (i, m) in missed.iter().enumerate() {
        groups.entry(root(&mut group, i)).or_default().push(m);
    }
    let mut out = Vec::new();
    for misses in groups.into_values() {
        let mut on: BTreeMap<i64, BTreeSet<ItemKey>> = BTreeMap::new();
        for m in &misses {
            for (l, v, _) in [m.a, m.b] {
                on.entry(v).or_default().insert(item_key(l.item));
            }
        }
        let most = on.values().map(BTreeSet::len).max().unwrap_or(0);
        let line = on.iter().find(|(_, s)| s.len() == most).map(|(v, _)| *v);
        let line = line.filter(|_| most > 1);
        // Each item off the line, with the items on it it misses and by how much
        let mut off: BTreeMap<ItemKey, Off> = BTreeMap::new();
        for m in misses {
            // The item off the line, when it is the one that can move onto it
            let o = match line {
                Some(line) if m.b.1 == line && m.a.2 => Some((m.a, m.b.0)),
                Some(line) if m.a.1 == line && m.b.2 => Some((m.b, m.a.0)),
                _ => None,
            };
            let Some(((o, v, _), partner)) = o else {
                out.push(pair_finding(cx, scene, axis, m.a, m.b, m.off));
                continue;
            };
            let e = off.entry(item_key(o.item)).or_insert((o, v, Vec::new()));
            e.2.push((partner, m.off));
        }
        for (o, v, mut partners) in off.into_values() {
            partners.sort_by_key(|(p, d)| (*d, item_key(p.item)));
            let names: BTreeSet<&str> =
                partners.iter().map(|(p, _)| p.item.name.as_str()).collect();
            // Several wires of one tie are one partner
            if names.len() == 1 {
                let (p, d) = partners[0];
                let line = line.expect("off a line");
                out.push(pair_finding(
                    cx,
                    scene,
                    axis,
                    (o, v, true),
                    (p, line, false),
                    d,
                ));
                continue;
            }
            out.push(off_finding(
                cx,
                scene,
                axis,
                (o, v),
                line.expect("off a line"),
                &partners,
            ));
        }
    }
    out
}

/// A miss between two items; when only one can move onto the other's line, the message says which
fn pair_finding(
    cx: &Ctx,
    scene: &Scene,
    axis: Axis,
    (a, va, a_moves): Side,
    (b, vb, b_moves): Side,
    off: i64,
) -> Finding {
    let sheet = sheet_subject(cx, scene);
    let n = axis.name();
    let (u, len) = (cx.units(), cx.units().len(off));
    let (message, fix) = match (a_moves, b_moves) {
        (true, false) | (false, true) => {
            let ((m, vm), (s, vs)) = if a_moves {
                ((a, va), (b, vb))
            } else {
                ((b, vb), (a, va))
            };
            let (from, to) = (u.coord(vm), u.coord(vs));
            let name = (&m.item.name, &s.item.name);
            let message = format!(
                "{} at {n} {from} could move to {n} {to}, in line with {}: {len}",
                name.0, name.1
            );
            (message, "move it onto that line, or clearly away")
        }
        _ => {
            let (from, to) = (u.coord(va), u.coord(vb));
            let message = format!(
                "{} at {n} {from}, {} at {n} {to}: {len}",
                a.item.name, b.item.name
            );
            (message, "line them up, or move one clearly away")
        }
    };
    cx.finding(&META)
        .subject(sheet)
        .scene_item(sheet, a.item)
        .scene_item(sheet, b.item)
        .key(n)
        .location(location(scene, a.item, point(a)))
        .location(location(scene, b.item, point(b)))
        .message(message)
        .fix(fix)
        .build()
}

/// An item off the line of several others: `partners` nearest first
fn off_finding(
    cx: &Ctx,
    scene: &Scene,
    axis: Axis,
    (o, v): (&Liner, i64),
    line: i64,
    partners: &[(&Liner, i64)],
) -> Finding {
    let sheet = sheet_subject(cx, scene);
    let n = axis.name();
    let mut f = cx
        .finding(&META)
        .subject(sheet)
        .scene_item(sheet, o.item)
        .key(n);
    for (p, _) in partners {
        f = f.scene_item(sheet, p.item);
    }
    let mut names: Vec<&str> = Vec::new();
    for (p, _) in partners {
        if !names.contains(&p.item.name.as_str()) {
            names.push(&p.item.name);
        }
    }
    let shown = match names.len() {
        0..=3 => names.join(", "),
        k => format!("{} and {} more", names[..3].join(", "), k - 3),
    };
    let off = partners.first().map_or(0, |(_, d)| *d);
    f.location(location(scene, o.item, point(o)))
        .location(location(scene, partners[0].0.item, point(partners[0].0)))
        .message(format!(
            "{} at {n} {}, off the {} at {n} {} of {shown}: {}",
            o.item.name,
            cx.units().coord(v),
            axis.line(),
            cx.units().coord(line),
            cx.units().len(off)
        ))
        .fix("put it on their line, or clearly apart")
        .build()
}

impl Check for Draw36 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two liners of one class in line with each other, not alongside: neighbours by the window or by being on
    /// the same side of one part, compared along that side, never farther apart than the reach. Two ties whose
    /// wires would join or cross on one line are neighbouring rows, not a miss, and neither is a pair where neither
    /// can move onto the other's line ([`movable`]). Parallel wires and parts side by side are spacing, not a
    /// missed column. Pairs that share an item are one group: an item off the line most of the group is on is one
    /// finding against them. Then each section's ladders: its ground symbols, its supplies, its input and its
    /// output ports off their row or column.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let window = nm(cx, &META, &ALIGN_WINDOW);
        let snap = nm(cx, &META, &ALIGN_SNAP);
        let share = cx.param(&META, ALIGN_REACH.name);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let (w, h) = scene.geometry.paper_size;
            let reach = (w.max(h) as f64 * share).round() as i64;
            for axis in [Axis::X, Axis::Y] {
                let liners = liners(scene, axis);
                let lined: Vec<bool> = liners
                    .iter()
                    .map(|l| in_line(axis, &liners, l, window))
                    .collect();
                let mut found: BTreeMap<(ItemKey, ItemKey), Missed> = BTreeMap::new();
                for (i, a) in liners.iter().enumerate() {
                    for (j, b) in liners.iter().enumerate().skip(i + 1) {
                        if a.class != b.class || a.item.name == b.item.name {
                            continue;
                        }
                        let apart = axis.apart(a.item.rect, b.item.rect);
                        if apart < 0 || apart > reach {
                            continue;
                        }
                        if a.class == Class::Wire && one_symbol(scene, a.item, b.item) {
                            continue;
                        }
                        if a.class == Class::Part
                            && !(passes_along(scene, axis, a.item)
                                && passes_along(scene, axis, b.item))
                            && !(same_turn(scene, a.item, b.item) && akin(scene, axis, a, b))
                        {
                            continue;
                        }
                        // A side of a part is a column (left, right) or a row (top, bottom): along it its labels
                        // line up, across it they sit on the part's pin rows
                        let same_side = {
                            let sb = sides(scene, b.item);
                            let along =
                                |s: &&(usize, Dir)| s.1.is_horizontal() == (axis == Axis::X);
                            sides(scene, a.item)
                                .iter()
                                .filter(along)
                                .any(|s| sb.contains(s))
                        };
                        if apart > window && !same_side {
                            continue;
                        }
                        let Some(Miss { off, a: va, b: vb }) = miss(axis, a, b, snap) else {
                            continue;
                        };
                        if a.class != Class::Part && would_join(scene, axis, a, b) {
                            continue;
                        }
                        let (ma, mb) = (
                            !lined[i] && movable(scene, axis, a, vb - va),
                            !lined[j] && movable(scene, axis, b, va - vb),
                        );
                        if !ma && !mb {
                            continue;
                        }
                        // Two items of one name (two labels `SDA`) are two pairs
                        let key = (item_key(a.item), item_key(b.item));
                        let key = (key.0.min(key.1), key.0.max(key.1));
                        let m = Missed {
                            a: (a, va, ma),
                            b: (b, vb, mb),
                            off,
                        };
                        if found.get(&key).is_none_or(|e| off < e.off) {
                            found.insert(key, m);
                        }
                    }
                }
                out.extend(group_findings(
                    cx,
                    scene,
                    axis,
                    found.into_values().collect(),
                ));
            }
            for section in sections(cx, &META, scene) {
                for ladder in ladders(scene, &section) {
                    for line in line_up(&ladder.members, snap, ladder.low_wins) {
                        out.push(ladder_finding(cx, scene, &section, &ladder, &line));
                    }
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw36));

#[cfg(test)]
mod tests {
    use crate::testing::fingerprints_of;

    /// A sheet with these items
    fn sheet(items: &str) -> String {
        format!(
            "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
             (uuid \"e9000000-0000-4000-8000-000000000000\") (paper \"A4\") (lib_symbols) \
             {items} (sheet_instances (path \"/\" (page \"1\"))))"
        )
    }

    /// A wire along y from `x0` to `x1`
    fn wire(n: u32, y: f64, x0: f64, x1: f64) -> String {
        format!(
            "(wire (pts (xy {x0} {y}) (xy {x1} {y})) (stroke (width 0) (type default)) \
             (uuid \"e9000000-0000-4000-8000-0000000003{n:02}\"))"
        )
    }

    /// A note with its text's left end at `x`, `y`
    fn note(n: u32, x: f64, y: f64) -> String {
        format!(
            "(text \"A note across\" (exclude_from_sim no) (at {x} {y} 0) \
             (effects (font (size 1.27 1.27)) (justify left)) (uuid \"e9000000-0000-4000-8000-0000000004{n:02}\"))"
        )
    }

    #[test]
    fn a_move_must_not_run_over_text() {
        let wires = wire(1, 50.0, 50.0, 60.0) + &wire(2, 51.27, 65.0, 75.0);
        assert_eq!(
            fingerprints_of(&super::Draw36, &sheet(&wires)),
            ["DRAW-36:item wire of x 50 y 50|item wire of x 65 y 51.27|sheet /"]
        );
        // A note on each wire's way to the other's line
        let notes = wires + &note(1, 50.0, 51.27) + &note(2, 64.0, 50.0);
        assert_eq!(
            fingerprints_of(&super::Draw36, &sheet(&notes)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_line_kept_is_not_traded_for_another() {
        // Each of the two rows has two wires on it: none is moved off its row onto the other
        let rows = wire(1, 50.0, 50.0, 58.0)
            + &wire(2, 50.0, 62.0, 70.0)
            + &wire(3, 51.27, 75.0, 83.0)
            + &wire(4, 51.27, 87.0, 95.0);
        assert_eq!(
            fingerprints_of(&super::Draw36, &sheet(&rows)),
            Vec::<String>::new()
        );
    }

    /// A narrow part `R` with a pin above and below and a wide part `W` with a third pin on its left, placed at `r`
    /// and `w`: `W` does not pass along a column
    fn parts(r: (f64, f64), w: (f64, f64), wires: &str) -> String {
        let pins = "(pin passive line (at 0 5.08 270) (length 2.54) (name \"~\" (effects (font (size 1.27 1.27)))) \
                    (number \"1\" (effects (font (size 1.27 1.27))))) \
                    (pin passive line (at 0 -5.08 90) (length 2.54) (name \"~\" (effects (font (size 1.27 1.27)))) \
                    (number \"2\" (effects (font (size 1.27 1.27)))))";
        let side = "(pin passive line (at -5.08 0 0) (length 2.54) (name \"~\" (effects (font (size 1.27 1.27)))) \
                    (number \"3\" (effects (font (size 1.27 1.27)))))";
        let lib = |name: &str, half: f64, extra: &str| {
            format!(
                "(symbol \"Test:{name}\" (pin_numbers (hide yes)) (pin_names (hide yes)) \
                 (property \"Reference\" \"{name}\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes))) \
                 (symbol \"{name}_0_1\" (rectangle (start -{half} -2.54) (end {half} 2.54) (stroke (width 0.254) (type default)) (fill (type none)))) \
                 (symbol \"{name}_1_1\" {pins} {extra}))"
            )
        };
        let place = |name: &str, at: (f64, f64), n: u32| {
            format!(
                "(symbol (lib_id \"Test:{name}\") (at {} {} 0) (unit 1) (in_bom yes) (on_board yes) \
                 (uuid \"e9000000-0000-4000-8000-0000000005{n:02}\") \
                 (property \"Reference\" \"{name}1\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes))) \
                 (instances (project \"t\" (path \"/e9000000-0000-4000-8000-000000000000\" (reference \"{name}1\") (unit 1)))))",
                at.0, at.1
            )
        };
        format!(
            "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
             (uuid \"e9000000-0000-4000-8000-000000000000\") (paper \"A4\") (lib_symbols {} {}) {} {} {wires} \
             (sheet_instances (path \"/\" (page \"1\"))))",
            lib("R", 1.016, ""),
            lib("W", 2.54, side),
            place("R", r, 1),
            place("W", w, 2),
        )
    }

    /// A wire from `a` to `b`
    fn segment(n: u32, a: (f64, f64), b: (f64, f64)) -> String {
        format!(
            "(wire (pts (xy {} {}) (xy {} {})) (stroke (width 0) (type default)) \
             (uuid \"e9000000-0000-4000-8000-0000000006{n:02}\"))",
            a.0, a.1, b.0, b.1
        )
    }

    #[test]
    fn parts_of_two_sizes_line_up_only_when_wired() {
        // A narrow part above a wide one, their centres 2.54 mm off a column
        let apart = parts((50.0, 50.0), (52.54, 70.0), "");
        assert_eq!(
            fingerprints_of(&super::Draw36, &apart),
            Vec::<String>::new()
        );
        let wired = segment(1, (50.0, 55.08), (50.0, 60.0))
            + &segment(2, (50.0, 60.0), (52.54, 60.0))
            + &segment(3, (52.54, 60.0), (52.54, 64.92));
        assert_eq!(
            fingerprints_of(&super::Draw36, &parts((50.0, 50.0), (52.54, 70.0), &wired)),
            ["DRAW-36:item R1 body|item W1 body|sheet /"]
        );
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_near_miss"),
            ["DRAW-36:item label AAA|item label BBB|sheet /"]
        );
    }

    /// A wire's end is a corner other wires share: the finding points at its middle
    #[test]
    fn points_at_a_wire_s_middle() {
        let report = crate::testing::report_with(
            &super::Draw36,
            "draw-36_neighbour_rows",
            &Default::default(),
        );
        let locations = report.findings.iter().flat_map(|f| &f.locations);
        let wires = locations.filter(|l| l.what.starts_with("wire"));
        let at: Vec<_> = wires.map(|l| l.at).collect();
        assert_eq!(at, [Some((118.11, 50.8)), Some((140.97, 53.34))]);
    }

    /// Rows that would cross another tie lined up and a wire that would make a four-way junction say nothing; a
    /// label off a column of three is one finding against all three
    #[test]
    fn only_what_can_be_lined_up() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_unrealisable"),
            ["DRAW-36:item label G1|item label G2|item label G3|item label G4|sheet /"]
        );
    }

    /// Nothing farther apart than the reach is compared
    #[test]
    fn reach_is_a_share_of_the_page() {
        let mut opts = crate::RunOptions::default();
        opts.config
            .params
            .insert("drawing.align.reach".into(), 0.001);
        let report = crate::testing::report_with(&super::Draw36, "draw-36_unrealisable", &opts);
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }

    #[test]
    fn ladder_in_a_section() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_section_ladder"),
            [
                "DRAW-36:item label IN0|item label IN1|sheet /",
                "DRAW-36:item label IN1|item label IN2|sheet /",
                "DRAW-36:item section Ladder ground symbols|sheet /",
                "DRAW-36:item section Ladder input ports|sheet /"
            ]
        );
    }

    /// A diode turned upright above a resistor and a resistor above an unwired capacitor, each 2.54 mm off a
    /// column, and ground symbols 1.27 mm off a row under a heading that is not bold (b201a Supply A, D602, R615,
    /// Q601, R617). A diode above a resistor on one column says nothing.
    #[test]
    fn parts_passing_along_a_column_and_a_plain_heading() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_port_section"),
            [
                "DRAW-36:item C1 body|item R2 body|sheet /",
                "DRAW-36:item D1 body|item R1 body|sheet /",
                "DRAW-36:item section Port ground symbols|sheet /"
            ]
        );
    }

    /// FB names a buffer's feedback loop and +12V sits on a connector pin's stub, each near a ladder (b201a MBIAS,
    /// P_3V3_DCDC): neither is a port or a supply off its line. LINK ties two contacts of one relay and stays a port
    /// off its column (b201a A_CC1).
    #[test]
    fn loop_and_pin_stub_labels_stay_off_ladders() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_loop_and_stub_labels"),
            [
                "DRAW-36:item label CTL|item label LINK|sheet /",
                "DRAW-36:item label FB|item label IN|sheet /",
                "DRAW-36:item section Relay input ports|sheet /"
            ]
        );
    }

    /// TP1 at 180 degrees and TP2 at 90 degrees miss by 2.03 mm (b153b TP505, TP506): parts a quarter turn
    /// apart are no pair. TP3 and TP4, both at 90 degrees, are, and so are TP5 at 0 and TP6 at 180 degrees.
    #[test]
    fn parts_pair_only_at_one_rotation() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw36, "draw-36_turned_parts"),
            [
                "DRAW-36:item TP3 body|item TP4 body|sheet /",
                "DRAW-36:item TP5 body|item TP6 body|sheet /"
            ]
        );
    }
}
