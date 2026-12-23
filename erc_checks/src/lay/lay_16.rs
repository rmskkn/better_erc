//! `LAY-16` Trace width below the current it carries

use super::NM_PER_MM;
use super::lay_16_copper::{BoardCopper, NetCopper, Run};
use super::lay_16_flow::{Network, carry};
use crate::losses::{Stated, about, assumed, net_current, series_current};
use crate::meta::*;
use crate::text::{designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::feed::{MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::layout::{Layout, Track};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Lay16;

static META: CheckMeta = CheckMeta {
    id: "LAY-16",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::Layout,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rise",
            default: 20.0,
            unit: "°C",
            doc: "how much warmer than the board a track may get",
            choices: &[],
        },
        Param {
            name: "copper",
            default: 35.0,
            unit: "µm",
            doc: "the thickness of the copper on layers whose thickness the board file does not state",
            choices: &[],
        },
        Param {
            name: "neck",
            default: 2.0,
            unit: "mm",
            doc: "a narrow stretch shorter than this is not judged: the wider copper at its ends cools it",
            choices: &[],
        },
    ],
};

/// The curve of the IPC-2221 charts, I = k · ΔT^0.44 · A^0.725, with I in A, ΔT in °C and A in square mils
const OUTER_K: f64 = 0.048;
const INNER_K: f64 = 0.024;
const RISE_EXPONENT: f64 = 0.44;
const AREA_EXPONENT: f64 = 0.725;
const NM_PER_MIL: f64 = 25_400.0;
const NM_PER_UM: f64 = 1_000.0;

/// How many tracks and loads a message names before it counts the rest
const NAMED_MAX: usize = 3;

/// What a track may carry
struct Limits<'c, 'l> {
    copper: &'c BoardCopper<'l>,
    /// °C
    rise: f64,
    /// Of layers that state none, nm
    thickness: f64,
}

impl Limits<'_, '_> {
    fn factor(&self, layer: &str) -> f64 {
        let k = if matches!(layer, "F.Cu" | "B.Cu") {
            OUTER_K
        } else {
            INNER_K
        };
        k * self.rise.powf(RISE_EXPONENT)
    }

    /// The thickness of a layer's copper, nm
    fn thickness(&self, layer: &str) -> f64 {
        let stated = self.copper.thickness(layer);
        stated.map_or(self.thickness, |nm| nm as f64)
    }

    /// The current at which a track is `rise` warmer than the board, A
    fn amperes(&self, track: &Track) -> f64 {
        let area = track.width as f64 * self.thickness(&track.layer) / (NM_PER_MIL * NM_PER_MIL);
        self.factor(&track.layer) * area.powf(AREA_EXPONENT)
    }

    /// The width that carries a current on a layer, nm
    fn width(&self, layer: &str, amperes: f64) -> f64 {
        let area = (amperes / self.factor(layer)).powf(1.0 / AREA_EXPONENT);
        area * NM_PER_MIL * NM_PER_MIL / self.thickness(layer)
    }
}

/// The part that brings a net its current. `None` when there are several or none can be told.
fn supply(cx: &Ctx, net: NetId) -> Option<PartId> {
    let only = |parts: BTreeSet<PartId>| match parts.len() {
        1 => parts.first().copied(),
        _ => None,
    };
    let mut makers = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| c.output == Some(net));
    if let Some(maker) = makers.next() {
        if makers.next().is_some() {
            return None;
        }
        let Some(node) = maker.switch_node else {
            return Some(maker.part);
        };
        let coils = cx.conduction().edges_at(net).filter(|e| e.far(net) == node);
        return only(coils.map(|e| e.part).collect());
    }
    let fed: BTreeSet<PartId> = cx
        .feeds()
        .links_at(net)
        .map(|l| l.part)
        .filter(|p| series_current(cx, *p).is_some_and(|s| s.to == net))
        .collect();
    if !fed.is_empty() {
        return only(fed);
    }
    // What makes a supply on the board feeds the connectors beside it
    let sources = cx.feeds().sources_on(net);
    let on_board: BTreeSet<PartId> = sources
        .iter()
        .filter(|s| s.kind != SourceKind::Connector)
        .map(|s| s.part)
        .collect();
    if !on_board.is_empty() {
        return only(on_board);
    }
    only(sources.iter().map(|s| s.part).collect())
}

