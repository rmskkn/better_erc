//! `SHORT-8` Direct connections to battery and other high-energy nets

use crate::bat::lithium::{Pack, Protection, packs, states_protected_packs};
use crate::meta::*;
use crate::project_file::nets::{NetUse, toml_key};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::graph::part_nets;
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Short8;

static META: CheckMeta = CheckMeta {
    id: "SHORT-8",
    category: "SHORT",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "min_limit_resistance",
        default: 1.0,
        unit: "ohm",
        doc: "a series resistor above this limits the current of a short; one up to it does not",
        choices: &[],
    }],
};

/// A battery or an input that can deliver far more current than the board takes
struct Source {
    parts: BTreeSet<PartId>,
    /// Its terminals that are no ground
    terminals: BTreeSet<NetId>,
    /// One of its terminals is the ground of the board
    grounded: bool,
    /// What says that it is one: the name, value and source of the fact
    fact: (String, String, Provenance),
}

/// The nets that a source holds at each of its terminals with nothing to limit the current, by a number for each
/// terminal
type Poles = BTreeMap<NetId, usize>;

/// The pole of the grounds
const GROUND: usize = 0;

impl Check for Short8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The capacitors, TVS diodes and zeners between two poles of a high-energy source: the parts that fail short
    /// with nothing ahead of them. An IC on such a net is `PIN-4`'s, a cell with no protector `BAT-1`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        sources(cx)
            .into_iter()
            .filter_map(|source| {
                let poles = poles(cx, &source);
                let exposed: BTreeSet<PartId> = cx
                    .conduction()
                    .edges
                    .iter()
                    .filter(|e| fails_short(e) && !source.parts.contains(&e.part))
                    .filter(|e| match (poles.get(&e.a), poles.get(&e.b)) {
                        (Some(a), Some(b)) => a != b,
                        _ => false,
                    })
                    .map(|e| e.part)
                    .collect();
                (!exposed.is_empty()).then(|| finding(cx, source, &exposed))
            })
            .collect()
    }
}

fn fails_short(edge: &Edge) -> bool {
    matches!(
        edge.element,
        Element::Capacitor(_) | Element::Zener | Element::Clamp
    )
}

/// The lithium cells and packs with no protection, then the connectors on nets that the project file calls a battery
/// or power from outside
fn sources(cx: &Ctx) -> Vec<Source> {
    let b = cx.board();
    let packs = packs(cx);
    let of_packs: BTreeSet<NetId> = packs.iter().flat_map(|p| p.terminals.clone()).collect();
    let mut out: Vec<Source> = packs
        .iter()
        .filter(|p| p.protection(cx) == Protection::Missing)
        .map(|p| of_pack(cx, p))
        .collect();
    for (i, net) in b.nets.iter().enumerate() {
        let id = NetId::from_index(i);
        if cx.power().is_ground(id) || of_packs.contains(&id) {
            continue;
        }
        let stated = match cx.project_net(id).and_then(|n| n.kind) {
            Some(NetUse::Battery) if !states_protected_packs(cx) => "battery",
            Some(NetUse::External) => "external",
            _ => continue,
        };
        let sources = cx.feeds().sources_on(id);
        let made_here = sources.iter().any(|s| {
            matches!(
                s.kind,
                SourceKind::Regulator | SourceKind::LoadSwitch | SourceKind::PowerOut
            )
        });
        let parts: BTreeSet<PartId> = sources
            .iter()
            .filter(|s| s.kind == SourceKind::Connector)
            .map(|s| s.part)
            .collect();
        if made_here || parts.is_empty() {
            continue;
        }
        let source = Provenance::ProjectFile {
            file: cx.config().file.clone().unwrap_or_default(),
            key: format!("nets.{}.kind", toml_key(&net.name)),
        };
        out.push(Source {
            parts,
            terminals: BTreeSet::from([id]),
            grounded: true,
            fact: (format!("{} kind", net.name), stated.to_owned(), source),
        });
    }
    out
}

