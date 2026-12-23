//! What the checks on losses share (`RATE-21`, `RAIL-26`, `DEC-6`, `DEC-9`, `PIN-10`, `PIN-13`): the current through a
//! part in series with a supply, and out of a regulator, from what the project file states.
//!
//! Only a stated current counts. A rail's current goes through a series part when the part is the only way in: the
//! rail has no regulator of its own and no path around the part. A second supply behind a diode of its own is no way
//! around, because it may be off. In front of the part, the net's current counts when nothing else takes any of it.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::meta::CheckMeta;
use crate::project_file::nets::toml_key;
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::part_data::Figure;
use erc_model::system::primary_name;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

/// The largest current the project states for one net of a rail
pub(crate) struct Stated {
    pub net: NetId,
    pub amperes: f64,
    source: Provenance,
}

impl Stated {
    fn largest(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<Stated> {
        let (net, amperes) = nets
            .iter()
            .filter_map(|n| Some((*n, cx.project_net(*n)?.current?)))
            .filter(|(_, amperes)| *amperes > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        let name = primary_name(&cx.board().net(net).name);
        Some(Stated {
            net,
            amperes,
            source: Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.current", toml_key(name)),
            },
        })
    }

    /// `1.5 A of +3V3`
    pub(crate) fn describe(&self, cx: &Ctx) -> String {
        format!(
            "{} of {}",
            format_si(self.amperes, Unit::Ampere),
            cx.board().net(self.net).name
        )
    }

    /// Adds the current to a finding's facts and inputs
    pub(crate) fn state<'c, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        let name = &cx.board().net(self.net).name;
        f.related_nets([self.net])
            .fact(
                format!("{name} current"),
                format_si(self.amperes, Unit::Ampere),
                self.source.clone(),
            )
            .input(format!("{name} current"), self.amperes)
    }
}

/// The current through a part in series with a supply
pub(crate) struct SeriesCurrent {
    pub stated: Stated,
    /// The net on the supply's side
    pub from: NetId,
    /// The net on the load's side
    pub to: NetId,
}

/// Whether a link carries a supply on; a switching node belongs to a converter, not to a rail
fn carries(cx: &Ctx, l: &Link) -> bool {
    let nodes = &cx.power().switching_nodes;
    !nodes.contains(&l.a)
        && !nodes.contains(&l.b)
        && (l.kind != LinkKind::Resistor || l.ohms.is_none_or(|ohms| ohms <= MAX_FEED_OHMS))
}

/// The nets joined to `net` by anything but a diode, not through the part `without`
pub(crate) fn rail_of(cx: &Ctx, net: NetId, without: Option<PartId>) -> BTreeSet<NetId> {
    cx.feeds()
        .region([net], &|l: &Link| {
            Some(l.part) != without && l.kind != LinkKind::Diode && carries(cx, l)
        })
        .into_keys()
        .collect()
}

/// The largest current the project states for a net itself, without the rest of its rail
pub(crate) fn net_current(cx: &Ctx, net: NetId) -> Option<Stated> {
    Stated::largest(cx, &BTreeSet::from([net]))
}

/// What brings power to a rail
#[derive(Default)]
struct Fed {
    /// A supply made on the board, or a battery
    made: bool,
    /// A connector, which brings power in or takes it out
    connector: bool,
    /// Another rail, through a diode
    diode: bool,
}

impl Fed {
    fn of(cx: &Ctx, rail: &BTreeSet<NetId>, without: PartId) -> Fed {
        let mut fed = Fed::default();
        for net in rail {
            fed.made |= cx.power_tree().made_by(*net).is_some();
            for source in cx.feeds().sources_on(*net) {
                match source.kind {
                    SourceKind::Connector => fed.connector = true,
                    SourceKind::Regulator
                    | SourceKind::LoadSwitch
                    | SourceKind::PowerOut
                    | SourceKind::Battery => fed.made = true,
                }
            }
            fed.diode |= cx
                .feeds()
                .links_at(*net)
                .any(|l| l.part != without && l.forward == Some(*net) && !rail.contains(&l.a));
        }
        fed
    }

    /// Whether power comes from this rail to `load` through a part of the kind between them
    fn feeds(&self, load: &Fed, kind: LinkKind) -> bool {
        if load.made {
            return false;
        }
        let outside = self.connector || self.diode;
        let beside_supply = load.diode && kind != LinkKind::Diode;
        self.made || (outside && !load.connector && !beside_supply)
    }
}

/// The current through a two-terminal part in series with a supply. `None` when the project states none, when the
/// direction is not clear, and when some of the stated current may take another way.
pub(crate) fn series_current(cx: &Ctx, part: PartId) -> Option<SeriesCurrent> {
    let mut links = cx.feeds().links.iter().filter(|l| l.part == part);
    let (Some(link), None) = (links.next(), links.next()) else {
        return None;
    };
    let channels = cx.conduction().edges.iter().filter(|e| e.part == part);
    if channels.count() != 1 {
        return None;
    }
    current_through(cx, link)
}

/// The current through a transistor that switches a supply, as [`series_current`] has it for a two-terminal part.
/// `None` for a package with several transistors too.
pub(crate) fn switched_current(cx: &Ctx, part: PartId) -> Option<SeriesCurrent> {
    let mut links = cx.feeds().links.iter().filter(|l| l.part == part);
    let (Some(link), None) = (links.next(), links.next()) else {
        return None;
    };
    let transistors = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| e.part == part && matches!(e.element, Element::Transistor { .. }));
    if link.kind != LinkKind::Transistor || transistors.count() != 1 {
        return None;
    }
    current_through(cx, link)
}

