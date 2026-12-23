//! `LAY-13` Track barely touching a via or pad it should connect to

use super::copper::{Copper, Groups, Pour, bbox, measured_copper, nearest, pours, via_on};
use super::lay_12::{copper_layers, lists};
use crate::meta::*;
use crate::text::{first_of, pin_list};
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_model::layout::{Layout, Pad, Pt, Track, Via};
use erc_model::{PinId, Provenance, Subject, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay13;

static META: CheckMeta = CheckMeta {
    id: "LAY-13",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[Param {
        name: "overlap",
        default: 33.0,
        unit: "%",
        doc: "share of a track's width by which it must reach into the pad, via or pour, 50 % at most: there the \
              middle of the track is on the edge of the copper",
        choices: &[],
    }],
};

/// How many pins a message names of the side that hangs on a sliver
const PINS_SHOWN: usize = 3;

/// The gap up to which two pieces of copper touch, nm: positions are rounded to the nanometre
const TOUCHING_NM: f64 = 1.0;

/// A track along the edge of a pour is joined to it where the two overlap for this many widths of the track: the end
/// of a track across the edge overlaps for one at most
const ALONG: f64 = 1.5;

/// The narrowest copper of a zone that states none, nm: KiCad's default
const MIN_THICKNESS_NM: i64 = 250_000;

/// In how many steps a joint of the width needed is measured
const JOINT_STEPS: f64 = 8.0;

/// What a piece of copper on the board is
#[derive(Clone, Copy)]
enum Body<'l> {
    Track(&'l Track),
    Via(&'l Via),
    Pad(&'l Pad),
}

/// A piece of copper of one net
struct Item<'l> {
    body: Body<'l>,
    copper: Vec<Copper>,
    bbox: Rect,
}

/// Two pieces of copper that touch and share too little. The pours follow the items in the numbers.
struct Sliver {
    /// The track, or what touches a pour
    from: usize,
    /// The pad, via or pour
    onto: usize,
    /// How far a track or via reaches into the copper, or how wide a pad and a pour touch, nm
    overlap: f64,
    needed: f64,
    at: Pt,
}

/// The copper of one net
struct Net<'a, 'l> {
    items: &'a [Item<'l>],
    pours: &'a [&'a Pour<'l>],
    copper: &'a BTreeSet<&'l str>,
    /// Share of a track's width that must overlap
    share: f64,
}

impl Item<'_> {
    fn on(&self, layer: &str) -> bool {
        match self.body {
            Body::Track(t) => t.layer == layer,
            Body::Via(v) => via_on(v, layer),
            Body::Pad(p) => lists(&p.layers, layer),
        }
    }
}

/// `None` for a pad of a shape that is not measured
fn item(body: Body<'_>) -> Option<Item<'_>> {
    let copper = match body {
        Body::Track(t) => vec![Copper::track(t)],
        Body::Via(v) => vec![Copper::via(v)],
        Body::Pad(p) => measured_copper(p)?,
    };
    Some(Item {
        body,
        bbox: bbox(&copper)?,
        copper,
    })
}

/// The tracks, vias and plated pads of each net; a net with a pad of a shape that is not measured is left out
fn by_net(layout: &Layout) -> BTreeMap<&str, Vec<Item<'_>>> {
    let tracks = layout
        .tracks
        .iter()
        .map(|t| (t.net_name.as_deref(), Body::Track(t)));
    let vias = layout
        .vias
        .iter()
        .map(|v| (v.net_name.as_deref(), Body::Via(v)));
    let pads = layout
        .pads
        .iter()
        .filter(|p| p.kind != "np_thru_hole" && p.layers.iter().any(|l| l.ends_with(".Cu")))
        .map(|p| (p.net_name.as_deref(), Body::Pad(p)));
    let mut out: BTreeMap<&str, Vec<Item>> = BTreeMap::new();
    let mut unmeasured: BTreeSet<&str> = BTreeSet::new();
    for (net, body) in tracks.chain(vias).chain(pads) {
        let Some(net) = net.filter(|n| !n.is_empty()) else {
            continue;
        };
        match item(body) {
            Some(item) => out.entry(net).or_default().push(item),
            None => {
                unmeasured.insert(net);
            }
        }
    }
    out.retain(|net, _| !unmeasured.contains(net));
    out
}

/// How two pieces of copper of a net meet
enum Contact {
    None,
    Joined,
    /// How much they share, how much is needed (nm), and where
    Sliver(f64, f64, Pt),
}

