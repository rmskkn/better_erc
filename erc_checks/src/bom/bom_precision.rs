//! The resistors whose tolerance goes into an accuracy, circuit by circuit, for `BOM-16` and `BOM-19`: feedback,
//! reference and ADC input dividers, current shunts and the gain networks of op-amps that an ADC reads. And the
//! tolerance a part states.

use super::bom_12::percent;
use super::mpns;
use crate::Ctx;
use crate::ana::adc_levels::{may_be_analog, stated_analog};
use crate::ana::analog_path::{SenseAmp, adc_inputs, joined, sense_amps, series_ohms};
use crate::ana::{between, connected, shunts, units};
use crate::component;
use crate::text::and_list;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::divider::{Divider, dividers};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, natural_cmp};
use std::collections::BTreeSet;

/// A resistor below this between two sense inputs is a shunt, ohms
const SHUNT_OHMS_MAX: f64 = 1.0;
/// The most resistance of a filter between a shunt and a sense input, ohms
const FILTER_OHMS_MAX: f64 = 1e3;

/// The most parts a message lists by name
const LISTED_MAX: usize = 8;

/// What a circuit's resistors set
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Role {
    Feedback,
    Reference,
    AdcInput,
    Shunt,
    Gain,
}

impl Role {
    /// `feedback divider`, `feedback dividers`
    pub fn name(self, many: bool) -> &'static str {
        match (self, many) {
            (Role::Feedback, false) => "feedback divider",
            (Role::Feedback, true) => "feedback dividers",
            (Role::Reference, false) => "reference divider",
            (Role::Reference, true) => "reference dividers",
            (Role::AdcInput, false) => "ADC input divider",
            (Role::AdcInput, true) => "ADC input dividers",
            (Role::Shunt, false) => "current shunt",
            (Role::Shunt, true) => "current shunts",
            (Role::Gain, false) => "gain network",
            (Role::Gain, true) => "gain networks",
        }
    }
}

/// Resistors that set one accuracy together
pub(super) struct Circuit {
    pub role: Role,
    /// The IC that uses what they set
    pub reader: PartId,
    /// Without 0 Ω links, in part order
    pub resistors: Vec<PartId>,
    /// What says that the reader is one, when that is assumed
    pub assumed: Option<Provenance>,
}

/// Every circuit of the board, each set of resistors once
pub(super) fn circuits(cx: &Ctx) -> Vec<Circuit> {
    let read = dividers(cx.view(), cx.classes(), cx.values(), cx.power());
    let found = read
        .iter()
        .filter_map(|d| divided(cx, d))
        .chain(sensed(cx))
        .chain(gains(cx));
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for mut circuit in found {
        circuit
            .resistors
            .retain(|r| cx.values().get(*r).value.is_some_and(|ohms| ohms > 0.0));
        circuit.resistors.sort();
        circuit.resistors.dedup();
        if !circuit.resistors.is_empty() && seen.insert(circuit.resistors.clone()) {
            out.push(circuit);
        }
    }
    out
}

