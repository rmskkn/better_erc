//! `DRAW-56` Net in pieces where a wire would do: a small part joined by a label to another piece of its net on the
//! same sheet, where a wire, with the part moved if need be, would join them

use super::draw_52::{self, groups};
use super::links::{Placed, placed, symbol_item};
use super::wiring::{Away, GRID, Wiring, stays, window};
use super::{
    CLEARANCE_PART, CLEARANCE_POWER, CLEARANCE_TEXT, STEP, W_BEND, W_CROSS, W_CROSS_NEAR, W_LEN,
    location, sheet_subject,
};
use crate::meta::*;
use crate::units::Units;
use crate::{Ctx, Finding};
use draw_check::{End, Route, Score};
use erc_analysis::power::{NameRole, read_name};
use erc_analysis::scene::{Item, ItemKind, PinRef, Scene};
use erc_model::design::{EcadPinType, LabelKind};
use erc_model::geometry::{Dir, DrawnSymbol, Rect};
use erc_model::{NetId, PartId, Pt};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw56;

const PLACES_MAX: Param = Param {
    name: "places_max",
    default: 3.0,
    unit: "",
    doc: "most places a net joins on its sheet and still wants wires; more is a bus or a shared line, a label by right",
    choices: &[],
};

const CAPS_MAX: Param = Param {
    name: "caps_max",
    default: 3.0,
    unit: "",
    doc: "most capacitors from a rail to ground on a sheet that are always wired to the supply pin; more are wired \
          only where a route is free as drawn, else they may stand as a block of their own",
    choices: &[],
};

const COST_MAX: Param = Param {
    name: "cost_max",
    default: 20.0,
    unit: "",
    doc: "routing cost above which the part is moved to its partner rather than wired where it stands",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-56",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &["DRAW-52", "DRAW-54"],
    params: &[
        PLACES_MAX,
        CAPS_MAX,
        COST_MAX,
        W_LEN,
        W_BEND,
        W_CROSS,
        W_CROSS_NEAR,
        STEP,
        CLEARANCE_PART,
        CLEARANCE_POWER,
        CLEARANCE_TEXT,
    ],
};

/// The settings of one run
struct Limits {
    parts_max: usize,
    pins_max: usize,
    places_max: usize,
    caps_max: usize,
    cost_max: f64,
}

/// What every join of a run reads
struct Run<'r, 's, 'a> {
    sheet: &'r Sheet<'s, 'a>,
    wiring: &'r Wiring,
    limits: &'r Limits,
    units: Units,
}

/// What a tie is joined to
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    /// Any pin or wire of a piece of its net
    Piece,
    /// A supply pin of the rail; `routed`: only where a route is free as drawn
    Supply { routed: bool },
}

/// A sheet with its parts sorted into groups and its ties by name
struct Sheet<'s, 'a> {
    scene: &'s Scene<'a>,
    parts: Vec<Placed>,
    groups: Vec<Vec<usize>>,
    /// The group of each placed symbol, by symbol index
    group_of: BTreeMap<usize, usize>,
    /// The ties each signal label name or power symbol name is on
    by_name: BTreeMap<String, Vec<usize>>,
}

impl<'s, 'a> Sheet<'s, 'a> {
    fn of(cx: &Ctx, scene: &'s Scene<'a>) -> Self {
        let parts = placed(cx, scene);
        let groups = groups(&parts);
        let mut group_of = BTreeMap::new();
        for (k, g) in groups.iter().enumerate() {
            for i in g {
                group_of.insert(parts[*i].symbol, k);
            }
        }
        let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for t in 0..scene.ties.len() {
            for name in names(scene, t) {
                by_name.entry(name).or_default().push(t);
            }
        }
        Sheet {
            scene,
            parts,
            groups,
            group_of,
            by_name,
        }
    }

    /// Which place a tie is: the group of a part on it, or the tie itself for a label or a port alone
    fn place(&self, tie: usize) -> usize {
        let g = self.scene.geometry;
        let on = self.scene.ties[tie].pins.iter();
        on.filter(|p| !g.symbols[p.symbol].power)
            .filter_map(|p| self.group_of.get(&p.symbol))
            .min()
            .copied()
            .unwrap_or(self.groups.len() + tie)
    }