/// Whether a pin surely takes next to none of a supply's current: a capacitor, a clamp, a divider, a signal of an IC
fn takes_none(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if class.is_ic() || class.is_transistor() {
        return cx.pins().what(pin).is_some_and(|what| {
            !matches!(
                what,
                PinUse::Supply
                    | PinUse::Ground
                    | PinUse::PowerOutput
                    | PinUse::SwitchNode
                    | PinUse::Drain
                    | PinUse::Source
                    | PinUse::Collector
                    | PinUse::Emitter
                    | PinUse::Channel
            )
        });
    }
    match class {
        PartClass::Capacitor { .. } | PartClass::TestPoint | PartClass::Crystal => true,
        PartClass::Resistor => {
            let ohms = cx.values().get(part).value;
            ohms.is_some_and(|ohms| ohms > MAX_FEED_OHMS)
        }
        PartClass::Diode { kind } => matches!(
            kind,
            Some(DiodeKind::Zener | DiodeKind::Tvs { .. } | DiodeKind::Led)
        ),
        _ => false,
    }
}

/// The two sides of a net whose current is stated
struct Sides {
    from: PartId,
    sources: BTreeSet<usize>,
    /// The pins that may take the current, with the nodes of their pads
    loads: Vec<(PinId, Vec<usize>)>,
}

/// `None` where the supply is not clear, or part of the net is not routed yet
fn sides(cx: &Ctx, net: NetId, copper: &NetCopper) -> Option<Sides> {
    let b = cx.board();
    let from = supply(cx, net)?;
    let mut sources = Vec::new();
    let mut loads = Vec::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if !cx.fitted(part) || takes_none(cx, pin) {
            continue;
        }
        let nodes = copper.of_pin(cx, pin);
        if nodes.is_empty() {
            return None;
        }
        if part == from {
            sources.extend(nodes);
        } else {
            loads.push((pin, nodes));
        }
    }
    let reached = copper.reached(&sources);
    let routed = loads
        .iter()
        .all(|(_, nodes)| nodes.iter().any(|n| reached.contains(n)));
    (!sources.is_empty() && !loads.is_empty() && routed).then(|| Sides {
        from,
        sources: sources.into_iter().collect(),
        loads,
    })
}

fn judge(cx: &Ctx, layout: &Layout, limits: &Limits, net: NetId) -> Option<Finding> {
    let stated = net_current(cx, net)?;
    if cx.power().is_ground(net) {
        return None;
    }
    let of_net = limits.copper.net(net)?;
    let sides = sides(cx, net, &of_net)?;
    let sinks: BTreeSet<usize> = sides.loads.iter().flat_map(|(_, n)| n).copied().collect();
    let network = Network {
        copper: &of_net,
        from: &sides.sources,
        to: &sinks,
        needed: stated.amperes,
        neck: cx.param(&META, "neck") * NM_PER_MM,
    };
    let cut = carry(&network, &|run: &Run| limits.amperes(run.track))?;
    let mut narrow: Vec<usize> = cut.links;
    narrow.sort_by_key(|i| of_net.links[*i].run.map_or(0, |r| r.track.width));
    let behind = sides
        .loads
        .iter()
        .filter(|(_, nodes)| !nodes.iter().any(|n| cut.near.contains(n)))
        .map(|(pin, _)| cx.board().pin(*pin).part);
    let behind: BTreeSet<PartId> = behind.collect();
    Some(finding(
        cx,
        layout,
        limits,
        &Narrow {
            net,
            stated,
            from: sides.from,
            behind,
            carries: cut.amperes,
            copper: &of_net,
            links: narrow,
        },
    ))
}

/// The tracks that are together too narrow for the current of a net
struct Narrow<'c, 'l> {
    net: NetId,
    stated: Stated,
    from: PartId,
    behind: BTreeSet<PartId>,
    /// What they carry, A
    carries: f64,
    copper: &'c NetCopper<'l>,
    links: Vec<usize>,
}