/// `overlap` against what is needed
fn reaches(overlap: f64, needed: f64, at: Pt) -> Contact {
    if overlap >= needed - TOUCHING_NM {
        Contact::Joined
    } else if overlap > TOUCHING_NM {
        Contact::Sliver(overlap, needed, at)
    } else {
        Contact::None
    }
}

/// Whether two items that share a layer touch, and how far a track reaches into a pad or via
fn contact(net: &Net, a: &Item, b: &Item) -> Contact {
    if !net.copper.iter().any(|l| a.on(l) && b.on(l)) {
        return Contact::None;
    }
    let (track, width, target) = match (a.body, b.body) {
        (Body::Track(t), Body::Via(_) | Body::Pad(_)) => (a, t.width as f64, b),
        (Body::Via(_) | Body::Pad(_), Body::Track(t)) => (b, t.width as f64, a),
        _ => {
            let near = nearest(&a.copper, &b.copper);
            return if near.is_some_and(|n| n.gap <= TOUCHING_NM) {
                Contact::Joined
            } else {
                Contact::None
            };
        }
    };
    let middle: Vec<Copper> = track.copper.iter().map(Copper::centreline).collect();
    match nearest(&middle, &target.copper) {
        Some(near) => reaches(width / 2.0 - near.gap, net.share * width, near.to),
        None => Contact::None,
    }
}

/// Whether an item is joined to a pour. A track or via must reach into the fill. The spokes of a pad end just inside
/// it, so a pad must share as wide a joint as the zone's narrowest copper. An outline that was never filled says
/// nothing of the joint, and joins what it touches.
fn contact_pour(net: &Net, item: &Item, pour: &Pour) -> Contact {
    if !item.on(pour.layer) {
        return Contact::None;
    }
    let Some(near) = pour.area.nearest_of(&item.copper, TOUCHING_NM) else {
        return Contact::None;
    };
    if !pour.filled {
        return Contact::Joined;
    }
    let width = match item.body {
        Body::Track(t) => t.width,
        Body::Via(v) => v.size,
        Body::Pad(p) => {
            let narrowest = pour.zone.min_thickness.filter(|t| *t > 0);
            let needed = narrowest
                .unwrap_or(MIN_THICKNESS_NM)
                .min(p.size.x)
                .min(p.size.y) as f64;
            let pitch = needed / JOINT_STEPS;
            let joint = pour.area.span(&item.copper, pitch);
            // The ends of the joint lie up to one step farther out each
            return if joint + 2.0 * pitch >= needed {
                Contact::Joined
            } else {
                Contact::Sliver(joint, needed, near.to)
            };
        }
    } as f64;
    let middle: Vec<Copper> = item.copper.iter().map(Copper::centreline).collect();
    let Some(near) = pour.area.nearest_of(&middle, width / 2.0) else {
        return Contact::None;
    };
    let found = reaches(width / 2.0 - near.gap, net.share * width, near.to);
    let along = || pour.area.span(&item.copper, width / JOINT_STEPS) >= ALONG * width;
    if matches!(found, Contact::Sliver(..)) && along() {
        return Contact::Joined;
    }
    found
}

/// Joins the pours that touch, and what they join; gives the slivers onto a pour
fn join_pours(net: &Net, groups: &mut Groups) -> Vec<Sliver> {
    let first = net.items.len();
    let mut thin = Vec::new();
    for (p, pour) in net.pours.iter().enumerate() {
        for (q, other) in net.pours.iter().enumerate().skip(p + 1) {
            let touch = || pour.area.nearest_area(&other.area, TOUCHING_NM, &|_| true);
            if pour.layer == other.layer
                && groups.of(first + p) != groups.of(first + q)
                && touch().is_some()
            {
                groups.join(first + p, first + q);
            }
        }
        for (i, item) in net.items.iter().enumerate() {
            match contact_pour(net, item, pour) {
                Contact::Joined => groups.join(first + p, i),
                Contact::Sliver(overlap, needed, at) => thin.push(Sliver {
                    from: i,
                    onto: first + p,
                    overlap,
                    needed,
                    at,
                }),
                Contact::None => {}
            }
        }
    }
    thin
}

