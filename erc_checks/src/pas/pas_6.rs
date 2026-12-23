//! `PAS-6` Class 2 or 3 ceramic where the capacitance sets a frequency, time or corner that must hold

use super::pas_1::wrong_dielectrics;
use super::pasdiel::{
    Unfit, capacitors, finding, listed, network, op_amps, pin_named, signal_ends, unfit, words,
};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::analog::AmpUnit;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::power_tree::ConverterKind;
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas6;

static META: CheckMeta = CheckMeta {
    id: "PAS-6",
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
    overlaps: &["CLK-2"],
    params: &[
        Param {
            name: "filter_resistance",
            default: 470.0,
            unit: "Ω",
            doc: "the least resistor of an active filter: a smaller one behind an op-amp's output only keeps the amplifier stable",
            choices: &[],
        },
        Param {
            name: "class1_largest",
            default: 100e-9,
            unit: "F",
            doc: "the largest value that C0G ceramics have in small cases: above it the fix names other ways out",
            choices: &[],
        },
    ],
};

/// What a capacitance sets
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Sets {
    Frequency,
    Time,
    LoopFilter,
    Corner,
}

impl Sets {
    /// What the message says one capacitor or several do, before the pin it is about
    fn words(self, one: bool) -> &'static str {
        match (self, one) {
            (Sets::Frequency, true) => "sets the frequency of the oscillator at",
            (Sets::Frequency, false) => "set the frequency of the oscillator at",
            (Sets::Time, true) => "sets the time at",
            (Sets::Time, false) => "set the time at",
            (Sets::LoopFilter, true) => "is in the PLL loop filter at",
            (Sets::LoopFilter, false) => "are in the PLL loop filter at",
            (Sets::Corner, true) => "sets the corner of the active filter around",
            (Sets::Corner, false) => "set the corner of the active filter around",
        }
    }
}

/// A capacitor whose capacitance sets something, and the pin of the part it does that for
pub(super) struct Setting<'c> {
    pub edge: &'c Edge,
    pub sets: Sets,
    pub pin: PinId,
}

impl Check for Pas6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The capacitors that set a frequency, a time or a corner and are class 2 or 3 ceramics in at least one of their
    /// order codes, one finding for each network. What `PAS-1` reports for a datasheet's own words is left to it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut circuits: BTreeMap<(NetId, Sets), Circuit> = BTreeMap::new();
        let stated = wrong_dielectrics(cx);
        for setting in settings(cx) {
            if stated.contains(&setting.edge.part) {
                continue;
            }
            let Some(net) = signal_ends(cx, setting.edge).first().copied() else {
                continue;
            };
            let Some(unfit) = unfit(cx, setting.edge.part, |b| b.is_ferroelectric()) else {
                continue;
            };
            let circuit = circuits
                .entry((network(cx, net), setting.sets))
                .or_default();
            circuit.pins.insert(setting.pin);
            if let Element::Capacitor(Some(farads)) = setting.edge.element {
                circuit.largest = circuit.largest.max(farads);
            }
            if circuit.unfit.iter().all(|u| u.part != unfit.part) {
                circuit.unfit.push(unfit);
            }
        }
        circuits
            .iter()
            .map(|((_, sets), circuit)| circuit.report(cx, *sets))
            .collect()
    }
}

/// The capacitors of one network that do not suit
#[derive(Default)]
struct Circuit {
    unfit: Vec<Unfit>,
    pins: BTreeSet<PinId>,
    /// The largest of them, F
    largest: f64,
}

impl Circuit {
    fn report(&self, cx: &Ctx, sets: Sets) -> Finding {
        let pins: Vec<PinId> = self.pins.iter().copied().collect();
        let fix = if self.largest > cx.param(&META, "class1_largest") {
            "a PPS or polypropylene film capacitor, or larger resistors with C0G capacitors of a smaller value"
        } else {
            "C0G (NP0) capacitors of the same value"
        };
        finding(cx, &META, &self.unfit)
            .related_pins(pins.iter().copied())
            .message(format!(
                "{} {} {}: such a capacitance moves by percents with temperature, voltage and age",
                listed(cx, &self.unfit),
                sets.words(self.unfit.len() == 1),
                pin_list(cx, &pins),
            ))
            .fix(fix)
            .build()
    }
}

/// The capacitors that set something, whatever they are made of
pub(super) fn settings<'c>(cx: &'c Ctx) -> Vec<Setting<'c>> {
    let mut out: Vec<Setting> = capacitors(cx)
        .filter_map(|edge| {
            let (sets, pin) = timing(cx, edge).or_else(|| loop_filter(cx, edge))?;
            Some(Setting { edge, sets, pin })
        })
        .collect();
    for unit in op_amps(cx) {
        let Some(pin) = unit.out else {
            continue;
        };
        out.extend(active_filter(cx, &unit).into_iter().map(|edge| Setting {
            edge,
            sets: Sets::Corner,
            pin,
        }));
    }
    out
}

/// The parts of [`settings`]
pub(super) fn setting_parts(cx: &Ctx) -> BTreeSet<PartId> {
    settings(cx).iter().map(|s| s.edge.part).collect()
}