    /// The other ties on this sheet that carry one of `tie`'s names
    fn pieces(&self, tie: usize) -> Vec<usize> {
        let mut out: BTreeSet<usize> = BTreeSet::new();
        for name in names(self.scene, tie) {
            out.extend(self.by_name.get(&name).into_iter().flatten().copied());
        }
        out.remove(&tie);
        out.into_iter().collect()
    }
}

/// The names a tie carries: its signal labels and its power symbols
fn names(scene: &Scene, tie: usize) -> BTreeSet<String> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let labels = t.labels.iter().map(|l| &g.labels[*l]).filter(|l| {
        matches!(
            l.kind,
            LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical
        )
    });
    let power = t
        .pins
        .iter()
        .map(|p| &g.symbols[p.symbol])
        .filter(|s| s.power);
    labels
        .map(|l| l.text.text.clone())
        .chain(power.map(|s| s.value.clone()))
        .collect()
}

/// Whether a tie has a power or ground symbol
fn powered(scene: &Scene, tie: usize) -> bool {
    let g = scene.geometry;
    scene.ties[tie]
        .pins
        .iter()
        .any(|p| g.symbols[p.symbol].power)
}

fn role(name: &str) -> NameRole {
    read_name(name, false).role
}

/// What a group of small parts needs, one entry per tie joined by a label
struct Join {
    tie: usize,
    name: String,
    /// The piece it joins, named for a person
    partner: String,
    how: How,
}

enum How {
    /// A free route as drawn, ending on this pin or wire
    Wire { route: Route, to: String },
    /// No route in place: the part moved beside the partner, and wired there
    Move(Move),
    /// No route and no place beside the partner that keeps the margins: room to make beside these pins
    Room { to: String },
}

/// A move of one symbol of the group, the rest of the group with it, and the wire from its pin once moved
struct Move {
    symbol: usize,
    /// The pin's number
    pin: String,
    at: Pt,
    rotation: i32,
    route: Route,
    to: String,
}

/// The ends a wire from `tie` may start at: its small parts' pins, leaving outward, and its wires
fn starts(scene: &Scene, tie: usize) -> Vec<End> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let pins = t.pins.iter().map(|p| &g.symbols[p.symbol].pins[p.pin]);
    let wires = t.wires.iter().map(|w| End::On(g.wires[*w].segment()));
    pins.map(|p| End::Point(p.at, Some(p.outward)))
        .chain(wires)
        .collect()
}

/// The ends a wire to `tie` may reach: the pins of parts on it (or only its supply pins), arriving against the pin;
/// its wires; a label or port alone, from its wire side
fn goals(scene: &Scene, tie: usize, supply_only: bool) -> Vec<End> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let mut out: Vec<End> = Vec::new();
    for p in &t.pins {
        let s = &g.symbols[p.symbol];
        let pin = &s.pins[p.pin];
        if !s.power && (!supply_only || pin.etype == EcadPinType::PowerIn) {
            out.push(End::Point(pin.at, Some(pin.outward.opposite())));
        }
    }
    out.extend(t.wires.iter().map(|w| End::On(g.wires[*w].segment())));
    if t.pins.is_empty() && t.wires.is_empty() {
        out.extend(t.labels.iter().map(|l| {
            let l = &g.labels[*l];
            End::Point(l.at, Some(l.runs))
        }));
    }
    out
}

/// What a route's end lands on, named for a person: a pin, or a wire of the piece it joins
fn landing(scene: &Scene, ties: &[usize], end: Pt, units: Units) -> String {
    let g = scene.geometry;
    for t in ties {
        for p in &scene.ties[*t].pins {
            let s = &g.symbols[p.symbol];
            if !s.power && s.pins[p.pin].at == end {
                return format!("{}.{}", s.reference, s.pins[p.pin].number);
            }
        }
    }
    let on = |t: &&usize| {
        scene.ties[**t]
            .wires
            .iter()
            .any(|w| g.wires[*w].segment().contains(end))
    };
    let whose = ties
        .iter()
        .find(on)
        .map_or_else(String::new, |t| format!(" of {}", piece_name(scene, *t)));
    format!("the wire{whose} at {}", units.xy(end.x, end.y))
}