/// Joins the items that touch well, and gives the slivers among the other contacts
fn join_items(net: &Net, groups: &mut Groups) -> Vec<Sliver> {
    let items = net.items;
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|i| (items[*i].bbox.min.x, *i));
    let mut thin = Vec::new();
    for (n, &a) in order.iter().enumerate() {
        let near = order[n + 1..]
            .iter()
            .copied()
            .take_while(|b| items[*b].bbox.min.x <= items[a].bbox.max.x)
            .filter(|b| items[a].bbox.touches(items[*b].bbox));
        for b in near {
            match contact(net, &items[a], &items[b]) {
                Contact::Joined => groups.join(a, b),
                Contact::Sliver(overlap, needed, at) => {
                    let (from, onto) = match items[a].body {
                        Body::Track(_) => (a, b),
                        _ => (b, a),
                    };
                    thin.push(Sliver {
                        from,
                        onto,
                        overlap,
                        needed,
                        at,
                    });
                }
                Contact::None => {}
            }
        }
    }
    thin
}

/// The slivers that alone hold two parts of a net together, one for each two parts, each with the pads on the side
/// that has fewer; of a pour and what touches it with as many, the latter
fn slivers(net: &Net) -> Vec<(Sliver, Vec<usize>)> {
    let items = net.items;
    let mut groups = Groups::new(items.len() + net.pours.len());
    let mut thin = join_pours(net, &mut groups);
    thin.extend(join_items(net, &mut groups));
    // The widest contact between two parts of the net counts: a second sliver beside it holds no more
    let mut widest: BTreeMap<(usize, usize), Sliver> = BTreeMap::new();
    for sliver in thin {
        let (a, b) = (groups.of(sliver.from), groups.of(sliver.onto));
        let pair = (a.min(b), a.max(b));
        if a != b && widest.get(&pair).is_none_or(|w| sliver.overlap > w.overlap) {
            widest.insert(pair, sliver);
        }
    }
    let mut out = Vec::new();
    for sliver in widest.into_values() {
        let mut pads_with = |item: usize| -> Vec<usize> {
            let group = groups.of(item);
            (0..items.len())
                .filter(|i| matches!(items[*i].body, Body::Pad(_)) && groups.of(*i) == group)
                .collect()
        };
        let (before, behind) = (pads_with(sliver.from), pads_with(sliver.onto));
        let onto_pour = sliver.onto >= items.len();
        let fewer = if before.len() < behind.len() + usize::from(onto_pour) {
            before
        } else {
            behind
        };
        // A side without a pad is a track left over
        if !fewer.is_empty() {
            out.push((sliver, fewer));
        }
    }
    out
}

/// The schematic pins of a pad
fn pins(cx: &Ctx, layout: &Layout, pad: &Pad) -> Vec<PinId> {
    let part = layout.footprint(pad.footprint).part;
    part.map(|p| cx.board().pins_by_number(p, &pad.number).collect())
        .unwrap_or_default()
}

/// `the zone of /GND`, with its name where it has one
fn zone_text(net: &str, pour: &Pour) -> String {
    match pour.zone.name.as_deref().filter(|n| !n.is_empty()) {
        Some(name) => format!("the zone \"{name}\" of {net}"),
        None => format!("the zone of {net}"),
    }
}

/// What touches what, for the message, and the layer it is on
fn joint<'l>(
    cx: &Ctx,
    layout: &Layout,
    name: &str,
    net: &Net<'_, 'l>,
    sliver: &Sliver,
) -> (String, &'l str) {
    let overlap = cx.units().len(sliver.overlap.round() as i64);
    let what = |i: usize| match net.items[i].body {
        Body::Track(_) => format!("a track of {name}"),
        Body::Via(_) => format!("a via of {name}"),
        Body::Pad(p) => match pins(cx, layout, p) {
            pins if pins.is_empty() => format!("a pad of {name}"),
            pins => format!("pad {}", pin_list(cx, &pins)),
        },
    };
    let from = &net.items[sliver.from];
    let who = what(sliver.from);
    if let Some(pour) = sliver.onto.checked_sub(net.items.len()) {
        let pour = net.pours[pour];
        let zone = zone_text(name, pour);
        let text = match from.body {
            Body::Pad(_) => format!("{who} touches the fill of {zone} over only {overlap}"),
            _ => format!("{who} reaches only {overlap} into the fill of {zone}"),
        };
        return (text, pour.layer);
    }
    let onto = match net.items[sliver.onto].body {
        Body::Via(_) => "a via".to_owned(),
        _ => what(sliver.onto),
    };
    let layer = match from.body {
        Body::Track(t) => t.layer.as_str(),
        _ => "",
    };
    (format!("{who} reaches only {overlap} into {onto}"), layer)
}