/// A capacitor at the timing pin of an oscillator, a one-shot or a 555
fn timing(cx: &Ctx, edge: &Edge) -> Option<(Sets, PinId)> {
    let b = cx.board();
    let grounded = [edge.a, edge.b].iter().any(|n| cx.power().is_ground(*n));
    signal_ends(cx, edge)
        .into_iter()
        .flat_map(|net| net_pins(b, net))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            part != edge.part && cx.fitted(part) && !cx.classes().get(part).is_connector()
        })
        .find_map(|pin| {
            let sets = sets_at(cx, pin)?;
            (sets == Sets::Time || grounded).then_some((sets, pin))
        })
}

/// What a capacitor at a pin sets, by the pin's name and the names of the part's other pins. A `CT` pin alone may be
/// the delay of a reset or the slope of a load switch, which need not hold.
fn sets_at(cx: &Ctx, pin: PinId) -> Option<Sets> {
    let part = cx.board().pin(pin).part;
    let names = words(&cx.board().pin(pin).name);
    let is = |word: &str| names.iter().any(|n| n == word);
    let one_shot = is("RCEXT") || is("RXCX") || (is("REXT") && is("CEXT"));
    let timer_555 = ["THR", "THRES", "THRESH", "THRESHOLD"].into_iter().any(is)
        && pin_named(cx, part, &["TR", "TRIG", "TRIGGER"]).is_some()
        && pin_named(cx, part, &["DIS", "DISCH", "DISCHARGE"]).is_some();
    if one_shot || timer_555 {
        return Some(Sets::Time);
    }
    let switching = cx.power_tree().of_part(part).any(|c| {
        !matches!(
            c.kind,
            ConverterKind::Linear | ConverterKind::LoadSwitch | ConverterKind::Charger
        )
    });
    let oscillator =
        is("COSC") || (is("CT") && (switching || pin_named(cx, part, &["RT"]).is_some()));
    oscillator.then_some(Sets::Frequency)
}

/// A capacitor of a PLL's loop filter. One without a resistor beside it bypasses the supply of a PLL.
fn loop_filter(cx: &Ctx, edge: &Edge) -> Option<(Sets, PinId)> {
    let pin = cx
        .passive_roles()
        .get(edge.part)
        .iter()
        .find(|f| f.value.role == PassiveRole::LoopFilter && f.value.pins == edge.pins)?
        .value
        .serves
        .first()
        .copied()?;
    signal_ends(cx, edge)
        .into_iter()
        .any(|net| {
            cx.conduction()
                .edges_at(net)
                .any(|e| matches!(e.element, Element::Resistor(_)))
        })
        .then_some((Sets::LoopFilter, pin))
}

/// The capacitors of the active filter around an op-amp: a net that a resistor or capacitor joins to an input and
/// another to the output (the middle of a Sallen-Key or multiple feedback filter), with at least two capacitors there
/// and at the input. The signal comes in at the middle through a third part: with two alone it lies in the compensation
/// of an error amplifier, whose corners need not hold.
fn active_filter<'c>(cx: &'c Ctx, unit: &AmpUnit) -> Vec<&'c Edge> {
    let b = cx.board();
    let net = |pin: Option<PinId>| pin.and_then(|p| b.pin(p).net);
    let Some(output) = net(unit.out) else {
        return Vec::new();
    };
    let least = cx.param(&META, "filter_resistance");
    let part_of_filter = |e: &Edge| match e.element {
        Element::Capacitor(_) => true,
        Element::Resistor(Some(ohms)) => ohms >= least,
        _ => false,
    };
    let graph = cx.conduction();
    let inputs = [net(unit.inp), net(unit.inn)].into_iter().flatten();
    for input in inputs.filter(|n| *n != output && !cx.power().is_power_net(*n)) {
        for first in graph.edges_at(input).filter(|e| part_of_filter(e)) {
            let middle = first.far(input);
            let feeds_back = graph
                .edges_at(middle)
                .any(|e| e.far(middle) == output && part_of_filter(e));
            let parts = graph.edges_at(middle).filter(|e| part_of_filter(e)).count();
            if middle == output || cx.power().is_power_net(middle) || !feeds_back || parts < 3 {
                continue;
            }
            let at_input = graph.edges_at(input).filter(|e| {
                let far = e.far(input);
                far == output || cx.power().is_ground(far)
            });
            let found: BTreeMap<PinId, &Edge> = graph
                .edges_at(middle)
                .chain(at_input)
                .filter(|e| matches!(e.element, Element::Capacitor(_)))
                .map(|e| (e.pins.0, e))
                .collect();
            if found.len() >= 2 {
                return found.into_values().collect();
            }
        }
    }
    Vec::new()
}

inventory::submit!(Registered(&Pas6));

#[cfg(test)]
mod tests {
    #[test]
    fn timing_capacitors() {
        // C1: RT/CT of an oscillator; C3: a 555; C6 and C7: a PLL loop filter; C9 and C10: a Sallen-Key filter.
        // Right: C2, C11 and C12 (C0G). Not judged: C4 (control voltage), C5 (reset delay), C8 (supply bypass of a
        // PLL), C13 and C14 (they keep an amplifier with a capacitive load stable), C15 and C16 (the compensation of
        // the error amplifier U10)
        let found = crate::testing::fingerprints(&super::Pas6, "pas-6_timing_capacitors");
        assert_eq!(
            found,
            [
                "PAS-6:part C1",
                "PAS-6:part C10|part C9",
                "PAS-6:part C3",
                "PAS-6:part C6|part C7"
            ],
            "{found:?}"
        );
    }
}
