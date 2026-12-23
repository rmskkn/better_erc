//! `LAY-14` Creepage and clearance below the requirement across high voltage and isolation barriers

use super::copper::{Area, Copper, Near, bbox, measured_copper, nearest, pours, via_on};
use super::lay_12::lists;
use super::{NM_PER_MM, SIDES, prefix, side_name};
use crate::gnd::isolation::{Isolation, is_circuit_ground};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use draw_check::{Rect, Segment};
use erc_analysis::conduction::Element;
use erc_model::layout::{FootprintId, Geom, Layout, PadId, Pt, Side};
use erc_model::{NetId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay14;

static META: CheckMeta = CheckMeta {
    id: "LAY-14",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::Layout,
        Need::Project("LAY-14.distance"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "distance",
        default: 8.0,
        unit: "mm",
        doc: "the distance the standard of the application asks for along the surface between the two sides of an \
              isolation barrier, for its voltage, insulation, pollution degree and material group",
        choices: &[],
    }],
};

/// The rounding of two rotated positions, nm
const ROUNDING_NM: f64 = 1_000.0;

/// What a piece of copper is, for the message
#[derive(Clone, Copy)]
enum Body {
    Track,
    Via,
    Pad(PadId),
    /// The fill of a zone
    Fill,
    /// The outline of a zone that was never filled
    Outline,
}

/// The shape of an item
enum Extent {
    Pieces(Vec<Copper>),
    Area(Area),
}

impl Extent {
    fn bbox(&self) -> Option<Rect> {
        match self {
            Extent::Pieces(copper) => bbox(copper),
            Extent::Area(area) => Some(area.bbox()),
        }
    }

    /// Where two items come closest, when that may be within `within` nm; of two areas, among the places that are
    /// `clear`
    fn nearest(&self, other: &Extent, within: f64, clear: &dyn Fn(&Near) -> bool) -> Option<Near> {
        match (self, other) {
            (Extent::Pieces(a), Extent::Pieces(b)) => nearest(a, b),
            (Extent::Area(a), Extent::Area(b)) => a.nearest_area(b, within, clear),
            (Extent::Pieces(a), Extent::Area(b)) => b.nearest_of(a, within),
            (Extent::Area(a), Extent::Pieces(b)) => a.nearest_of(b, within),
        }
    }
}

/// A piece of copper on one side of the board and of a barrier
struct Item {
    net: NetId,
    domain: NetId,
    body: Body,
    extent: Extent,
    bbox: Rect,
}

/// The two domains of a barrier, the lower first
type Barrier = (NetId, NetId);

/// Two items on opposite sides of a barrier, where they come closest
struct Place {
    side: Side,
    near: Near,
    items: [(NetId, Body); 2],
}

/// What stands too close on a board
#[derive(Default)]
struct Found {
    /// By barrier and footprint: the pads of one part on both sides
    parts: BTreeMap<(Barrier, FootprintId), Place>,
    /// The rest of the copper, two pieces at a time
    copper: Vec<(Barrier, Place)>,
    /// By barrier: the nets of zones that were never filled and whose outline comes too close
    zones: BTreeMap<Barrier, BTreeSet<NetId>>,
}

fn put<K: Ord>(into: &mut BTreeMap<K, Place>, key: K, place: Place) {
    let closer = into
        .get(&key)
        .is_none_or(|known| place.near.gap < known.near.gap);
    if closer {
        into.insert(key, place);
    }
}

/// The domains that a barrier keeps apart from another one
fn split(isolation: &Isolation, domains: &BTreeMap<NetId, NetId>) -> BTreeSet<NetId> {
    let all: BTreeSet<NetId> = domains.values().copied().collect();
    all.iter()
        .copied()
        .filter(|a| all.iter().any(|b| isolation.apart(*a, *b)))
        .collect()
}

