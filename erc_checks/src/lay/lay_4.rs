//! `LAY-4` Check stackup

use super::copper::stack;
use super::distance;
use super::lay_12::{TEARDROP, holds, lists};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_model::layout::{Layout, Pt, Zone};
use erc_model::{NetId, Provenance, Subject};
use std::collections::BTreeMap;

pub struct Lay4;

static META: CheckMeta = CheckMeta {
    id: "LAY-4",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Rails, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "plane_share",
            default: 0.5,
            unit: "",
            doc: "share of the board that ground zones cover on a layer that counts as a ground plane",
            choices: &[],
        },
        Param {
            name: "signal_share",
            default: 0.1,
            unit: "",
            doc: "share of the board's track length from which a layer counts as a signal layer",
            choices: &[],
        },
    ],
};

/// Places looked at along each side of the board
const STEPS: i64 = 40;

/// Copper layers from which a board has inner ones for planes
const LAYERS_MIN: usize = 4;

/// Share of the board from which a net's area on a layer is worth its name in the message
const NAMED_SHARE: f64 = 0.05;

/// What fills a copper layer and what runs on it
struct Copper<'l> {
    layer: &'l str,
    /// Share of the board under ground zones
    ground: f64,
    /// Share of the board under the zones of each other net
    others: BTreeMap<&'l str, f64>,
    /// Share of the board's track length
    tracks: f64,
}

impl Copper<'_> {
    fn covered(&self) -> f64 {
        self.ground + self.others.values().sum::<f64>()
    }
}

/// The middles of a grid of cells over the pads. A board file can hold a frame or a panel around the board, the
/// pads are always on it.
fn places(layout: &Layout) -> Vec<Pt> {
    let Some(board) = Rect::around(layout.pads.iter().map(|p| p.at)) else {
        return Vec::new();
    };
    let at = |start: i64, length: i64, step: i64| start + length * (2 * step + 1) / (2 * STEPS);
    (0..STEPS)
        .flat_map(|i| (0..STEPS).map(move |j| (i, j)))
        .map(|(i, j)| {
            Pt::new(
                at(board.min.x, board.width(), i),
                at(board.min.y, board.height(), j),
            )
        })
        .collect()
}

/// The net of the zone that fills around each place on a layer: the one of the highest priority there
fn filled<'l>(layout: &'l Layout, layer: &str, places: &[Pt]) -> Vec<Option<&'l str>> {
    let zones: Vec<&Zone> = layout
        .zones
        .iter()
        .filter(|z| {
            z.keepout.is_empty()
                && lists(&z.layers, layer)
                && !z.name.as_deref().is_some_and(|n| n.starts_with(TEARDROP))
        })
        .collect();
    places
        .iter()
        .map(|at| {
            zones
                .iter()
                .filter(|z| holds(&z.outline, *at))
                .max_by_key(|z| z.priority)
                .and_then(|z| z.net_name.as_deref())
        })
        .collect()
}

/// The copper layers from the top to the bottom, with what is on them
fn filled_stack<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<Copper<'l>> {
    let places = places(layout);
    let ground = |net: &str| {
        cx.board()
            .net_by_name(net)
            .is_some_and(|n| cx.power().is_ground(n))
    };
    let mut lengths: BTreeMap<&str, f64> = BTreeMap::new();
    for track in &layout.tracks {
        *lengths.entry(&track.layer).or_default() += distance(track.start, track.end);
    }
    let routed = lengths.values().sum::<f64>().max(1.0);
    let part = 1.0 / places.len().max(1) as f64;
    stack(layout)
        .into_iter()
        .map(|layer| {
            let mut shares: BTreeMap<&str, f64> = BTreeMap::new();
            for net in filled(layout, layer, &places).into_iter().flatten() {
                *shares.entry(net).or_default() += part;
            }
            let (grounds, others): (BTreeMap<&str, f64>, BTreeMap<&str, f64>) =
                shares.into_iter().partition(|&(net, _)| ground(net));
            Copper {
                layer,
                ground: grounds.values().sum(),
                others,
                tracks: lengths.get(layer).copied().unwrap_or_default() / routed,
            }
        })
        .collect()
}

