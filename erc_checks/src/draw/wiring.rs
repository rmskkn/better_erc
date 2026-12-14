//! What a new wire on a sheet must keep clear of, as a [`Map`] for `draw_check`'s router, and the weights it is
//! scored by: read by the checks that propose a wire (`DRAW-56`) or compare a drawn one with the best (`DRAW-40`)

use super::{
    CLEARANCE_PART, CLEARANCE_POWER, CLEARANCE_TEXT, STEP, W_BEND, W_CROSS, W_CROSS_NEAR, W_LEN, nm,
};
use crate::Ctx;
use crate::meta::CheckMeta;
use draw_check::{Map, Weights};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::Pt;
use erc_model::design::LabelKind;
use erc_model::geometry::{Dir, Rect};
use std::collections::{BTreeMap, BTreeSet};

/// The grid a wire is routed on: KiCad's default of 50 mil
pub(super) const GRID: i64 = 1_270_000;

/// How far past its ends a wire may stray to find its way: the window a route is searched in
pub(super) const REACH: i64 = 25_400_000;

/// The router's weights and the margins it keeps, read once per run
pub(super) struct Wiring {
    pub weights: Weights,
    part: i64,
    power: i64,
    text: i64,
}

impl Wiring {
    /// The settings as `meta` reads them: it lists the shared `drawing.route` and `drawing.clearance` settings
    pub fn of(cx: &Ctx, meta: &CheckMeta) -> Wiring {
        Wiring {
            weights: Weights {
                len: cx.param(meta, W_LEN.name),
                bend: cx.param(meta, W_BEND.name),
                cross: cx.param(meta, W_CROSS.name),
                cross_near: cx.param(meta, W_CROSS_NEAR.name),
                step: nm(cx, meta, &STEP),
            },
            part: nm(cx, meta, &CLEARANCE_PART),
            power: nm(cx, meta, &CLEARANCE_POWER),
            text: nm(cx, meta, &CLEARANCE_TEXT),
        }
    }

    /// The clearance margin `DRAW-34` gives an item's kind
    pub fn margin(&self, kind: ItemKind) -> i64 {
        match kind {
            ItemKind::Body | ItemKind::Pin | ItemKind::Sheet => self.part,
            ItemKind::Power => self.power,
            ItemKind::Wire | ItemKind::Bus => 0,
            _ => self.text,
        }
    }

    /// The map for a wire that joins `ties`, over `window` on the grid through `anchor`. What is on those ties is the
    /// wire's own and left out, but for a port, which blocks with no margin. A body keeps one grid step of wire
    /// (`drawing.route.step`) from it, or its margin where that is wider. A symbol with a pin on them blocks with
    /// that cut to the nearest such pin's tip, so the wire may reach it, its other pins with their margin, and its
    /// texts with none. What `away` names is not drawn at all. Everything else blocks with its margin; other nets' wires
    /// are crossed at a cost; their pins, labels and wire ends are never touched. `None` when the window is too
    /// large to search.
    pub fn map(
        &self,
        scene: &Scene,
        ties: &[usize],
        away: &Away,
        window: Rect,
        anchor: Pt,
    ) -> Option<Map> {
        let g = scene.geometry;
        let mut map = Map::new(GRID, anchor, window).ok()?;
        // A symbol with a pin on them keeps its body's margin as far as the pin's tip stays clear of it
        let body = self.part.max(self.weights.step);
        let mut own: BTreeMap<usize, i64> = BTreeMap::new();
        for p in ties.iter().flat_map(|t| &scene.ties[*t].pins) {
            let pin = &g.symbols[p.symbol].pins[p.pin];
            let m = own.entry(p.symbol).or_insert(body);
            *m = (*m).min(tip(scene, p.symbol, pin.at, pin.outward));
        }
        let mine = |t: Option<usize>| t.is_some_and(|t| ties.contains(&t));
        for item in &scene.items {
            if (mine(item.tie) && !stays(scene, item))
                || away.has(item)
                || item.kind.is_wire()
                || !item.rect.overlaps(window)
            {
                continue;
            }
            let owned = item
                .owner
                .and_then(|o| own.get(&o))
                .filter(|_| of_symbol(item.kind));
            let margin = match (owned, item.kind) {
                (Some(m), ItemKind::Body) => *m,
                (Some(_), ItemKind::Pin) => self.part,
                (Some(_), _) => 0,
                (None, ItemKind::Body) => body,
                (None, kind) => self.margin(kind),
            };
            map.block(item.rect.grown(margin));
        }
        let skip: BTreeSet<usize> = ties
            .iter()
            .chain(away.ties)
            .flat_map(|t| scene.ties[*t].wires.iter().copied())
            .collect();
        for (i, w) in g.wires.iter().enumerate() {
            if !skip.contains(&i) && !away.gone.contains(&w.uuid) {
                map.wire(w.segment());
            }
        }
        for b in &g.buses {
            map.wire(b.segment());
        }
        let step = self.weights.step;
        for (t, tie) in scene.ties.iter().enumerate() {
            if away.ties.contains(&t) {
                continue;
            }
            let other = !ties.contains(&t);
            for p in tie
                .pins
                .iter()
                .filter(|p| !away.symbols.contains(&p.symbol))
            {
                let at = g.symbols[p.symbol].pins[p.pin].at;
                map.mark(at, step);
                if other {
                    map.point(at);
                }
            }
            if other {
                for l in tie.labels.iter().map(|l| &g.labels[*l]) {
                    if !away.gone.contains(&l.uuid) {
                        map.point(l.at);
                    }
                }
            }
        }
        for j in &g.junctions {
            map.mark(*j, step);
        }
        let sheet_pins = g.sheets.iter().flat_map(|s| s.pins.iter().map(|p| &p.at));
        for p in g.no_connects.iter().chain(sheet_pins) {
            map.point(*p);
        }
        Some(map)
    }
}