/// The domain of each net that is on one side of a barrier: what the isolation analysis says, then the nets behind
/// parts that conduct, as long as all of them lead to one domain
fn domains(cx: &Ctx, isolation: &Isolation) -> BTreeMap<NetId, NetId> {
    let board = cx.board();
    let chassis = |net: NetId| cx.power().is_ground(net) && !is_circuit_ground(cx, net);
    let mut known: BTreeMap<NetId, NetId> = (0..board.nets.len())
        .map(NetId::from_index)
        .filter(|net| !chassis(*net))
        .filter_map(|net| Some((net, isolation.domain(net)?)))
        .collect();
    let mut torn: BTreeSet<NetId> = isolation.crossing().map(|(net, _)| net).collect();
    loop {
        let mut reached: BTreeMap<NetId, BTreeSet<NetId>> = BTreeMap::new();
        for edge in &cx.conduction().edges {
            let apart = matches!(
                edge.element,
                Element::Capacitor(_) | Element::Isolated | Element::Coupled
            );
            if apart || isolation.is_barrier(edge.part) {
                continue;
            }
            for (from, to) in [(edge.a, edge.b), (edge.b, edge.a)] {
                if let Some(domain) = known.get(&from)
                    && !known.contains_key(&to)
                    && !torn.contains(&to)
                    && !chassis(to)
                {
                    reached.entry(to).or_default().insert(*domain);
                }
            }
        }
        if reached.is_empty() {
            return known;
        }
        for (net, domains) in reached {
            match domains.first() {
                Some(domain) if domains.len() == 1 => {
                    known.insert(net, *domain);
                }
                _ => {
                    torn.insert(net);
                }
            }
        }
    }
}

/// The copper on one side of the board of the nets that are on one side of a barrier
fn items(cx: &Ctx, layout: &Layout, domains: &BTreeMap<NetId, NetId>, side: Side) -> Vec<Item> {
    let board = cx.board();
    let layer = format!("{}.Cu", prefix(side));
    let by_name: BTreeMap<&str, NetId> = domains
        .keys()
        .map(|n| (board.net(*n).name.as_str(), *n))
        .collect();
    let tracks = layout
        .tracks
        .iter()
        .filter(|t| t.layer == layer)
        .map(|t| (&t.net_name, Body::Track, vec![Copper::track(t)]));
    let vias = layout
        .vias
        .iter()
        .filter(|v| via_on(v, &layer))
        .map(|v| (&v.net_name, Body::Via, vec![Copper::via(v)]));
    let pads = layout
        .pads
        .iter()
        .enumerate()
        .filter(|(_, p)| p.kind != "np_thru_hole" && lists(&p.layers, &layer))
        .filter_map(|(i, p)| {
            let body = Body::Pad(PadId::from_index(i));
            Some((&p.net_name, body, measured_copper(p)?))
        });
    let pieces = tracks
        .chain(vias)
        .chain(pads)
        .map(|(net, body, copper)| (net, body, Extent::Pieces(copper)));
    let zones = pours(layout)
        .into_iter()
        .filter(|p| p.layer == layer)
        .map(|p| {
            let body = if p.filled { Body::Fill } else { Body::Outline };
            (&p.zone.net_name, body, Extent::Area(p.area))
        });
    let mut out: Vec<Item> = pieces
        .chain(zones)
        .filter_map(|(name, body, extent)| {
            let net = *by_name.get(name.as_deref()?)?;
            Some(Item {
                net,
                domain: *domains.get(&net)?,
                body,
                bbox: extent.bbox()?,
                extent,
            })
        })
        .collect();
    out.sort_by_key(|i| i.bbox.min.x);
    out
}

/// The straight pieces of the board's edges and cutouts, those that footprints bring included
fn cuts(layout: &Layout) -> Vec<Segment> {
    let own = layout
        .footprints
        .iter()
        .flat_map(|f| &f.graphics)
        .filter(|s| s.layer == "Edge.Cuts");
    let mut out = Vec::new();
    for shape in layout.outline().chain(own) {
        let points: Vec<Pt> = match &shape.geom {
            Geom::Line(a, b) => vec![*a, *b],
            Geom::Arc { start, mid, end } => vec![*start, *mid, *end],
            Geom::Bezier(controls) => controls.to_vec(),
            Geom::Rect(a, b) => vec![*a, Pt::new(b.x, a.y), *b, Pt::new(a.x, b.y), *a],
            Geom::Circle { center, radius } => {
                let (x, y, r) = (center.x, center.y, *radius);
                [(-r, 0), (0, -r), (r, 0), (0, r), (-r, 0)]
                    .map(|(dx, dy)| Pt::new(x + dx, y + dy))
                    .to_vec()
            }
            Geom::Poly(corners) => corners.iter().chain(corners.first()).copied().collect(),
        };
        out.extend(points.windows(2).map(|p| Segment::new(p[0], p[1])));
    }
    out
}