/// A partner piece, named for a person: its largest part, else the sheet pin its wire ends on, else its port
fn piece_name(scene: &Scene, tie: usize) -> String {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let mut parts: Vec<&DrawnSymbol> = t
        .pins
        .iter()
        .map(|p| &g.symbols[p.symbol])
        .filter(|s| !s.power)
        .collect();
    parts.sort_by(|a, b| {
        (b.pins.len().cmp(&a.pins.len()))
            .then_with(|| erc_model::natural_cmp(&a.reference, &b.reference))
    });
    if let Some(first) = parts.first() {
        return first.reference.clone();
    }
    let ends: Vec<Pt> = t
        .wires
        .iter()
        .flat_map(|w| [g.wires[*w].a, g.wires[*w].b])
        .collect();
    let sheet_pin = g
        .sheets
        .iter()
        .flat_map(|s| s.pins.iter().map(move |p| (s, p)))
        .find(|(_, p)| ends.contains(&p.at));
    if let Some((s, p)) = sheet_pin {
        return format!("sheet {} pin {}", s.name, p.name);
    }
    t.labels
        .iter()
        .map(|l| &g.labels[*l])
        .find(|l| l.kind == LabelKind::Hierarchical)
        .map_or_else(
            || "its label".to_owned(),
            |l| format!("port {}", l.text.text),
        )
}

/// A direction turned clockwise on the sheet, `k` quarter turns
fn turned(d: Dir, k: u8) -> Dir {
    (0..k).fold(d, |d, _| match d {
        Dir::Right => Dir::Down,
        Dir::Down => Dir::Left,
        Dir::Left => Dir::Up,
        Dir::Up => Dir::Right,
    })
}

/// A move: quarter turns clockwise about `from`, then `from` onto `to`
#[derive(Clone, Copy)]
struct Shift {
    from: Pt,
    to: Pt,
    k: u8,
}

impl Shift {
    fn pt(self, p: Pt) -> Pt {
        let (mut x, mut y) = (p.x - self.from.x, p.y - self.from.y);
        for _ in 0..self.k {
            (x, y) = (-y, x);
        }
        Pt::new(self.to.x + x, self.to.y + y)
    }

    /// A drawn box turned and moved; a text keeps its size and turns about its centre
    fn rect(self, item: &Item) -> Rect {
        if item.kind.is_text() {
            let c = self.pt(item.rect.center());
            let (hw, hh) = (item.rect.width() / 2, item.rect.height() / 2);
            Rect::of(Pt::new(c.x - hw, c.y - hh), Pt::new(c.x + hw, c.y + hh))
        } else {
            Rect::of(self.pt(item.rect.min), self.pt(item.rect.max))
        }
    }
}

/// How far from the partner's pin or label a moved pin may stand, in grid steps
const RING: i64 = 8;

/// Most moves that fit whose wire is routed before the group is given up
const ROUTES_MAX: usize = 24;

/// Moves that fit tried after the first that routes, for a cheaper wire
const RIVALS: usize = 8;

/// A place to try for the moved pin
struct Try {
    /// Grid steps from the contact, the moved distance: nearest first
    key: (i64, i64),
    pin: PinRef,
    shift: Shift,
}

/// The group, as it would stand after a move
struct Moved {
    rects: Vec<(Rect, ItemKind, Option<usize>)>,
}

