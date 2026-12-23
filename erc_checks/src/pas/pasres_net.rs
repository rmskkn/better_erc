//! The circuits whose accuracy their resistors set, by the roles of the resistors (NET-23): feedback, reference and
//! ADC input dividers, current shunts, the gain networks of op-amps that an ADC reads, and the resistors that set a
//! part's own reference current. `BOM-16` and `BOM-19` judge their tolerances, the `PAS` checks their drift and grade.

use crate::Ctx;
use crate::ana::adc_levels::may_be_analog;
use crate::ana::analog_path::{adc_inputs, sense_amps};
use crate::ana::{connected, units};
use erc_analysis::calc::drift::into_ratio;
use erc_analysis::divider::Divider;
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// What a circuit's resistors set
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Purpose {
    Feedback,
    Reference,
    AdcInput,
    Shunt,
    Gain,
    /// One resistor at a setting pin, such as the SET pin of a regulator
    Setting,
}

impl Purpose {
    /// `feedback divider`, `feedback dividers`
    pub fn name(self, many: bool) -> &'static str {
        match (self, many) {
            (Purpose::Feedback, false) => "feedback divider",
            (Purpose::Feedback, true) => "feedback dividers",
            (Purpose::Reference, false) => "reference divider",
            (Purpose::Reference, true) => "reference dividers",
            (Purpose::AdcInput, false) => "ADC input divider",
            (Purpose::AdcInput, true) => "ADC input dividers",
            (Purpose::Shunt, false) => "current shunt",
            (Purpose::Shunt, true) => "current shunts",
            (Purpose::Gain, false) => "gain network",
            (Purpose::Gain, true) => "gain networks",
            (Purpose::Setting, false) => "setting resistor",
            (Purpose::Setting, true) => "setting resistors",
        }
    }

    /// What a change of the resistors moves
    pub fn result(self) -> &'static str {
        match self {
            Purpose::Feedback => "output voltage",
            Purpose::Reference => "reference voltage",
            Purpose::AdcInput | Purpose::Shunt => "reading",
            Purpose::Gain => "gain",
            Purpose::Setting => "set value",
        }
    }
}

/// Resistors that set one accuracy together
pub(crate) struct Network {
    pub role: Purpose,
    /// The IC that uses what they set
    pub reader: PartId,
    /// The pins of the reader that they serve
    pub pins: Vec<PinId>,
    /// Without 0 Ω links, in part order
    pub resistors: Vec<PartId>,
    /// How much of a small change of a resistor arrives at what the network sets; 1 for one that is not listed
    effects: BTreeMap<PartId, f64>,
    /// The divider they make, when they make one
    pub divider: Option<Divider>,
    /// What says that the reader is one, when that is assumed
    pub assumed: Option<Provenance>,
}

impl Network {
    /// How much of a small relative change of a resistor arrives at what the network sets
    pub fn effect(&self, part: PartId) -> f64 {
        self.effects.get(&part).copied().unwrap_or(1.0)
    }
}

/// Every such circuit of the board, each set of resistors once
pub(crate) fn networks(cx: &Ctx) -> Vec<Network> {
    let found = divided(cx)
        .into_iter()
        .chain(sensed(cx))
        .chain(gains(cx))
        .chain(settings(cx));
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for mut network in found {
        network
            .resistors
            .retain(|r| cx.values().get(*r).value.is_some_and(|ohms| ohms > 0.0));
        network.resistors.sort();
        network.resistors.dedup();
        if !network.resistors.is_empty() && seen.insert(network.resistors.clone()) {
            out.push(network);
        }
    }
    out
}

/// The dividers whose resistors have the role of one: the tap is the net that has the role's pins on it or behind a
/// series resistor
fn divided(cx: &Ctx) -> Vec<Network> {
    let b = cx.board();
    let mut taps = BTreeSet::new();
    let mut out = Vec::new();
    for (part, fact) in cx.passive_roles().iter() {
        let role = match fact.value.role {
            PassiveRole::FeedbackDivider => Purpose::Feedback,
            PassiveRole::RefDivider => Purpose::Reference,
            PassiveRole::AdcDivider => Purpose::AdcInput,
            _ => continue,
        };
        let (one, two) = fact.value.pins;
        for net in [one, two].into_iter().filter_map(|p| b.pin(p).net) {
            if cx.power().is_power_net(net) || taps.contains(&net) {
                continue;
            }
            let at = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net);
            if let Some(network) = at.and_then(|d| read(cx, d, part, role, fact)) {
                taps.insert(net);
                out.push(network);
            }
        }
    }
    out
}

