//! `PAS-7` Class 2 ceramic in an audio or precision analog signal path

use super::pas_6::setting_parts;
use super::pasdiel::{Unfit, capacitors, finding, listed, network, op_amps, signal_ends, unfit};
use crate::meta::*;
use crate::project_file::nets::NetUse;
use crate::{Ctx, Finding};
use erc_analysis::analog::amp_units;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

pub struct Pas7;

static META: CheckMeta = CheckMeta {
    id: "PAS-7",
    category: "PAS",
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
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "lowest_signal",
            default: 20.0,
            unit: "Hz",
            doc: "the lowest frequency of the signals",
            choices: &[],
        },
        Param {
            name: "coupling_margin",
            default: 10.0,
            unit: "",
            doc: "a coupling capacitor whose corner lies this many times below the lowest frequency has almost no signal across it",
            choices: &[],
        },
    ],
};

/// The signals a net carries, with the net that says so
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Path {
    /// The net's class names it, or the project file does
    Marked(NetId),
    /// At an op-amp of a board that the project calls an audio product
    Audio,
}

impl Check for Pas7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The capacitors with a signal across them in a path that is marked as audio, precision or analog, or at an
    /// op-amp of an audio product, that are class 2 or 3 ceramics: one finding for each network. What `PAS-6` judges
    /// is left to it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut circuits: BTreeMap<NetId, (Path, Vec<Unfit>)> = BTreeMap::new();
        for (edge, path) in in_paths(cx) {
            let Some(net) = signal_ends(cx, edge).first().copied() else {
                continue;
            };
            let Some(unfit) = unfit(cx, edge.part, |b| b.is_ferroelectric()) else {
                continue;
            };
            let (_, found) = circuits
                .entry(network(cx, net))
                .or_insert_with(|| (path, Vec::new()));
            if found.iter().all(|u| u.part != unfit.part) {
                found.push(unfit);
            }
        }
        circuits
            .values()
            .map(|(path, unfit)| report(cx, *path, unfit))
            .collect()
    }
}

/// The capacitors with a signal across them in such paths, whatever they are made of
fn in_paths<'c>(cx: &'c Ctx) -> Vec<(&'c Edge, Path)> {
    let elsewhere = setting_parts(cx);
    let amplifiers: BTreeSet<NetId> = op_amps(cx)
        .iter()
        .flat_map(|u| [u.inp, u.inn, u.out])
        .flatten()
        .filter_map(|p| cx.board().pin(p).net)
        .collect();
    capacitors(cx)
        .filter(|e| !elsewhere.contains(&e.part))
        .filter_map(|e| Some((e, path(cx, e, &amplifiers)?)))
        .filter(|(e, _)| carries_signal(cx, e))
        .collect()
}

/// The parts of [`in_paths`]
pub(super) fn signal_parts(cx: &Ctx) -> BTreeSet<PartId> {
    in_paths(cx).iter().map(|(e, _)| e.part).collect()
}

fn report(cx: &Ctx, path: Path, unfit: &[Unfit]) -> Finding {
    let b = cx.board();
    let place = match path {
        Path::Marked(net) => format!("the signal path of {}", b.net(net).name),
        Path::Audio => "an amplifier's signal path of an audio product".to_owned(),
    };
    let is = if unfit.len() == 1 { "is" } else { "are" };
    let marked = match path {
        Path::Marked(net) => Some(net),
        Path::Audio => None,
    };
    finding(cx, &META, unfit)
        .related_nets(marked)
        .message(format!(
            "{} {is} in {place}: such a capacitance follows the signal's own voltage, which adds distortion",
            listed(cx, unfit)
        ))
        .input("path", &place)
        .fix("C0G (NP0) for small values, PPS, polypropylene or polyester film for large ones; for a coupling capacitor a value with a corner far below the signal")
        .build()
}

/// Whether a capacitor is in an analog signal path the design marks as one
fn path(cx: &Ctx, edge: &Edge, amplifiers: &BTreeSet<NetId>) -> Option<Path> {
    let ends = signal_ends(cx, edge);
    if let Some(net) = ends.iter().copied().find(|n| is_marked(cx, *n)) {
        return Some(Path::Marked(net));
    }
    let audio = cx.config().intent.audio == Some(true);
    (audio && ends.iter().any(|n| amplifiers.contains(n))).then_some(Path::Audio)
}