/// Where the group could move so that a short wire joins its pin on `tie` to the partner: positions around each
/// pin and label of the partner, in each quarter turn, nearest first. Of the first that keep their margins and route
/// under the cost limit, the cheapest wire
fn movement(
    run: &Run,
    members: &[usize],
    tie: usize,
    partners: &[usize],
    want: Want,
) -> Option<Move> {
    let sheet = run.sheet;
    let scene = sheet.scene;
    let g = scene.geometry;
    let symbols: Vec<usize> = members.iter().map(|i| sheet.parts[*i].symbol).collect();
    let carried: Vec<usize> = members
        .iter()
        .flat_map(|i| sheet.parts[*i].pins.iter().map(|(t, _)| *t))
        .filter(|t| *t != tie && powered(scene, *t))
        .collect();
    let away = Away {
        ties: &carried,
        symbols: &symbols,
    };
    let group: Vec<&Item> = scene.items.iter().filter(|i| away.has(i)).collect();
    let span = Rect::around(group.iter().flat_map(|i| [i.rect.min, i.rect.max]))?;
    let mine: Vec<PinRef> = scene.ties[tie]
        .pins
        .iter()
        .filter(|p| symbols.contains(&p.symbol))
        .copied()
        .collect();
    let mut contacts: Vec<Pt> = Vec::new();
    for t in partners {
        let on = &scene.ties[*t];
        contacts.extend(
            on.pins
                .iter()
                .filter(|p| !g.symbols[p.symbol].power)
                .map(|p| g.symbols[p.symbol].pins[p.pin].at),
        );
        contacts.extend(on.labels.iter().map(|l| g.labels[*l].at));
    }
    let mut tries: Vec<Try> = Vec::new();
    for c in &contacts {
        for p in &mine {
            let from = g.symbols[p.symbol].pins[p.pin].at;
            for k in 0..4u8 {
                for dx in -RING..=RING {
                    for dy in -RING..=RING {
                        let to = Pt::new(c.x + dx * GRID, c.y + dy * GRID);
                        let moved = (to.x - from.x).abs() + (to.y - from.y).abs();
                        tries.push(Try {
                            key: (dx.abs() + dy.abs(), moved),
                            pin: *p,
                            shift: Shift { from, to, k },
                        });
                    }
                }
            }
        }
    }
    tries.sort_by_key(|t| (t.key, t.pin, t.shift.k, t.shift.to.x, t.shift.to.y));
    let reach = span.width().max(span.height()) + RING * GRID + run.wiring.margin(ItemKind::Body);
    let near = Rect::around(contacts.iter().copied())?.grown(reach * 2);
    let fixed: Vec<&Item> = scene
        .items
        .iter()
        .filter(|i| !away.has(i) && i.tie != Some(tie) && i.rect.overlaps(near))
        .collect();
    let mut fitted = 0;
    let mut best: Option<(usize, Move)> = None;
    for t in tries {
        let moved = Moved {
            rects: group
                .iter()
                .map(|i| (t.shift.rect(i), i.kind, i.tie))
                .collect(),
        };
        if !fits(run, &moved, &fixed, (tie, partners), t.pin, &t.shift) {
            continue;
        }
        fitted += 1;
        let done = best.as_ref().is_some_and(|(at, _)| fitted > at + RIVALS);
        if fitted > ROUTES_MAX || done {
            break;
        }
        let Some(m) = wire_moved(run, &away, &moved, tie, partners, want, &t) else {
            continue;
        };
        let cost = m.route.score.cost;
        if best.as_ref().is_none_or(|(_, b)| cost < b.route.score.cost) {
            best = Some((fitted, m));
        }
        if cost == 0.0 {
            break;
        }
    }
    best.map(|(_, m)| m)
}

/// Whether the moved group keeps its margins to everything that stays; the partner's local labels give way to it,
/// and its wires may meet the moved pin
fn fits(
    run: &Run,
    moved: &Moved,
    fixed: &[&Item],
    (tie, partners): (usize, &[usize]),
    pin: PinRef,
    shift: &Shift,
) -> bool {
    let g = run.sheet.scene.geometry;
    let end = shift.to;
    let (dx, dy) = turned(g.symbols[pin.symbol].pins[pin.pin].outward, shift.k).step();
    let lead = Rect::of(end, Pt::new(end.x + dx * GRID, end.y + dy * GRID));
    !fixed.iter().any(|f| {
        let partner = f.tie.is_some_and(|t| partners.contains(&t));
        if partner && f.kind == ItemKind::Label && !stays(run.sheet.scene, f) {
            return false;
        }
        if !partner && !f.kind.is_text() && lead.overlaps(f.rect) {
            return true;
        }
        moved.rects.iter().any(|(r, kind, own)| {
            if partner && f.kind.is_wire() && *own == Some(tie) {
                return false;
            }
            let m = run.wiring.margin(*kind).max(run.wiring.margin(f.kind));
            r.grown(m).overlaps(f.rect)
        })
    })
}