/// A divider as the network of `role` that `part` has a share in; `None` when it is another divider's part
fn read(
    cx: &Ctx,
    divider: Divider,
    part: PartId,
    role: Purpose,
    fact: &Fact<Assignment>,
) -> Option<Network> {
    let b = cx.board();
    let resistors = divider.parts();
    if !resistors.contains(&part) {
        return None;
    }
    let at_tap = |pin: PinId| {
        b.pin(pin)
            .net
            .is_some_and(|n| n == divider.tap || divider.branches.iter().any(|l| l.end == n))
    };
    let pins: Vec<PinId> = fact
        .value
        .serves
        .iter()
        .copied()
        .filter(|p| at_tap(*p))
        .filter(|p| role != Purpose::AdcInput || measures(cx, *p, divider.top.end))
        .collect();
    let reader = b.pin(*pins.first()?).part;
    Some(Network {
        role,
        reader,
        pins,
        resistors,
        effects: effects(&divider),
        divider: Some(divider),
        assumed: fact.source.is_estimate().then(|| fact.source.clone()),
    })
}

/// How much of a change of each resistor arrives at the ratio of a divider
fn effects(divider: &Divider) -> BTreeMap<PartId, f64> {
    let whole = into_ratio(divider.ratio());
    let mut out = BTreeMap::new();
    for leg in [&divider.top, &divider.bottom] {
        let total = leg.ohms();
        for element in &leg.elements {
            let ohms = element.ohms();
            for r in element.resistors.iter().filter(|r| r.ohms > 0.0) {
                out.insert(r.part, whole * (ohms / total) * (ohms / r.ohms));
            }
        }
    }
    out
}

/// Whether an ADC input measures the voltage of `top` through a divider. A divider from the ADC's own supply gives the
/// same reading whatever that supply is: a strap that tells board revisions apart.
fn measures(cx: &Ctx, pin: PinId, top: NetId) -> bool {
    let class = cx.classes().get(cx.board().pin(pin).part);
    if !class.is_ic()
        || matches!(class, PartClass::Opamp | PartClass::Comparator)
        || !may_be_analog(cx, pin)
    {
        return false;
    }
    let supply = cx
        .pins()
        .get(pin)
        .and_then(|p| p.supply.as_ref())
        .map(|f| f.value);
    supply.is_none_or(|supply| {
        let volts = |net: NetId| cx.power_tree().volts(net);
        let level = volts(top).is_some() && volts(top) == volts(supply);
        supply != top && !level
    })
}

/// The shunts that current-sense amplifiers and monitors measure across
fn sensed(cx: &Ctx) -> Vec<Network> {
    sense_amps(cx)
        .into_iter()
        .map(|amp| {
            let resistors = cx
                .passive_roles()
                .with_role(PassiveRole::Shunt)
                .filter(|(_, f)| {
                    f.value
                        .serves
                        .iter()
                        .any(|p| [amp.pos, amp.neg].contains(p))
                })
                .map(|(part, _)| part)
                .collect();
            Network {
                role: Purpose::Shunt,
                reader: amp.part,
                pins: vec![amp.pos, amp.neg],
                resistors,
                effects: BTreeMap::new(),
                divider: None,
                assumed: None,
            }
        })
        .collect()
}

/// The gain resistors of each op-amp that an ADC reads
fn gains(cx: &Ctx) -> Vec<Network> {
    let b = cx.board();
    units(cx, PartClass::Opamp)
        .into_iter()
        .filter_map(|unit| {
            let (input, output) = (unit.inn?, connected(cx, unit.out)?);
            let resistors: Vec<PartId> = cx
                .passive_roles()
                .with_role(PassiveRole::Gain)
                .filter(|(part, f)| {
                    f.value.serves.contains(&input) && b.part(*part).pins.len() == 2
                })
                .map(|(part, _)| part)
                .collect();
            if resistors.len() < 2 || adc_inputs(cx, output).is_empty() {
                return None;
            }
            Some(Network {
                role: Purpose::Gain,
                reader: unit.part,
                pins: vec![input],
                resistors,
                effects: BTreeMap::new(),
                divider: None,
                assumed: None,
            })
        })
        .collect()
}

/// The resistors alone at a setting pin; several at one pin are not judged
fn settings(cx: &Ctx) -> Vec<Network> {
    let b = cx.board();
    let mut at: BTreeMap<PinId, Vec<(PartId, &Fact<Assignment>)>> = BTreeMap::new();
    for (part, fact) in cx.passive_roles().with_role(PassiveRole::SetResistor) {
        for pin in &fact.value.serves {
            at.entry(*pin).or_default().push((part, fact));
        }
    }
    at.into_iter()
        .filter_map(|(pin, found)| {
            let [(part, fact)] = found.as_slice() else {
                return None;
            };
            (b.part(*part).pins.len() == 2).then(|| Network {
                role: Purpose::Setting,
                reader: b.pin(pin).part,
                pins: vec![pin],
                resistors: vec![*part],
                effects: BTreeMap::new(),
                divider: None,
                assumed: fact.source.is_estimate().then(|| fact.source.clone()),
            })
        })
        .collect()
}