/// The stated current through a link that is the only way between its two rails
fn current_through(cx: &Ctx, link: &Link) -> Option<SeriesCurrent> {
    let part = link.part;
    if !carries(cx, link) {
        return None;
    }
    let around = cx
        .feeds()
        .region([link.a], &|l: &Link| l.part != part && carries(cx, l));
    if around.contains_key(&link.b) {
        return None;
    }
    let ends = [(link.a, link.b), (link.b, link.a)];
    ends.into_iter()
        .filter(|(from, _)| link.other(*from).is_some())
        .find_map(|(from, to)| {
            let (supply, load) = (rail_of(cx, from, Some(part)), rail_of(cx, to, Some(part)));
            if !Fed::of(cx, &supply, part).feeds(&Fed::of(cx, &load, part), link.kind) {
                return None;
            }
            let taken = Stated::largest(cx, &load);
            let given = Stated::largest(cx, &supply).filter(|_| only_way_out(cx, &supply, part));
            let stated = taken
                .into_iter()
                .chain(given)
                .max_by(|a, b| a.amperes.total_cmp(&b.amperes))?;
            Some(SeriesCurrent { stated, from, to })
        })
}

/// Whether all current of a rail leaves through `part`: one supply is on it, and besides that nothing that takes
/// more than a measuring divider does
fn only_way_out(cx: &Ctx, rail: &BTreeSet<NetId>, part: PartId) -> bool {
    let mut supplies = BTreeSet::new();
    rail.iter().all(|net| {
        net_pins(cx.board(), *net).all(|pin| {
            let other = cx.board().pin(pin).part;
            if other == part || !cx.fitted(other) || takes_nothing(cx, rail, *net, other) {
                return true;
            }
            let supply = supplies_rail(cx, *net, pin, other);
            if supply {
                supplies.insert(other);
            }
            supply
        })
    }) && supplies.len() <= 1
}

fn supplies_rail(cx: &Ctx, net: NetId, pin: PinId, part: PartId) -> bool {
    cx.feeds().sources_on(net).iter().any(|s| s.pin == pin)
        || cx
            .power_tree()
            .converters
            .iter()
            .any(|c| c.part == part && c.output == Some(net))
        || cx
            .feeds()
            .links_at(net)
            .any(|l| l.part == part && l.forward == Some(net))
}

/// Whether a part takes no steady current worth counting from `net` out of the rail
fn takes_nothing(cx: &Ctx, rail: &BTreeSet<NetId>, net: NetId, part: PartId) -> bool {
    let inside = cx
        .feeds()
        .links_at(net)
        .any(|l| l.part == part && rail.contains(&l.a) && rail.contains(&l.b));
    inside
        || match cx.classes().get(part) {
            PartClass::Capacitor { .. } | PartClass::TestPoint => true,
            PartClass::Diode {
                kind: Some(DiodeKind::Zener | DiodeKind::Tvs { .. }),
            } => true,
            PartClass::Resistor => cx
                .values()
                .get(part)
                .value
                .is_some_and(|ohms| ohms > MAX_FEED_OHMS),
            // The inductor of the converter that makes the rail
            PartClass::Inductor => cx
                .conduction()
                .edges_at(net)
                .any(|e| e.part == part && cx.power().switching_nodes.contains(&e.far(net))),
            _ => false,
        }
}

/// The current out of a regulator at its output net: the largest one the project states for a net of its rail.
/// `None` when another supply is on the rail too.
pub(crate) fn output_current(cx: &Ctx, regulator: PartId, output: NetId) -> Option<Stated> {
    let rail = rail_of(cx, output, None);
    let alone = rail.iter().all(|net| {
        cx.power_tree()
            .converters
            .iter()
            .all(|c| c.output != Some(*net) || c.part == regulator)
            && cx
                .feeds()
                .sources_on(*net)
                .iter()
                .all(|s| s.part == regulator || s.kind == SourceKind::Connector)
    });
    if !alone {
        return None;
    }
    Stated::largest(cx, &rail)
}

/// The hottest ambient the project states, °C
pub(crate) fn hottest_ambient(cx: &Ctx) -> Option<(f64, Provenance)> {
    let (_, max) = cx.config().intent.ambient?;
    let source = Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: "intent.ambient".to_owned(),
    };
    Some((max, source))
}

/// Where a figure of the check's own comes from: the project's setting, else an assumption
pub(crate) fn assumed(cx: &Ctx, meta: &CheckMeta, param: &str) -> Provenance {
    match cx.param_source(meta, param) {
        set @ Provenance::ProjectFile { .. } => set,
        _ => Provenance::Assumed {
            rule: format!("{}.{param}", meta.id),
        },
    }
}

pub(crate) fn datasheet(figure: &Figure) -> Provenance {
    Provenance::Datasheet {
        doc: figure.doc.clone(),
    }
}

/// A computed value to three digits (`41.2 mA`)
pub(crate) fn about(value: f64, unit: Unit) -> String {
    format_si(format!("{value:.2e}").parse().unwrap_or(value), unit)
}