/// The wire from the moved pin to the partner, on the sheet with the group at its new place
fn wire_moved(
    run: &Run,
    away: &Away,
    moved: &Moved,
    tie: usize,
    partners: &[usize],
    want: Want,
    t: &Try,
) -> Option<Move> {
    let scene = run.sheet.scene;
    let g = scene.geometry;
    let s = &g.symbols[t.pin.symbol];
    let pin = &s.pins[t.pin.pin];
    let from = [End::Point(t.shift.to, Some(turned(pin.outward, t.shift.k)))];
    let to: Vec<End> = partners
        .iter()
        .flat_map(|p| goals(scene, *p, want != Want::Piece))
        .collect();
    let points = to.iter().flat_map(|e| match e {
        End::Point(p, _) => vec![*p],
        End::On(s) => vec![s.a, s.b],
    });
    let at = t.shift.to;
    let out = turned(pin.outward, t.shift.k);
    let (dx, dy) = out.step();
    let ahead = |q: Pt| (q.x - at.x) * dx + (q.y - at.y) * dy > 0;
    let meets = to.iter().any(|e| match e {
        End::On(s) => (s.a == at && ahead(s.b)) || (s.b == at && ahead(s.a)),
        End::Point(..) => false,
    });
    let place = |route: Route| Move {
        symbol: t.pin.symbol,
        pin: pin.number.clone(),
        at: t.shift.pt(s.at),
        rotation: (s.rotation - 90 * t.shift.k as i32).rem_euclid(360),
        to: landing(
            scene,
            partners,
            *route.points.last().unwrap_or(&at),
            run.units,
        ),
        route,
    };
    if meets {
        let route = Route {
            points: vec![at],
            score: Score::default(),
        };
        return Some(place(route));
    }
    let w = window(scene, points.chain([at]))?;
    let mut ties = vec![tie];
    ties.extend(partners);
    let mut map = run.wiring.map(scene, &ties, away, w, t.shift.to)?;
    for (r, kind, _) in &moved.rects {
        if !kind.is_text() {
            map.block(*r);
        }
    }
    let route = map.route(&run.wiring.weights, &from, &to, run.limits.cost_max)?;
    Some(place(route))
}

/// How the group's tie `tie` is best joined to `partners`, with the partner it reaches, or `None` when it must have
/// a route and has none
fn join(
    run: &Run,
    members: &[usize],
    tie: usize,
    partners: &[usize],
    want: Want,
) -> Option<(How, String)> {
    let scene = run.sheet.scene;
    let from = starts(scene, tie);
    let supply_only = want != Want::Piece;
    let to: Vec<End> = partners
        .iter()
        .flat_map(|p| goals(scene, *p, supply_only))
        .collect();
    let point = |e: &End| match e {
        End::Point(p, _) => vec![*p],
        End::On(s) => vec![s.a, s.b],
    };
    let anchor = from.iter().flat_map(point).next()?;
    let routed = window(scene, from.iter().chain(&to).flat_map(point)).and_then(|w| {
        let mut ties = vec![tie];
        ties.extend(partners);
        let map = run.wiring.map(scene, &ties, &Away::default(), w, anchor)?;
        map.route(&run.wiring.weights, &from, &to, run.limits.cost_max)
    });
    if let Some(route) = routed {
        let end = *route.points.last()?;
        let to = landing(scene, partners, end, run.units);
        return Some((How::Wire { route, to }, whom(scene, partners, end)));
    }
    if want == (Want::Supply { routed: true }) {
        return None;
    }
    if let Some(m) = movement(run, members, tie, partners, want) {
        let end = *m.route.points.last()?;
        return Some((How::Move(m), whom(scene, partners, end)));
    }
    let pins = partner_pins(scene, partners, want != Want::Piece);
    let partner = piece_name(scene, partners[0]);
    let to = if pins.is_empty() {
        partner.clone()
    } else {
        pins.join(", ")
    };
    Some((How::Room { to }, partner))
}

/// The board's net of a tie, through a part's pin on it
fn tie_net(cx: &Ctx, sheet: &Sheet, tie: usize) -> Option<NetId> {
    let b = cx.board();
    let g = sheet.scene.geometry;
    sheet.scene.ties[tie].pins.iter().find_map(|p| {
        let part = sheet.parts.iter().find(|q| q.symbol == p.symbol)?.part;
        let number = &g.symbols[p.symbol].pins[p.pin].number;
        let pins = b.part(part).pins.iter().map(|q| b.pin(*q));
        pins.filter(|q| &q.number == number).find_map(|q| q.net)
    })
}