/// Whether the item is a port that a new wire leaves in place: a hierarchical or global label. A local label is
/// what the wire replaces.
pub(super) fn stays(scene: &Scene, item: &Item) -> bool {
    item.kind == ItemKind::Label
        && scene.geometry.labels.iter().any(|l| {
            l.uuid == item.uuid && matches!(l.kind, LabelKind::Global | LabelKind::Hierarchical)
        })
}

/// Whether an item belongs to a symbol: its body, a pin with its texts, a field
pub(super) fn of_symbol(k: ItemKind) -> bool {
    matches!(
        k,
        ItemKind::Body | ItemKind::Pin | ItemKind::PinName | ItemKind::PinNumber | ItemKind::Field
    )
}

/// How far a pin's tip stands out of its symbol's body the way the pin points: its length where the body is not
/// drawn, nothing where the body reaches past it
fn tip(scene: &Scene, symbol: usize, at: Pt, out: Dir) -> i64 {
    let bodies = scene
        .items
        .iter()
        .filter(|i| i.owner == Some(symbol) && i.kind == ItemKind::Body);
    let Some(r) = Rect::around(bodies.flat_map(|i| [i.rect.min, i.rect.max])) else {
        return 0;
    };
    let d = match out {
        Dir::Right => at.x - r.max.x,
        Dir::Left => r.min.x - at.x,
        Dir::Down => at.y - r.max.y,
        Dir::Up => r.min.y - at.y,
    };
    d.max(0)
}

/// What a map leaves out as if it were not drawn: a part about to move, with the ties that move with it, and wires
/// and labels drawn again elsewhere, by UUID
#[derive(Default)]
pub(super) struct Away<'g> {
    pub ties: &'g [usize],
    pub symbols: &'g [usize],
    pub gone: &'g [String],
}

impl Away<'_> {
    /// Whether the item is left out
    pub fn has(&self, item: &Item) -> bool {
        item.tie.is_some_and(|t| self.ties.contains(&t))
            || self.gone.contains(&item.uuid)
            || (of_symbol(item.kind) && item.owner.is_some_and(|o| self.symbols.contains(&o)))
    }
}

/// The window a route between these points is searched in: their box and [`REACH`] around it, on the paper
pub(super) fn window(scene: &Scene, points: impl IntoIterator<Item = Pt>) -> Option<Rect> {
    let (w, h) = scene.geometry.paper_size;
    let paper = Rect::of(Pt::new(0, 0), Pt::new(w, h));
    let around = Rect::around(points)?.grown(REACH);
    around.intersection(paper)
}