/// The items on opposite sides of a barrier that come closer than `required` nm on one side of the board. Where a
/// cutout lies between the two, the surface is longer than the straight line, and the pair is left out.
fn search(
    layout: &Layout,
    isolation: &Isolation,
    side: Side,
    items: &[Item],
    required: f64,
    found: &mut Found,
) {
    let cuts = cuts(layout);
    let clear = |near: &Near| {
        let across = Segment::new(near.from, near.to);
        !cuts.iter().any(|c| c.touches(across))
    };
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            if (b.bbox.min.x - a.bbox.max.x) as f64 >= required {
                break;
            }
            if a.bbox.separation(b.bbox) as f64 >= required || !isolation.apart(a.domain, b.domain)
            {
                continue;
            }
            let Some(near) = a.extent.nearest(&b.extent, required, &clear) else {
                continue;
            };
            if near.gap >= required - ROUNDING_NM || !clear(&near) {
                continue;
            }
            let barrier = (a.domain.min(b.domain), a.domain.max(b.domain));
            let place = Place {
                side,
                near,
                items: [(a.net, a.body), (b.net, b.body)],
            };
            match (a.body, b.body) {
                (Body::Outline, _) | (_, Body::Outline) => {
                    let nets = [a, b]
                        .into_iter()
                        .filter(|i| matches!(i.body, Body::Outline));
                    let zones = found.zones.entry(barrier).or_default();
                    zones.extend(nets.map(|i| i.net));
                }
                (Body::Pad(p), Body::Pad(q))
                    if layout.pad(p).footprint == layout.pad(q).footprint =>
                {
                    let footprint = layout.pad(p).footprint;
                    put(&mut found.parts, (barrier, footprint), place);
                }
                _ => found.copper.push((barrier, place)),
            }
        }
    }
}

/// How a message names a piece of copper: `pad U1.3 of GND`, `a track of /CAN_H`
fn named(cx: &Ctx, layout: &Layout, (net, body): (NetId, Body)) -> String {
    let net = &cx.board().net(net).name;
    match body {
        Body::Track => format!("a track of {net}"),
        Body::Via => format!("a via of {net}"),
        Body::Fill | Body::Outline => format!("the zone of {net}"),
        Body::Pad(p) => {
            let pad = layout.pad(p);
            let reference = &layout.footprint(pad.footprint).reference;
            if pad.number.is_empty() {
                format!("a pad of {reference} on {net}")
            } else {
                format!("pad {reference}.{} on {net}", pad.number)
            }
        }
    }
}

fn finding(
    cx: &Ctx,
    layout: &Layout,
    grounds: [NetId; 2],
    place: &Place,
    own: Option<FootprintId>,
) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let [one, two] = grounds.map(|g| &b.net(g).name);
    let measured = u.len(place.near.gap.max(0.0).round() as i64);
    let required = u.len((cx.param(&META, "distance") * NM_PER_MM).round() as i64);
    let side = side_name(place.side);
    let pads = place.items.iter().filter_map(|(_, body)| match body {
        Body::Pad(p) => Some(layout.pad(*p)),
        _ => None,
    });
    let pins: Vec<PinId> = pads
        .filter_map(|p| Some((layout.footprint(p.footprint).part?, p)))
        .flat_map(|(part, p)| b.pins_by_number(part, &p.number))
        .collect();
    let between = format!(
        "{} and {}",
        named(cx, layout, place.items[0]),
        named(cx, layout, place.items[1])
    );
    let part = own.and_then(|f| layout.footprint(f).part);
    let out = match (own, part) {
        (Some(f), Some(part)) => cx
            .finding(&META)
            .part(part)
            .related_nets(grounds)
            .message(format!(
                "the pads of {} between {one} and {two} are {measured} apart on the {side}, and {required} is \
                 required: {between}",
                layout.footprint(f).reference
            ))
            .fix("a package with a wider body, or a slot in the board between its two rows of pads"),
        _ => {
            let middle = place.near.middle();
            cx.finding(&META)
                .nets(grounds)
                .message(format!(
                    "copper on the {one} side and on the {two} side of the barrier is {measured} apart on the {side}, \
                     and {required} is required: {between}, at {}",
                    u.xy(middle.x, middle.y)
                ))
                .fix("keep a strip of the required width free of copper on all layers along the whole barrier")
        }
    };
    out.related_nets(place.items.map(|(net, _)| net))
        .related_parts(pins.iter().map(|p| b.pin(*p).part).collect::<BTreeSet<_>>())
        .related_pins(pins)
        .fact(
            "measured",
            measured,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact("required", required, cx.param_source(&META, "distance"))
        .build()
}