/// What a route ends on, named for a person: the part whose pin it is, else the piece whose wire or label it is
fn whom(scene: &Scene, partners: &[usize], end: Pt) -> String {
    let g = scene.geometry;
    let pins = partners.iter().flat_map(|t| &scene.ties[*t].pins);
    if let Some(p) = pins
        .filter(|p| !g.symbols[p.symbol].power)
        .find(|p| g.symbols[p.symbol].pins[p.pin].at == end)
    {
        return g.symbols[p.symbol].reference.clone();
    }
    let on = |t: &usize| {
        let tie = &scene.ties[*t];
        tie.wires
            .iter()
            .any(|w| g.wires[*w].segment().contains(end))
            || tie.labels.iter().any(|l| g.labels[*l].at == end)
    };
    let t = partners.iter().copied().find(on).unwrap_or(partners[0]);
    piece_name(scene, t)
}

/// The partners' pins a wire would end on, as `U1.4`: the supply pins alone for a supply
fn partner_pins(scene: &Scene, partners: &[usize], supply_only: bool) -> Vec<String> {
    let g = scene.geometry;
    let mut pins: Vec<String> = partners
        .iter()
        .flat_map(|t| &scene.ties[*t].pins)
        .filter(|p| !g.symbols[p.symbol].power)
        .filter(|p| !supply_only || g.symbols[p.symbol].pins[p.pin].etype == EcadPinType::PowerIn)
        .map(|p| {
            format!(
                "{}.{}",
                g.symbols[p.symbol].reference, g.symbols[p.symbol].pins[p.pin].number
            )
        })
        .collect();
    pins.sort_by(|a, b| erc_model::natural_cmp(a, b));
    pins.dedup();
    pins
}

/// Whether a tie has a supply pin of a part
fn supplied(scene: &Scene, tie: usize) -> bool {
    let g = scene.geometry;
    scene.ties[tie].pins.iter().any(|p| {
        let s = &g.symbols[p.symbol];
        !s.power && s.pins[p.pin].etype == EcadPinType::PowerIn
    })
}

/// Whether a group is small: few parts, each with few pins, none a connector or a test point
fn small(sheet: &Sheet, members: &[usize], limits: &Limits) -> bool {
    let parts: BTreeSet<PartId> = members.iter().map(|i| sheet.parts[*i].part).collect();
    parts.len() <= limits.parts_max
        && members.iter().all(|i| {
            let p = &sheet.parts[*i];
            p.pins.len() <= limits.pins_max && !p.expected
        })
}

/// A lone capacitor from a rail to ground: its rail tie and the rail's name
fn rail_cap(cx: &Ctx, sheet: &Sheet, members: &[usize]) -> Option<(usize, String)> {
    let [only] = members else { return None };
    let p = &sheet.parts[*only];
    if !cx.classes().get(p.part).is_capacitor() || p.pins.len() != 2 {
        return None;
    }
    let scene = sheet.scene;
    let g = scene.geometry;
    let power_of = |t: usize| {
        let on = scene.ties[t].pins.iter().map(|r| &g.symbols[r.symbol]);
        on.filter(|s| s.power).map(|s| s.value.clone()).next()
    };
    let (a, b) = (p.pins[0].0, p.pins[1].0);
    let (na, nb) = (power_of(a)?, power_of(b)?);
    match (role(&na), role(&nb)) {
        (NameRole::Ground(_), r) if !matches!(r, NameRole::Ground(_)) => Some((b, nb)),
        (r, NameRole::Ground(_)) if !matches!(r, NameRole::Ground(_)) => Some((a, na)),
        _ => None,
    }
}

/// The ties of a group joined by a label to other pieces of their net on the sheet, few enough places for wires
fn label_joins(
    sheet: &Sheet,
    members: &[usize],
    limits: &Limits,
) -> Vec<(usize, String, Vec<usize>)> {
    let scene = sheet.scene;
    let ties: BTreeSet<usize> = members
        .iter()
        .flat_map(|i| sheet.parts[*i].pins.iter().map(|(t, _)| *t))
        .collect();
    let mut out = Vec::new();
    for tie in ties {
        if powered(scene, tie) {
            continue;
        }
        let signal: Vec<String> = names(scene, tie)
            .into_iter()
            .filter(|n| !matches!(role(n), NameRole::Rail(_) | NameRole::Ground(_)))
            .collect();
        let Some(name) = signal.first() else { continue };
        let partners: Vec<usize> = sheet
            .pieces(tie)
            .into_iter()
            .filter(|t| !powered(scene, *t))
            .collect();
        if partners.is_empty() {
            continue;
        }
        let places: BTreeSet<usize> = partners
            .iter()
            .chain([&tie])
            .map(|t| sheet.place(*t))
            .collect();
        if places.len() <= limits.places_max {
            out.push((tie, name.clone(), partners));
        }
    }
    out
}

