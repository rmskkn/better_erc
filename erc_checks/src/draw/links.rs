//! How each part on a sheet is joined to the rest: by wire to another part, by a label, by a power symbol. Read by
//! the label checks (`DRAW-52`, `DRAW-53`, `DRAW-54`).

use crate::Ctx;
use erc_analysis::scene::{Item, ItemKind, PinRef, Scene};
use erc_model::PartId;
use erc_model::design::LabelKind;
use erc_model::geometry::DrawnSymbol;
use std::collections::BTreeMap;

/// How one pin of a part is joined on its sheet
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Link {
    /// By wire (or pin on pin) to a pin of another part
    Wired,
    /// To a local or global label, and to no other part's pin
    Labelled,
    /// To a hierarchical label only: the sheet's interface to its parent
    Interface,
    /// To a power or ground symbol only
    Power,
    /// To nothing, or to the part's own pins only
    Open,
}

/// A part's symbol on a sheet, with how each of its pins is joined
pub(super) struct Placed {
    /// Index of the symbol in the scene's geometry
    pub symbol: usize,
    pub part: PartId,
    /// A connector or a test point: labels are what such a part is for
    pub expected: bool,
    /// Each live pin: its tie and how it is joined
    pub pins: Vec<(usize, Link)>,
}

/// Whether a label is a signal name, as opposed to a directive flag
fn signal_label(kind: LabelKind) -> bool {
    matches!(
        kind,
        LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical
    )
}

/// How the pin on tie `tie` of symbol `own` is joined
fn link(scene: &Scene, tie: usize, own: &DrawnSymbol) -> Link {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let symbol = |r: &PinRef| &g.symbols[r.symbol];
    let other_part = t
        .pins
        .iter()
        .any(|r| !symbol(r).power && symbol(r).reference != own.reference);
    if other_part {
        return Link::Wired;
    }
    let kinds = t.labels.iter().map(|l| g.labels[*l].kind);
    let signal: Vec<LabelKind> = kinds.filter(|k| signal_label(*k)).collect();
    if signal.iter().any(|k| *k != LabelKind::Hierarchical) {
        Link::Labelled
    } else if !signal.is_empty() {
        Link::Interface
    } else if t.pins.iter().any(|r| symbol(r).power) {
        Link::Power
    } else {
        Link::Open
    }
}

/// The parts drawn on a sheet, power symbols and symbols the board does not know left out
pub(super) fn placed(cx: &Ctx, scene: &Scene) -> Vec<Placed> {
    let b = cx.board();
    let classes = cx.classes();
    let g = scene.geometry;
    let tie_of: BTreeMap<PinRef, usize> = scene
        .ties
        .iter()
        .enumerate()
        .flat_map(|(t, tie)| tie.pins.iter().map(move |r| (*r, t)))
        .collect();
    let mut out: Vec<Placed> = Vec::new();
    for (i, s) in g.symbols.iter().enumerate() {
        if s.power {
            continue;
        }
        let Some(part) = b.part_by_designator(&s.reference) else {
            continue;
        };
        let class = classes.get(part);
        let pins = s
            .pins
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.hidden)
            .filter_map(|(pin, _)| {
                let tie = *tie_of.get(&PinRef { symbol: i, pin })?;
                Some((tie, link(scene, tie, s)))
            })
            .collect();
        out.push(Placed {
            symbol: i,
            part,
            expected: class.is_connector() || class == erc_model::class::PartClass::TestPoint,
            pins,
        });
    }
    out
}

/// The body of a symbol, or the first item of it
pub(super) fn symbol_item<'s>(scene: &'s Scene, symbol: usize) -> Option<&'s Item> {
    let own = || scene.items.iter().filter(move |i| i.owner == Some(symbol));
    own()
        .find(|i| i.kind == ItemKind::Body)
        .or_else(|| own().find(|i| !i.kind.is_wire()))
}

/// The names of the local and global labels on a tie, sorted; a hierarchical label is the sheet's port, not a link
/// inside the sheet
pub(super) fn label_names(scene: &Scene, tie: usize) -> Vec<String> {
    let g = scene.geometry;
    let mut names: Vec<String> = scene.ties[tie]
        .labels
        .iter()
        .map(|l| &g.labels[*l])
        .filter(|l| matches!(l.kind, LabelKind::Local | LabelKind::Global))
        .map(|l| l.text.text.clone())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Union-find over the placed symbols of a sheet
struct Groups(Vec<usize>);

impl Groups {
    fn root(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// The symbols wired to each other, and the units of one part, as groups of indices into `parts`
pub(super) fn groups(parts: &[Placed]) -> Vec<Vec<usize>> {
    let mut g = Groups((0..parts.len()).collect());
    let mut on_tie: BTreeMap<usize, usize> = BTreeMap::new();
    let mut of_part: BTreeMap<PartId, usize> = BTreeMap::new();
    for (i, p) in parts.iter().enumerate() {
        if let Some(j) = of_part.insert(p.part, i) {
            g.join(i, j);
        }
        for (tie, _) in &p.pins {
            if let Some(j) = on_tie.insert(*tie, i) {
                g.join(i, j);
            }
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..parts.len() {
        out.entry(g.root(i)).or_default().push(i);
    }
    out.into_values().collect()
}
