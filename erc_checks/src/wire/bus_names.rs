//! The buses drawn on a sheet and the names on them. A name comes from the board's label, as the file writes it: the
//! drawn label has lost the markup (`~{OE}`) that a bus member is matched with.

use erc_model::bus::Bus;
use erc_model::geometry::{Segment, SheetGeometry};
use erc_model::{Board, LabelId, LabelKind, Pt, SheetId};
use std::collections::{BTreeSet, HashMap};

/// A label or a sheet pin that names a net or a bus
pub(super) struct NetName {
    pub label: LabelId,
    pub text: String,
    pub at: Pt,
    /// The text names a bus (`D[0..7]`), not one net
    pub is_bus: bool,
}

/// A label or a sheet pin that names the bus it sits on
pub(super) struct BusName {
    pub label: LabelId,
    pub text: String,
    pub kind: LabelKind,
    pub bus: Bus,
}

impl BusName {
    /// A sheet pin or a hierarchical label: the bus goes on in another sheet
    pub fn is_port(&self) -> bool {
        matches!(self.kind, LabelKind::SheetPin | LabelKind::Hierarchical)
    }
}

/// The buses of one sheet. A bus is known by the index of its first segment in the geometry.
pub(super) struct Buses {
    segments: Vec<Segment>,
    /// The bus of each segment
    of: Vec<usize>,
    /// The names on each bus, by the bus
    names: Vec<Vec<BusName>>,
    /// The full member names of each bus, over all its names
    members: Vec<BTreeSet<String>>,
}

impl Buses {
    /// The buses with a name, in file order
    pub fn named(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.names.len()).filter(|b| !self.names[*b].is_empty())
    }

    /// The bus that runs through a point
    pub fn at(&self, p: Pt) -> Option<usize> {
        let i = self.segments.iter().position(|s| s.contains(p))?;
        Some(self.of[i])
    }

    pub fn names(&self, bus: usize) -> &[BusName] {
        &self.names[bus]
    }

    /// The names of its members (`D3`, `USB.DP`), empty for a bus without a name
    pub fn members(&self, bus: usize) -> &BTreeSet<String> {
        &self.members[bus]
    }
}

/// A net name with KiCad's escaped `/` written as it reads
pub(super) fn plain(name: &str) -> String {
    name.replace("{slash}", "/")
}

/// The buses of a sheet with their names, and every name its labels and sheet pins give
pub(super) fn buses(b: &Board, g: &SheetGeometry, sheet: SheetId) -> (Buses, Vec<NetName>) {
    let aliases: HashMap<String, Vec<String>> = g.bus_aliases.iter().cloned().collect();
    let segments: Vec<Segment> = g.buses.iter().map(|w| w.segment()).collect();
    let mut names = Vec::new();
    let mut on_bus = Vec::new();
    for (i, l) in b.labels.iter().enumerate() {
        let Some(at) = l.at else { continue };
        if l.sheet != sheet || l.kind == LabelKind::Directive || l.kind.is_power() {
            continue;
        }
        let label = LabelId::from_index(i);
        let text = plain(&l.text);
        let bus = Bus::parse(&text).map(|bus| bus.with_aliases(&aliases));
        names.push(NetName {
            label,
            text: text.clone(),
            at,
            is_bus: bus.is_some(),
        });
        if let Some(bus) = bus {
            let name = BusName {
                label,
                text,
                kind: l.kind,
                bus,
            };
            on_bus.push((at, name));
        }
    }
    let joints: BTreeSet<Pt> = g
        .junctions
        .iter()
        .copied()
        .chain(names.iter().map(|n| n.at))
        .collect();
    let of = joined(&segments, &joints);
    let mut out = Buses {
        names: segments.iter().map(|_| Vec::new()).collect(),
        members: vec![BTreeSet::new(); segments.len()],
        segments,
        of,
    };
    for (at, name) in on_bus {
        if let Some(bus) = out.at(at) {
            let members = name.bus.member_names();
            out.members[bus].extend(members.iter().map(|m| plain(m)));
            out.names[bus].push(name);
        }
    }
    (out, names)
}

/// The first segment of the bus each segment is part of: two segments join where their ends meet, and at a junction
/// or a label on both. A crossing, or an end on the middle of another segment, joins nothing by itself.
fn joined(segments: &[Segment], joints: &BTreeSet<Pt>) -> Vec<usize> {
    let mut of: Vec<usize> = (0..segments.len()).collect();
    let meet = |a: Segment, b: Segment| {
        [a.a, a.b].iter().any(|p| *p == b.a || *p == b.b)
            || joints.iter().any(|p| a.contains(*p) && b.contains(*p))
    };
    for i in 0..segments.len() {
        for j in 0..i {
            if of[i] != of[j] && meet(segments[i], segments[j]) {
                let (keep, drop) = (of[i].min(of[j]), of[i].max(of[j]));
                of.iter_mut()
                    .filter(|o| **o == drop)
                    .for_each(|o| *o = keep);
            }
        }
    }
    of
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crossing_joins_only_at_a_junction() {
        let seg = |a: (i64, i64), b: (i64, i64)| Segment::new(Pt::new(a.0, a.1), Pt::new(b.0, b.1));
        let cross = [
            seg((0, 5), (10, 5)),
            seg((5, 0), (5, 10)),
            seg((5, 10), (9, 10)),
        ];
        assert_eq!(joined(&cross, &BTreeSet::new()), [0, 1, 1]);
        assert_eq!(joined(&cross, &BTreeSet::from([Pt::new(5, 5)])), [0, 0, 0]);
    }
}