/// Whether a net's class says audio or precision, or the project calls the net analog
fn is_marked(cx: &Ctx, net: NetId) -> bool {
    let class = cx.board().net(net).class.get().is_some_and(|class| {
        let class = class.to_lowercase();
        class.contains("audio") || class.contains("precision")
    });
    class || cx.project_net(net).and_then(|facts| facts.kind) == Some(NetUse::Analog)
}

/// Whether a signal voltage is across the capacitor: beside a feedback resistor, in a low-pass filter, or in series
/// with a corner that is not far below the signal
fn carries_signal(cx: &Ctx, edge: &Edge) -> bool {
    let has = |role: PassiveRole| {
        cx.passive_roles()
            .get(edge.part)
            .iter()
            .any(|f| f.value.role == role && f.value.pins == edge.pins)
    };
    if has(PassiveRole::FeedbackCap) {
        return true;
    }
    if has(PassiveRole::FilterCorner) {
        return !signal_ends(cx, edge).iter().any(|n| is_biased(cx, *n));
    }
    if !has(PassiveRole::Coupling) {
        return false;
    }
    let highest = cx.param(&META, "lowest_signal") / cx.param(&META, "coupling_margin");
    corner(cx, edge).is_some_and(|hertz| hertz > highest)
}

/// Whether a resistor holds a net at a rail: the capacitor there steadies a bias voltage
fn is_biased(cx: &Ctx, net: NetId) -> bool {
    cx.conduction()
        .edges_at(net)
        .any(|e| matches!(e.element, Element::Resistor(_)) && cx.power().is_rail(e.far(net)))
}

/// The corner of a coupling capacitor with the resistors on both of its sides, Hz; `None` when what an end is loaded
/// with is not known
fn corner(cx: &Ctx, edge: &Edge) -> Option<f64> {
    let Element::Capacitor(Some(farads)) = edge.element else {
        return None;
    };
    let ohms = side(cx, edge, edge.a)? + side(cx, edge, edge.b)?;
    (ohms > 0.0 && farads > 0.0).then(|| 1.0 / (TAU * ohms * farads))
}

/// The resistance a coupling capacitor sees at one end: its resistors in parallel, 0 at an output that drives it
fn side(cx: &Ctx, edge: &Edge, net: NetId) -> Option<f64> {
    let b = cx.board();
    let resistors: Vec<Option<f64>> = cx
        .conduction()
        .edges_at(net)
        .filter_map(|e| match e.element {
            Element::Resistor(ohms) => Some(ohms),
            _ => None,
        })
        .collect();
    let drives = |pin: PinId| {
        let part = b.pin(pin).part;
        cx.classes().get(part).is_connector()
            || cx.pins().what(pin) == Some(PinUse::AnalogOutput)
            || is_amplifier_output(cx, part, pin)
    };
    let driven = net_pins(b, net)
        .filter(|p| b.pin(*p).part != edge.part)
        .any(drives);
    if driven {
        return Some(0.0);
    }
    if resistors.is_empty() {
        return None;
    }
    let siemens: Option<f64> = resistors
        .into_iter()
        .map(|ohms| ohms.filter(|r| *r > 0.0).map(|r| 1.0 / r))
        .sum();
    siemens.map(|s| 1.0 / s)
}

fn is_amplifier_output(cx: &Ctx, part: PartId, pin: PinId) -> bool {
    cx.classes().get(part) == PartClass::Opamp
        && amp_units(cx.board(), part)
            .iter()
            .any(|u| u.out == Some(pin))
}

inventory::submit!(Registered(&Pas7));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_project};

    const CASE: &str = "pas-7_signal_capacitors";

    #[test]
    fn signal_paths() {
        // C1 and C2: coupling with a corner at 16 Hz, and feedback. Right: C3 (a corner below 1 Hz), C4 (C0G). C5 and
        // C6 are in no marked path, C7 steadies the bias
        let mut opts = with_project(CASE);
        let found = fingerprints_with(&super::Pas7, CASE, &opts);
        assert_eq!(found, ["PAS-7:part C1|part C2"], "{found:?}");
        opts.config.intent.audio = Some(true);
        let found = fingerprints_with(&super::Pas7, CASE, &opts);
        assert_eq!(
            found,
            ["PAS-7:part C1|part C2", "PAS-7:part C6"],
            "{found:?}"
        );
    }
}
