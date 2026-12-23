//! `LAY-18` No keepout under the antenna or around the crystal

use super::copper::{Pour, pad_outlines, pads, poured, pours, stack, tracks};
use super::{NM_PER_MM, prefix};
use crate::meta::*;
use crate::rf::rf_ports::is_antenna;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, FootprintId, Geom, Layout, Pt};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay18;

static META: CheckMeta = CheckMeta {
    id: "LAY-18",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::Layout],
    overlaps: &[],
    params: &[Param {
        name: "crystal_clearance",
        default: 0.25,
        unit: "mm",
        doc: "how close to a crystal, from the edge of its pads, another signal may run with no ground between them",
        choices: &[],
    }],
};

/// Closer than this counts as touching, nm
const TOUCHING_NM: f64 = 1.0;

/// How many items a message names before it counts the rest
const NAMED_MAX: usize = 6;

/// The convex outline around some points
fn hull(mut points: Vec<Pt>) -> Vec<Pt> {
    points.sort_unstable();
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turns_right = |a: Pt, b: Pt, c: Pt| {
        let (ab, ac) = ((b.x - a.x, b.y - a.y), (c.x - a.x, c.y - a.y));
        i128::from(ab.0) * i128::from(ac.1) <= i128::from(ab.1) * i128::from(ac.0)
    };
    let half = |points: &mut dyn Iterator<Item = Pt>| {
        let mut side: Vec<Pt> = Vec::new();
        for p in points {
            while let [.., a, b] = side.as_slice() {
                if !turns_right(*a, *b, p) {
                    break;
                }
                side.pop();
            }
            side.push(p);
        }
        side.pop();
        side
    };
    let mut out = half(&mut points.iter().copied());
    out.extend(half(&mut points.iter().rev().copied()));
    out
}

fn centre(outline: &[Pt]) -> Pt {
    let n = outline.len().max(1) as i64;
    Pt::new(
        outline.iter().map(|p| p.x).sum::<i64>() / n,
        outline.iter().map(|p| p.y).sum::<i64>() / n,
    )
}

/// The corners of the copper drawn in a footprint, besides its pads
fn drawn_copper(f: &Footprint) -> Vec<Pt> {
    f.graphics
        .iter()
        .filter(|s| s.layer.ends_with(".Cu"))
        .flat_map(|s| match &s.geom {
            Geom::Line(a, b) | Geom::Rect(a, b) => vec![*a, *b],
            Geom::Circle { center, .. } => vec![*center],
            Geom::Arc { start, mid, end } => vec![*start, *mid, *end],
            Geom::Poly(corners) => corners.clone(),
            Geom::Bezier(controls) => controls.to_vec(),
        })
        .collect()
}

/// A part on the board and the place its copper takes
struct Placed<'l> {
    id: FootprintId,
    footprint: &'l Footprint,
    outline: Vec<Pt>,
    /// The nets of its pads, by the board
    nets: BTreeSet<&'l str>,
}