fn of_pack(cx: &Ctx, pack: &Pack) -> Source {
    let b = cx.board();
    let parts = pack.parts();
    let grounded = pack.cells.is_empty()
        || parts
            .iter()
            .flat_map(|p| part_nets(b, *p))
            .any(|n| cx.power().is_ground(n));
    let fact = match pack.cells.first() {
        Some(cell) => (
            format!("{} type", b.part(cell.part).designator),
            cell.kind.clone(),
            cell.source.clone(),
        ),
        None => (
            format!("{} type", designators(cx, parts.iter().copied())),
            "battery on a charger".to_owned(),
            Provenance::Derived {
                rule: "a connector on the battery net of a charger".into(),
            },
        ),
    };
    Source {
        parts,
        terminals: pack.terminals.clone(),
        grounded,
        fact,
    }
}

/// The nets at each terminal, through diodes, ferrites, inductors and small resistors. A fuse, a transistor, a switch
/// and a jumper end them.
fn poles(cx: &Ctx, source: &Source) -> Poles {
    let limit = cx.param(&META, "min_limit_resistance");
    let switched = |net: NetId| cx.power().switching_nodes.contains(&net);
    let pass = |l: &Link| match l.kind {
        LinkKind::Ferrite | LinkKind::NetTie | LinkKind::Internal | LinkKind::Diode => true,
        LinkKind::Inductor => !switched(l.a) && !switched(l.b),
        LinkKind::Resistor => l.ohms.is_some_and(|r| r <= limit),
        LinkKind::Fuse | LinkKind::Switch | LinkKind::Jumper | LinkKind::Transistor => false,
    };
    let to_ground = |e: &Edge| match e.element {
        Element::Short | Element::Ferrite => true,
        Element::Resistor(ohms) => ohms.is_some_and(|r| r <= limit),
        _ => false,
    };
    let mut out = Poles::new();
    let mut grounded = source.grounded;
    for (i, terminal) in source.terminals.iter().enumerate() {
        if out.contains_key(terminal) {
            continue;
        }
        let nets = cx.feeds().reach([*terminal], &pass);
        // The return of a cell through a sense resistor
        let returns = nets.keys().any(|net| {
            let mut edges = cx.conduction().edges_at(*net);
            edges.any(|e| to_ground(e) && cx.power().is_ground(e.far(*net)))
        });
        grounded |= returns;
        let pole = if returns { GROUND } else { i + 1 };
        for net in nets.into_keys() {
            out.entry(net).or_insert(pole);
        }
    }
    if grounded {
        out.extend(cx.power().grounds.keys().map(|g| (*g, GROUND)));
    }
    out
}

fn finding(cx: &Ctx, source: Source, exposed: &BTreeSet<PartId>) -> Finding {
    let b = cx.board();
    let from = designators(cx, source.parts.iter().copied());
    let what = designators(cx, exposed.iter().copied());
    let nets: Vec<&str> = source
        .terminals
        .iter()
        .map(|n| b.net(*n).name.as_str())
        .collect();
    let (is, one) = if exposed.len() == 1 {
        ("is", "if it fails short, it")
    } else {
        ("are", "one that fails short")
    };
    let (name, value, stated) = source.fact;
    cx.finding(&META)
        .parts(source.parts)
        .nets(source.terminals.iter().copied())
        .related_parts(exposed.iter().copied())
        .message(format!(
            "{what} {is} straight across {from} ({}), ahead of any fuse or protection: {one} carries all the current that {from} can deliver",
            crate::text::and_list(&nets)
        ))
        .input(&name, &value)
        .fact(name, value, stated)
        .input("exposed", &what)
        .fix("a fuse or a protector right at the source with these parts after it; a capacitor that has to stay ahead of it as two in series")
        .build()
}

inventory::submit!(Registered(&Short8));

#[cfg(test)]
mod tests {
    #[test]
    fn parts_ahead_of_the_fuse() {
        // BT1 with C1 across and C2 behind R1 (10 mΩ); J1, stated external, with D1 ahead of F1. Right: BT2 (C4 behind
        // F2, C5 and C6 in series), BT3 (a protected cell with C7), J2 (external, C8 behind F3), J3 (nothing stated)
        let found = crate::testing::fingerprints(&super::Short8, "short-8_ahead_of_the_fuse");
        assert_eq!(
            found,
            ["SHORT-8:net /BAT_A|part BT1", "SHORT-8:net /VIN_A|part J1",],
            "{found:?}"
        );
    }
}