/// A wire to draw, corner by corner
fn along(units: Units, name: &str, to: &str, route: &Route) -> String {
    let corners: Vec<String> = route.points.iter().map(|p| units.xy(p.x, p.y)).collect();
    let bends = route.score.bends;
    format!(
        "wire {name} to {to} along {} ({}, {bends} bend{})",
        corners.join(", "),
        units.len(route.score.length),
        if bends == 1 { "" } else { "s" }
    )
}

/// How a join reads in the fix
fn advice(cx: &Ctx, scene: &Scene, j: &Join) -> String {
    let units = cx.units();
    let g = scene.geometry;
    match &j.how {
        How::Wire { route, to } => along(units, &j.name, to, route),
        How::Move(m) => {
            let s = &g.symbols[m.symbol];
            let then = if m.route.points.len() < 2 {
                format!("pin {} on the end of {}", m.pin, m.to)
            } else {
                format!("then {}", along(units, &j.name, &m.to, &m.route))
            };
            format!(
                "move {} to {} at {}°, {then}",
                s.reference,
                units.xy(m.at.x, m.at.y),
                m.rotation,
            )
        }
        How::Room { to } => format!(
            "no place beside {to} keeps its margins as drawn: make room there and wire {}",
            j.name
        ),
    }
}

fn finding(cx: &Ctx, sheet: &Sheet, members: &[usize], joins: &[Join]) -> Option<Finding> {
    let scene = sheet.scene;
    let subject = sheet_subject(cx, scene);
    let items: Vec<&Item> = members
        .iter()
        .filter_map(|i| symbol_item(scene, sheet.parts[*i].symbol))
        .collect();
    let first = items.first()?;
    let ids: BTreeSet<PartId> = members.iter().map(|i| sheet.parts[*i].part).collect();
    let who = crate::text::designators(cx, ids.iter().copied());
    let nets: Vec<String> = joins
        .iter()
        .map(|j| format!("{} to {}", j.name, j.partner))
        .collect();
    let joined = if ids.len() == 1 { "joins" } else { "join" };
    let message = format!(
        "{who} {joined} other parts of {} {} on this sheet by name, where a wire would do: {}",
        if ids.len() == 1 { "its" } else { "their" },
        if joins.len() == 1 { "net" } else { "nets" },
        nets.join("; ")
    );
    let fixes: Vec<String> = joins.iter().map(|j| advice(cx, scene, j)).collect();
    let g = scene.geometry;
    let named: BTreeSet<&str> = joins.iter().map(|j| j.partner.as_str()).collect();
    let related = sheet
        .parts
        .iter()
        .filter(|p| named.contains(g.symbols[p.symbol].reference.as_str()))
        .map(|p| p.part)
        .filter(|p| !ids.contains(p));
    let nets = joins.iter().filter_map(|j| tie_net(cx, sheet, j.tie));
    let mut f = cx
        .finding(&META)
        .subject(subject)
        .parts(ids.iter().copied())
        .related_parts(related)
        .related_nets(nets)
        .location(location(scene, first, first.rect.center()));
    for i in &items {
        f = f.scene_item(subject, i);
    }
    Some(
        f.message(message)
            .fix(format!(
                "{}; then drop the labels the wires replace",
                fixes.join("; ")
            ))
            .build(),
    )
}