impl<'l> Placed<'l> {
    fn of(layout: &'l Layout, part: PartId) -> Option<Placed<'l>> {
        let i = layout
            .footprints
            .iter()
            .position(|f| f.part == Some(part))?;
        let f = &layout.footprints[i];
        let own = || f.pads.iter().map(move |id| layout.pad(*id));
        let mut points: Vec<Pt> = own().flat_map(pad_outlines).flatten().collect();
        points.extend(drawn_copper(f));
        let outline = hull(points);
        (outline.len() > 2).then(|| Placed {
            id: FootprintId::from_index(i),
            footprint: f,
            outline,
            nets: own().filter_map(|p| p.net_name.as_deref()).collect(),
        })
    }

    /// Whether its copper spans a body: one plain pad is where a wire is soldered
    fn has_body(&self, layout: &Layout) -> bool {
        self.footprint.pads.len() > 1
            || !drawn_copper(self.footprint).is_empty()
            || self
                .footprint
                .pads
                .iter()
                .any(|id| layout.pad(*id).shape == "custom")
    }
}

/// `a on F.Cu and B.Cu`: what is there, by name, with its layers
type OnLayers = BTreeMap<String, Vec<String>>;

fn named(found: &OnLayers) -> String {
    let items: Vec<String> = found
        .iter()
        .map(|(what, layers)| format!("{what} on {}", and_list(layers)))
        .collect();
    first_of(&items, NAMED_MAX)
}

/// The signals that run under or beside a crystal, layer by layer from its own side down to the first ground pour
fn beside_crystal<'l>(
    cx: &Ctx,
    layout: &'l Layout,
    pours: &[Pour<'l>],
    crystal: &Placed,
    within: f64,
) -> (OnLayers, BTreeSet<&'l str>) {
    let b = cx.board();
    let ground = |net: Option<&str>| {
        net.and_then(|n| b.net_by_name(n))
            .is_some_and(|n| cx.power().is_ground(n))
    };
    let mut layers = stack(layout);
    if prefix(crystal.footprint.side) == "B" {
        layers.reverse();
    }
    let middle = [centre(&crystal.outline)];
    let mut found = OnLayers::new();
    let mut nets = BTreeSet::new();
    for layer in layers {
        let here: BTreeSet<&'l str> = tracks(layout, layer, &crystal.outline, within)
            .filter_map(|t| t.net_name.as_deref())
            .filter(|net| !crystal.nets.contains(*net) && !ground(Some(*net)))
            .collect();
        for net in &here {
            found
                .entry((*net).to_owned())
                .or_default()
                .push(layer.to_owned());
        }
        nets.extend(here);
        let pour = poured(layout, pours, layer, &middle, TOUCHING_NM)
            .into_iter()
            .map(|p| p.zone)
            .max_by_key(|z| z.priority);
        if pour.is_some_and(|z| ground(z.net_name.as_deref())) {
            break;
        }
    }
    (found, nets)
}

/// The copper under an antenna that is not its own: pours over its middle, tracks and pads anywhere under it
fn under_antenna<'l>(
    layout: &'l Layout,
    pours: &[Pour<'l>],
    antenna: &Placed,
) -> (OnLayers, BTreeSet<&'l str>, BTreeSet<PartId>) {
    let middle = [centre(&antenna.outline)];
    let foreign = |net: Option<&str>| net.is_none_or(|n| !antenna.nets.contains(n));
    let mut found = OnLayers::new();
    let mut nets = BTreeSet::new();
    let mut parts = BTreeSet::new();
    for layer in stack(layout) {
        let mut here: BTreeSet<String> = BTreeSet::new();
        for pour in poured(layout, pours, layer, &middle, TOUCHING_NM) {
            if let Some(net) = pour.zone.net_name.as_deref() {
                here.insert(format!("the zone of {net}"));
                nets.insert(net);
            }
        }
        for t in tracks(layout, layer, &antenna.outline, TOUCHING_NM) {
            let net = t.net_name.as_deref();
            if let Some(net) = net.filter(|_| foreign(net)) {
                here.insert(format!("a track of {net}"));
                nets.insert(net);
            }
        }
        for p in pads(layout, antenna.id, layer, &antenna.outline, TOUCHING_NM) {
            let owner = layout.footprint(p.footprint);
            if foreign(p.net_name.as_deref()) {
                here.insert(format!("a pad of {}", owner.reference));
                parts.extend(owner.part);
            }
        }
        for what in here {
            found.entry(what).or_default().push(layer.to_owned());
        }
    }
    (found, nets, parts)
}

fn ids(cx: &Ctx, nets: &BTreeSet<&str>) -> Vec<NetId> {
    nets.iter()
        .filter_map(|n| cx.board().net_by_name(n))
        .collect()
}

fn crystal(cx: &Ctx, layout: &Layout, pours: &[Pour], part: PartId) -> Option<Finding> {
    let place = Placed::of(layout, part)?;
    let clearance = cx.param(&META, "crystal_clearance");
    let (found, nets) = beside_crystal(cx, layout, pours, &place, clearance * NM_PER_MM);
    if found.is_empty() {
        return None;
    }
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    Some(
        cx.finding(&META)
            .part(part)
            .related_nets(ids(cx, &nets))
            .message(format!(
                "signals run under or beside the crystal {} with no ground between: {}",
                cx.board().part(part).designator,
                named(&found)
            ))
            .fact("signals", nets.len(), source)
            .fact(
                "crystal_clearance",
                cx.units().len((clearance * NM_PER_MM).round() as i64),
                cx.param_source(&META, "crystal_clearance"),
            )
            .fix(
                "route the signals around the crystal and its load capacitors, with a ground pour under them on the \
                 next layer",
            )
            .build(),
    )
}

fn antenna(cx: &Ctx, layout: &Layout, pours: &[Pour], part: PartId) -> Option<Finding> {
    let place = Placed::of(layout, part).filter(|p| p.has_body(layout))?;
    let (found, nets, parts) = under_antenna(layout, pours, &place);
    if found.is_empty() {
        return None;
    }
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    Some(
        cx.finding(&META)
            .part(part)
            .related_nets(ids(cx, &nets))
            .related_parts(parts)
            .message(format!(
                "copper under the antenna {}: {}",
                cx.board().part(part).designator,
                named(&found)
            ))
            .fact("copper", named(&found), source)
            .fix(
                "a rule area under the antenna, on every copper layer, that keeps out pours, tracks and pads, as large \
                 as the antenna's datasheet asks for",
            )
            .build(),
    )
}

/// Whether an antenna needs a ground plane under it: a patch, by its footprint, symbol or description
fn wants_ground(cx: &Ctx, layout: &Layout, part: PartId) -> bool {
    let p = cx.board().part(part);
    let placed = layout.footprints.iter().find(|f| f.part == Some(part));
    [
        p.lib_id.as_str(),
        p.field("Description").unwrap_or(""),
        placed.map_or("", |f| f.lib_id.as_str()),
        placed.map_or("", |f| f.value.as_str()),
    ]
    .iter()
    .any(|t| t.to_lowercase().contains("patch"))
}

impl Check for Lay18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted crystal with a track of another signal under it or within `crystal_clearance`, with no ground pour
    /// on a layer between, and each antenna with a pour, a track or a pad of another part under it. Patch antennas,
    /// which need a ground plane, and antennas soldered to one pad are left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let pours = pours(layout);
        let mut out = Vec::new();
        for part in cx.components() {
            if cx.fitted(part) && cx.classes().get(part) == PartClass::Crystal {
                out.extend(crystal(cx, layout, &pours, part));
            } else if is_antenna(cx, part) && !wants_ground(cx, layout, part) {
                out.extend(antenna(cx, layout, &pours, part));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay18));

#[cfg(test)]
mod tests {
    use super::hull;
    use erc_model::pt_mm;

    // Y1: /SIG between its pads on its own side. Y2: /SIG under it on the bottom, and no ground between. Y3: the
    // same with a ground pour on an inner layer between (right). Y4: /SIG 1 mm beside it (right). AE1: the ground
    // pour of the bottom under it. AE2: the same with a rule area that keeps it out (right).
    #[test]
    fn crystals_and_antennas() {
        let found = crate::testing::fingerprints(&super::Lay18, "lay-18_keepouts");
        assert_eq!(
            found,
            ["LAY-18:part AE1", "LAY-18:part Y1", "LAY-18:part Y2"],
            "{found:?}"
        );
    }

    #[test]
    fn convex_outlines() {
        let points = [
            (0.0, 0.0),
            (2.0, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
            (0.0, 2.0),
            (1.0, 0.0),
        ];
        let outline = hull(points.map(|(x, y)| pt_mm(x, y)).to_vec());
        assert_eq!(outline.len(), 4, "{outline:?}");
        assert!(!outline.contains(&pt_mm(1.0, 1.0)));
    }
}