/// `In2.Cu is filled with /+3V3 and /+1V8` or `In2.Cu has no plane`, and the nets it names
fn fill_text<'l>(copper: &Copper<'l>) -> (String, Vec<&'l str>) {
    let mut nets: Vec<(&str, f64)> = copper
        .others
        .iter()
        .map(|(net, share)| (*net, *share))
        .filter(|(_, share)| *share >= NAMED_SHARE)
        .collect();
    nets.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    nets.truncate(4);
    let names: Vec<&str> = nets.into_iter().map(|(net, _)| net).collect();
    let text = if names.is_empty() {
        format!("{} has no plane", copper.layer)
    } else {
        format!("{} is filled with {}", copper.layer, and_list(&names))
    };
    (text, names)
}

impl Check for Lay4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A board of four copper layers or more with planes, on which a layer that carries a good part of the tracks has
    /// no ground plane on a layer next to it: one finding with all such layers
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let plane_share = cx.param(&META, "plane_share");
        let stack = filled_stack(cx, layout);
        // Without any plane the layout is not finished
        if stack.len() < LAYERS_MIN || !stack.iter().any(|c| c.covered() >= plane_share) {
            return Vec::new();
        }
        let beside = |at: usize| {
            let above = at.checked_sub(1).and_then(|i| stack.get(i));
            above.into_iter().chain(stack.get(at + 1))
        };
        let signal_share = cx.param(&META, "signal_share");
        let bare: Vec<usize> = (0..stack.len())
            .filter(|at| stack[*at].tracks >= signal_share)
            .filter(|at| beside(*at).all(|c| c.ground < plane_share))
            .collect();
        if bare.is_empty() {
            return Vec::new();
        }
        let board = || Provenance::Board {
            file: layout.file.clone(),
        };
        let mut neighbours: Vec<&Copper> = Vec::new();
        for copper in bare.iter().flat_map(|at| beside(*at)) {
            if !neighbours.iter().any(|n| n.layer == copper.layer) {
                neighbours.push(copper);
            }
        }
        let (texts, nets): (Vec<String>, Vec<Vec<&str>>) =
            neighbours.iter().map(|c| fill_text(c)).unzip();
        let nets: Vec<NetId> = nets
            .into_iter()
            .flatten()
            .filter_map(|n| cx.board().net_by_name(n))
            .collect();
        let layers: Vec<&str> = bare.iter().map(|at| stack[*at].layer).collect();
        let mut f = cx
            .finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_nets(nets)
            .message(format!(
                "the signals on {} have no ground plane on a layer next to them: {}",
                and_list(&layers),
                texts.join(", ")
            ))
            .fix(
                "give each signal layer a ground plane next to it (signal, ground, ground, signal on four layers) and route the supplies as wide tracks and areas on the signal layers",
            );
        for at in &bare {
            let copper = &stack[*at];
            f = f
                .fact(
                    format!("{} share of the track length", copper.layer),
                    format!("{:.0} %", copper.tracks * 100.0),
                    board(),
                )
                .input("signal layer", copper.layer);
        }
        for copper in neighbours {
            f = f
                .fact(
                    format!("{} share under ground zones", copper.layer),
                    format!("{:.0} %", copper.ground * 100.0),
                    board(),
                )
                .input("neighbour", copper.layer);
        }
        vec![f.build()]
    }
}

inventory::submit!(Registered(&Lay4));

#[cfg(test)]
mod tests {
    use crate::testing::fingerprints;

    // Signal, ground, supplies, signal: the tracks on the bottom run over a plane cut into two supplies.
    #[test]
    fn signals_beside_a_power_plane() {
        let found = fingerprints(&super::Lay4, "lay-4_split_power_plane");
        assert_eq!(found, ["LAY-4:board lay-4_split_power_plane"], "{found:?}");
    }

    // Signal, ground, ground, signal, the supplies poured on the bottom.
    #[test]
    fn ground_beside_each_signal_layer() {
        let found = fingerprints(&super::Lay4, "lay-4_two_ground_planes");
        assert!(found.is_empty(), "{found:?}");
    }
}