/// The box around the pads of a footprint
fn pads_box(layout: &Layout, footprint: FootprintId) -> Option<Rect> {
    let pads = layout.footprint(footprint).pads.iter();
    pads.map(|id| layout.pad(*id))
        .map(|p| Rect::of(p.at, p.at).grown(p.size.x.max(p.size.y) / 2))
        .reduce(|a, b| a.union(b))
}

/// The closest place of each barrier, leaving out the way into a part that is itself too narrow: what lies between
/// the part's pads and is no closer than they are
fn closest(layout: &Layout, found: &mut Found) -> BTreeMap<Barrier, Place> {
    let narrow: Vec<(Barrier, f64, Rect)> = found
        .parts
        .iter()
        .filter_map(|((barrier, f), own)| Some((*barrier, own.near.gap, pads_box(layout, *f)?)))
        .collect();
    let mut out = BTreeMap::new();
    for (barrier, place) in std::mem::take(&mut found.copper) {
        let middle = place.near.middle();
        let explained = narrow.iter().any(|(of, gap, pads)| {
            *of == barrier && place.near.gap >= gap - ROUNDING_NM && pads.contains(middle)
        });
        if !explained {
            put(&mut out, barrier, place);
        }
    }
    out
}

impl Check for Lay14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Across each isolation barrier, the closest pads, tracks, vias and zone fills of its two sides on the top and
    /// the bottom, where they are closer than `distance`: a finding for each part whose own pads are, and one for the
    /// rest of the copper. A zone that was never filled is measured by its outline, which says how close its fill may
    /// come: a note names it. Inner layers and pairs with a cutout between them are not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let required = cx.param(&META, "distance") * NM_PER_MM;
        let isolation = Isolation::of(cx);
        let mut domains = domains(cx, &isolation);
        let split = split(&isolation, &domains);
        domains.retain(|_, domain| split.contains(domain));
        let mut found = Found::default();
        for side in SIDES {
            let items = items(cx, layout, &domains, side);
            search(layout, &isolation, side, &items, required, &mut found);
        }
        let grounds = |barrier: Barrier| [barrier.0, barrier.1].map(|d| isolation.ground(cx, d));
        for (barrier, nets) in &found.zones {
            let names: Vec<&str> = nets
                .iter()
                .map(|n| cx.board().net(*n).name.as_str())
                .collect();
            let [one, two] = grounds(*barrier).map(|g| &cx.board().net(g).name);
            cx.note(format!(
                "LAY-14: zones on {} that were never filled have outlines closer than {} to copper across the barrier \
                 between {one} and {two}; fill the zones and save the board to have them measured",
                and_list(&names),
                cx.units().len(required.round() as i64)
            ));
        }
        let copper = closest(layout, &mut found);
        let parts = found
            .parts
            .iter()
            .map(|((barrier, f), place)| finding(cx, layout, grounds(*barrier), place, Some(*f)));
        let copper = copper
            .iter()
            .map(|(barrier, place)| finding(cx, layout, grounds(*barrier), place, None));
        parts.chain(copper).collect()
    }
}

inventory::submit!(Registered(&Lay14));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    // 6 mm are required. The fill of a zone of /GND comes to 1.4 mm from the track of /LINK, a via of /GND_ISO stands
    // 2 mm from a track of /GND, and C1 across the barrier has its pads 3.4 mm apart. Right: the isolator U1, 7 mm
    // between its rows; C2, 3.4 mm with a slot between its pads; the track of /LINK, 0.5 mm from /GND_ISO and on the
    // same side.
    const SCHEMATIC: &str = "lay-14_barrier_distance";

    #[test]
    fn copper_across_the_barrier() {
        let found = fingerprints(&super::Lay14, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-14:net /GND|net /GND_ISO", "LAY-14:part C1"],
            "{found:?}"
        );
    }

    #[test]
    fn a_shorter_distance() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-14.distance", "3").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-14:net /GND|net /GND_ISO"], "{found:?}");
        // Closer than the via: only the fill
        opts.config.set_text("LAY-14.distance", "1.5").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-14:net /GND|net /GND_ISO"], "{found:?}");
        opts.config.set_text("LAY-14.distance", "1.3").unwrap();
        let found = fingerprints_with(&super::Lay14, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn unfilled_zones_are_noted() {
        let report = report_with(&super::Lay14, SCHEMATIC, &with_project(SCHEMATIC));
        let noted = |n: &str| n.starts_with("LAY-14: zones on /GND that were never filled");
        assert!(
            report.notes.iter().any(|n| noted(&n.message)),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn not_run_without_a_distance() {
        let report = report_with(&super::Lay14, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-14"));
    }
}