fn finding(cx: &Ctx, layout: &Layout, limits: &Limits, narrow: &Narrow) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let len = |nm: f64| u.len((nm / 1e4).round() as i64 * 10_000);
    let runs: Vec<(&Track, String)> = narrow
        .links
        .iter()
        .filter_map(|i| {
            let link = &narrow.copper.links[*i];
            let track = link.run?.track;
            let at = link.middle();
            let text = format!(
                "{} wide on {} at {}",
                u.len(track.width),
                track.layer,
                u.xy(at.x, at.y)
            );
            Some((track, text))
        })
        .collect();
    let names: Vec<&str> = runs.iter().map(|(_, text)| text.as_str()).collect();
    let layer = runs.first().map_or("F.Cu", |(t, _)| t.layer.as_str());
    let needed = limits.width(layer, narrow.stated.amperes);
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let (tracks, carry) = if runs.len() == 1 {
        ("a track", "carries")
    } else {
        ("tracks", "together carry")
    };
    let name = &b.net(narrow.net).name;
    let loads: Vec<String> = narrow
        .behind
        .iter()
        .map(|p| designators(cx, [*p]))
        .collect();
    let thickness = if limits.copper.thickness(layer).is_some() {
        source.clone()
    } else {
        assumed(cx, &META, "copper")
    };
    let f = cx
        .finding(&META)
        .net(narrow.net)
        .related_parts([narrow.from])
        .related_parts(narrow.behind.iter().copied())
        .message(format!(
            "{name} carries up to {}, but between {} and {} it runs through {tracks} {}, which {carry} only {} when {} °C warmer than the board",
            format_si(narrow.stated.amperes, Unit::Ampere),
            b.part(narrow.from).designator,
            first_of(&loads, NAMED_MAX),
            first_of(&names, NAMED_MAX),
            about(narrow.carries, Unit::Ampere),
            limits.rise,
        ))
        .fact("track widths", first_of(&names, NAMED_MAX), source)
        .fact(
            format!("{layer} copper thickness"),
            format!("{} µm", limits.thickness(layer) / NM_PER_UM),
            thickness,
        )
        .fact(
            "temperature rise",
            format!("{} °C", limits.rise),
            cx.param_source(&META, "rise"),
        )
        .fact(
            "current of a track",
            "I = k · ΔT^0.44 · A^0.725",
            Provenance::Derived {
                rule: "the formula of the IPC-2221 charts".to_owned(),
            },
        )
        .input("carries", format!("{:.2}", narrow.carries));
    narrow
        .stated
        .state(cx, f)
        .fix(format!(
            "a pour, or a track {} wide on {layer}, along the whole way",
            len(needed)
        ))
        .build()
}

impl Check for Lay16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets with a stated current of their own and one supply on them: the most that the copper between the pads
    /// of the supply and those of all loads together can carry. Zone fills, vias and pads limit nothing, nor does a
    /// narrow stretch shorter than `neck`. A net with a load that no copper reaches yet is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let copper = BoardCopper::of(layout);
        let limits = Limits {
            copper: &copper,
            rise: cx.param(&META, "rise"),
            thickness: cx.param(&META, "copper") * NM_PER_UM,
        };
        if limits.rise <= 0.0 || limits.thickness <= 0.0 {
            return Vec::new();
        }
        (0..cx.board().nets.len())
            .map(NetId::from_index)
            .filter_map(|net| judge(cx, layout, &limits, net))
            .collect()
    }
}

inventory::submit!(Registered(&Lay16));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_project};

    const SCHEMATIC: &str = "lay-16_narrow_supply_tracks";

    // Nets of 2 A from a connector to an IC. /+5V_A over 0.25 mm all the way, /+5V_F over two tracks of 0.15 mm side by
    // side. Right: /+5V_B over 1.5 mm with a thin branch to a capacitor, /+5V_C over a pour, /+5V_D with a neck of 1 mm at the
    // pad, /+5V_E not routed, /+5V_G over 0.25 mm with no current stated
    #[test]
    fn tracks_too_narrow_for_their_current() {
        let found = fingerprints_with(&super::Lay16, SCHEMATIC, &with_project(SCHEMATIC));
        assert_eq!(
            found,
            ["LAY-16:net /+5V_A", "LAY-16:net /+5V_F"],
            "{found:?}"
        );
    }

    #[test]
    fn a_long_neck_counts() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set("LAY-16.neck", 0.5).unwrap();
        let found = fingerprints_with(&super::Lay16, SCHEMATIC, &opts);
        assert_eq!(
            found,
            [
                "LAY-16:net /+5V_A",
                "LAY-16:net /+5V_D",
                "LAY-16:net /+5V_F"
            ],
            "{found:?}"
        );
    }
}