/// A divider by the pin that reads its tap, directly or behind a series resistor
fn divided(cx: &Ctx, d: &Divider) -> Option<Circuit> {
    let b = cx.board();
    let pins: Vec<PinId> = std::iter::once(d.tap)
        .chain(d.branches.iter().map(|l| l.end))
        .flat_map(|n| net_pins(b, n))
        .filter(|p| cx.fitted(b.pin(*p).part))
        .collect();
    let used = |wanted: PinUse| pins.iter().find(|p| cx.pins().what(**p) == Some(wanted));
    let circuit = |role: Role, pin: PinId, assumed: Option<Provenance>| Circuit {
        role,
        reader: b.pin(pin).part,
        resistors: d.parts(),
        assumed,
    };
    if let Some(pin) = used(PinUse::Feedback) {
        return Some(circuit(Role::Feedback, *pin, None));
    }
    if let Some(pin) = used(PinUse::Reference) {
        return Some(circuit(Role::Reference, *pin, None));
    }
    let pin = *pins.iter().find(|p| measures(cx, **p, d.top.end))?;
    let assumed = stated_analog(cx, pin)
        .is_none()
        .then(|| Provenance::Assumed {
            rule: "a divider on a pin with an ADC input is measured by the ADC".to_owned(),
        });
    Some(circuit(Role::AdcInput, pin, assumed))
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

/// The shunts between the inputs of current-sense amplifiers and monitors
fn sensed(cx: &Ctx) -> Vec<Circuit> {
    let all = shunts(cx, SHUNT_OHMS_MAX);
    sense_amps(cx)
        .iter()
        .filter_map(|amp| {
            Some(Circuit {
                role: Role::Shunt,
                reader: amp.part,
                resistors: across(cx, amp, &all)?,
                assumed: None,
            })
        })
        .collect()
}

/// The shunts between the two inputs of an amplifier, filter resistors before the inputs passed
fn across(cx: &Ctx, amp: &SenseAmp, all: &[(PartId, NetId, NetId)]) -> Option<Vec<PartId>> {
    let filter = |edge: &Edge| match edge.element {
        Element::Resistor(Some(ohms)) if ohms > 0.0 && ohms < SHUNT_OHMS_MAX => None,
        _ => series_ohms(edge),
    };
    let side = |pin: PinId| {
        let net = connected(cx, Some(pin))?;
        Some(joined(cx, net, FILTER_OHMS_MAX, false, &filter))
    };
    let (pos, neg) = (side(amp.pos)?, side(amp.neg)?);
    let joins = |a: &NetId, c: &NetId| pos.contains_key(a) && neg.contains_key(c);
    Some(
        all.iter()
            .filter(|(_, a, c)| joins(a, c) || joins(c, a))
            .map(|(part, ..)| *part)
            .collect(),
    )
}

/// The resistors at the inverting input of each op-amp that an ADC reads, when one of them feeds back from its output.
/// A single resistor there makes a follower, whose gain is 1 at any value.
fn gains(cx: &Ctx) -> Vec<Circuit> {
    let b = cx.board();
    units(cx, PartClass::Opamp)
        .into_iter()
        .filter_map(|unit| {
            let (input, output) = (connected(cx, unit.inn)?, connected(cx, unit.out)?);
            let fed_back = !between(cx, output, input, &|c| c.is_resistor()).is_empty();
            if cx.power().is_power_net(input) || !fed_back || adc_inputs(cx, output).is_empty() {
                return None;
            }
            let resistors: BTreeSet<PartId> = net_pins(b, input)
                .map(|p| b.pin(p).part)
                .filter(|p| {
                    cx.fitted(*p)
                        && cx.classes().get(*p).is_resistor()
                        && b.part(*p).pins.len() == 2
                })
                .collect();
            (resistors.len() > 1).then(|| Circuit {
                role: Role::Gain,
                reader: unit.part,
                resistors: resistors.into_iter().collect(),
                assumed: None,
            })
        })
        .collect()
}

/// What a part states of its tolerance
pub(super) enum Tolerance {
    /// In percent, and where it is written
    Percent(f64, Provenance),
    /// By a part number whose tolerance no data gives
    InPartNumber,
    Nothing,
}

/// The tolerance of a part: its `Tolerance` field, its value (`10k 1%`), or the widest of its part numbers in the
/// parts snapshot
pub(super) fn tolerance(cx: &Ctx, part: PartId) -> Tolerance {
    let field = component::field(cx, part, "Tolerance")
        .and_then(|s| Some(Tolerance::Percent(percent(&s.text)?, s.source)));
    if let Some(stated) = field {
        return stated;
    }
    let value = cx.values().get(part);
    if let (Some(t), Some(source)) = (value.tolerance, &value.source) {
        return Tolerance::Percent(t, source.clone());
    }
    let widest = component::candidates(cx, part)
        .iter()
        .filter_map(|c| Some((c.tolerance_pct(value.value)?, c.source("tolerance"))))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match widest {
        Some((t, source)) => Tolerance::Percent(t, source),
        None if mpns(cx.view(), part).is_empty() => Tolerance::Nothing,
        None => Tolerance::InPartNumber,
    }
}

/// `R1 and R2`, or the first [`LISTED_MAX`] and `38 more`: parts as `name` writes them, in natural order
pub(super) fn listed(
    cx: &Ctx,
    parts: impl IntoIterator<Item = PartId>,
    name: impl Fn(PartId) -> String,
) -> String {
    let b = cx.board();
    let mut parts: Vec<PartId> = parts.into_iter().collect();
    parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
    let mut names: Vec<String> = parts.iter().take(LISTED_MAX).map(|p| name(*p)).collect();
    if parts.len() > LISTED_MAX {
        names.push(format!("{} more", parts.len() - LISTED_MAX));
    }
    and_list(&names)
}