fn finding(
    cx: &Ctx,
    layout: &Layout,
    name: &str,
    net: &Net,
    sliver: &Sliver,
    hanging: &[usize],
) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let of = |i: usize| match net.items.get(i).map(|item| item.body) {
        Some(Body::Pad(p)) => pins(cx, layout, p),
        _ => Vec::new(),
    };
    let mut cut: Vec<PinId> = hanging.iter().flat_map(|i| of(*i)).collect();
    cut.sort_by(|x, y| natural_cmp(&b.pin_name(*x), &b.pin_name(*y)));
    cut.dedup();
    let names: Vec<String> = cut.iter().map(|p| b.pin_name(*p)).collect();
    let hangs = if names.is_empty() {
        "part of the net".to_owned()
    } else {
        first_of(&names, PINS_SHOWN)
    };
    let (touching, layer) = joint(cx, layout, name, net, sliver);
    let source = || Provenance::Board {
        file: layout.file.clone(),
    };
    let out = cx.finding(&META);
    let out = match b.net_by_name(name) {
        Some(n) => out.net(n),
        None => out.subject(Subject::Board(cx.board_id)),
    };
    let fix = if sliver.onto >= net.items.len() {
        "draw the track well into the pour, or move the edge of the zone so that its fill covers the joint"
    } else {
        "draw the track to the middle of the pad or via"
    };
    out.pins(cut.first().copied())
        .related_pins(of(sliver.from))
        .related_pins(of(sliver.onto))
        .related_pins(cut.iter().take(PINS_SHOWN).copied())
        .message(format!(
            "{touching} on {layer}, and nothing else joins {hangs} to the rest of the net"
        ))
        .fact("place", u.xy(sliver.at.x, sliver.at.y), source())
        .fact(
            "overlap needed",
            u.len(sliver.needed.round() as i64),
            match net.items[sliver.from].body {
                Body::Pad(_) => source(),
                _ => cx.param_source(&META, "overlap"),
            },
        )
        .fix(fix)
        .build()
}

impl Check for Lay13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Tracks that touch a pad or via of their net and reach into it by less than `overlap` of their width, and
    /// tracks, vias and pads that only touch the fill of a zone of their net, where this contact alone holds pads of
    /// the net together. Tracks, vias, pads and fills join the rest, however narrow a fill is between two of them. A
    /// zone that was never filled joins what touches its outline, so nothing in it is reported.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let share = (cx.param(&META, "overlap") / 100.0).min(0.5);
        let copper = copper_layers(layout);
        let poured = pours(layout);
        let mut by_name: BTreeMap<&str, Vec<&Pour>> = BTreeMap::new();
        for pour in &poured {
            if let Some(name) = pour.zone.net_name.as_deref() {
                by_name.entry(name).or_default().push(pour);
            }
        }
        let mut out = Vec::new();
        for (name, items) in by_net(layout) {
            let net = Net {
                items: &items,
                pours: by_name.get(name).map(Vec::as_slice).unwrap_or_default(),
                copper: &copper,
                share,
            };
            for (sliver, hanging) in slivers(&net) {
                out.push(finding(cx, layout, name, &net, &sliver, &hanging));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay13));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SCHEMATIC: &str = "lay-13_sliver_contacts";

    // R1.2 is clipped by the track from J1.1, and the track from J1.2 only clips the via that leads to R2.2. The
    // track from R7.2 only clips the edge of the /G pour at J1.7, and the /H pour at J1.8 only a corner of R8.2.
    // Right: R3 (the track ends in the pad), R4 (the end is on the pad's edge), R5 (clipped, and a second track joins
    // it), R6 (clipped in a zone that was never filled), R9 (clipped where the /I pour covers pad and track), R10 (a
    // spoke of the /J pour), and a stub that clips J1.3 and leads nowhere.
    #[test]
    fn slivers() {
        let found = fingerprints(&super::Lay13, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LAY-13:net /A|pin R1.2",
                "LAY-13:net /B|pin R2.2",
                "LAY-13:net /G|pin R7.2",
                "LAY-13:net /H|pin R8.2"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_smaller_overlap() {
        // The slivers of tracks are 0.03 mm of 0.2 mm; what a pad needs is the zone's
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-13.overlap", "10").unwrap();
        let found = fingerprints_with(&super::Lay13, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-13:net /H|pin R8.2"], "{found:?}");
    }
}