impl Check for Draw56 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, each group of small parts (`DRAW-52`'s groups and limits) whose tie reaches another piece of its
    /// net on the sheet by a label, the net joining no more than `places_max` places: a route from the part's pin to
    /// the other piece under `cost_max`, else a place beside it where the part fits. A lone capacitor from a rail to
    /// ground is joined to the rail's supply pin the same way, always when the rail has at most `caps_max` of them
    /// on the sheet, else only where a route is free as drawn.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limits = Limits {
            parts_max: draw_52::parts_max(cx),
            pins_max: draw_52::pins_max(cx),
            places_max: cx.param(&META, PLACES_MAX.name) as usize,
            caps_max: cx.param(&META, CAPS_MAX.name) as usize,
            cost_max: cx.param(&META, COST_MAX.name),
        };
        let wiring = Wiring::of(cx, &META);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = Sheet::of(cx, scene);
            let run = Run {
                sheet: &sheet,
                wiring: &wiring,
                limits: &limits,
                units: cx.units(),
            };
            let caps: Vec<Option<(usize, String)>> = sheet
                .groups
                .iter()
                .map(|m| rail_cap(cx, &sheet, m))
                .collect();
            let mut per_rail: BTreeMap<&str, usize> = BTreeMap::new();
            for (_, rail) in caps.iter().flatten() {
                *per_rail.entry(rail.as_str()).or_default() += 1;
            }
            for (k, members) in sheet.groups.iter().enumerate() {
                if !small(&sheet, members, &limits) {
                    continue;
                }
                let mut joins = Vec::new();
                for (tie, name, partners) in label_joins(&sheet, members, &limits) {
                    let how = join(&run, members, tie, &partners, Want::Piece);
                    joins.extend(how.map(|(how, partner)| Join {
                        tie,
                        name,
                        partner,
                        how,
                    }));
                }
                if let Some((tie, rail)) = &caps[k] {
                    let pieces = sheet.pieces(*tie).into_iter();
                    let partners: Vec<usize> = pieces.filter(|t| supplied(scene, *t)).collect();
                    let routed =
                        per_rail.get(rail.as_str()).copied().unwrap_or(0) > limits.caps_max;
                    if !partners.is_empty() {
                        let how = join(&run, members, *tie, &partners, Want::Supply { routed });
                        joins.extend(how.map(|(how, partner)| Join {
                            tie: *tie,
                            name: rail.clone(),
                            partner,
                            how,
                        }));
                    }
                }
                joins.sort_by_key(|j| j.tie);
                if !joins.is_empty() {
                    out.extend(finding(cx, &sheet, members, &joins));
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw56));

#[cfg(test)]
mod tests {
    use super::{Shift, turned};
    use crate::testing::{fingerprints, fingerprints_with, report_with};
    use erc_model::Pt;
    use erc_model::geometry::Dir;

    #[test]
    fn wired_moved_and_supplied() {
        assert_eq!(
            fingerprints(&super::Draw56, "draw-56_wire_would_do"),
            [
                "DRAW-56:item C1 body|part C1|sheet /",
                "DRAW-56:item R1 body|part R1|sheet /",
                "DRAW-56:item R2 body|part R2|sheet /",
            ]
        );
    }

    #[test]
    fn fixes_say_how() {
        let opts = crate::RunOptions::default();
        let report = report_with(&super::Draw56, "draw-56_wire_would_do", &opts);
        let fix = |part: &str| {
            let f = report.findings.iter().find(|f| f.message.starts_with(part));
            f.and_then(|f| f.fix.clone()).unwrap_or_default()
        };
        assert!(
            fix("R1 ").starts_with("wire SIG_A to the wire of U1"),
            "{}",
            fix("R1 ")
        );
        assert!(fix("R2 ").starts_with("move R2 to "), "{}", fix("R2 "));
        assert!(fix("C1 ").starts_with("wire +3V3 to"), "{}", fix("C1 "));
    }

    #[test]
    fn more_places_keep_their_labels() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-56.places_max", 4.0).unwrap();
        let found = fingerprints_with(&super::Draw56, "draw-56_wire_would_do", &opts);
        assert!(found.iter().any(|f| f.contains("part R3|")), "{found:?}");
    }

    #[test]
    fn quarter_turns_are_clockwise() {
        assert_eq!(turned(Dir::Right, 1), Dir::Down);
        assert_eq!(turned(Dir::Up, 3), Dir::Left);
        assert_eq!(turned(Dir::Left, 4), Dir::Left);
        let s = Shift {
            from: Pt::new(0, 0),
            to: Pt::new(10, 10),
            k: 1,
        };
        assert_eq!(s.pt(Pt::new(2, 0)), Pt::new(10, 12));
    }
}
