//! Paths that `ANA-9`, `ANA-14`, `ANA-15` and `ANA-17` share: the nets that small series parts join, the channels of
//! current-sense amplifiers, and the ADC inputs a signal reaches with the reference each measures against

use super::connected;
use crate::Ctx;
use erc_analysis::analog::{AmpPin, amp_pin, sense_pin};
use erc_analysis::conduction::{Edge, Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The most parts between a signal and the ADC input that reads it
const ADC_PATH_PARTS_MAX: usize = 3;

/// The pins an MCU's ADC takes its reference from, the first that the part has
const MCU_REFERENCES: [&str; 3] = ["VREF+", "ADC_AVDD", "VDDA"];

/// The DC resistance of a series part: a resistor's value, 0 for a winding, a ferrite, a fuse or a short
pub(super) fn series_ohms(edge: &Edge) -> Option<f64> {
    match edge.element {
        Element::Resistor(ohms) => ohms,
        Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => Some(0.0),
        _ => None,
    }
}

/// The nets `start` reaches over at most `ohms_max`, itself included, each with the least resistance on the way. `ohms`
/// gives the resistance of a part and `None` for one that is not passed. A ground ends the way, and so does a rail
/// unless `past_rails`.
pub(super) fn joined(
    cx: &Ctx,
    start: NetId,
    ohms_max: f64,
    past_rails: bool,
    ohms: &dyn Fn(&Edge) -> Option<f64>,
) -> BTreeMap<NetId, f64> {
    let power = cx.power();
    let mut found = BTreeMap::from([(start, 0.0)]);
    let mut queue = VecDeque::from([start]);
    while let Some(net) = queue.pop_front() {
        if power.is_ground(net) || (power.is_rail(net) && !past_rails) {
            continue;
        }
        let so_far = found[&net];
        for edge in cx.conduction().edges_at(net) {
            let Some(total) = ohms(edge).map(|r| so_far + r).filter(|t| *t <= ohms_max) else {
                continue;
            };
            let far = edge.far(net);
            if found.get(&far).is_none_or(|known| total < *known) {
                found.insert(far, total);
                queue.push_back(far);
            }
        }
    }
    found
}

/// The nominal voltage of a net, or of the nearest rail over at most `ohms_max`
pub(super) fn level(cx: &Ctx, net: NetId, ohms_max: f64) -> Option<f64> {
    if cx.power().is_ground(net) {
        return Some(0.0);
    }
    joined(cx, net, ohms_max, false, &series_ohms)
        .into_iter()
        .filter_map(|(n, ohms)| Some((ohms, cx.power_tree().volts(n)?)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, volts)| volts)
}

/// One channel of a current-sense amplifier
pub(super) struct SenseAmp {
    pub part: PartId,
    pub pos: PinId,
    pub neg: PinId,
    /// None on a part that reports over a bus
    pub out: Option<PinId>,
    /// The pins that set the output at no current
    pub references: Vec<PinId>,
}

/// The pins of a channel found so far
#[derive(Default)]
struct Channel {
    pos: Option<PinId>,
    neg: Option<PinId>,
    out: Option<PinId>,
}

/// The current-sense amplifiers and monitors: the fitted ICs with a pair of sense inputs. Regulators, chargers and load
/// switches have a class of their own and are left out.
pub(super) fn sense_amps(cx: &Ctx) -> Vec<SenseAmp> {
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().is(*p, PartClass::Ic))
        .flat_map(|p| channels(cx, p))
        .collect()
}

fn channels(cx: &Ctx, part: PartId) -> Vec<SenseAmp> {
    let b = cx.board();
    let mut found: BTreeMap<(u32, String), Channel> = BTreeMap::new();
    for pin in &b.part(part).pins {
        let p = b.pin(*pin);
        let etype = p.etype.get().copied();
        let named = sense_pin(&p.name, etype)
            .map(|(positive, channel)| {
                let role = if positive { AmpPin::InP } else { AmpPin::InN };
                (role, channel)
            })
            .or_else(|| amp_pin(&p.name, etype));
        let Some((role, name)) = named else {
            continue;
        };
        if role != AmpPin::Out && cx.pins().what(*pin) != Some(PinUse::Sense) {
            continue;
        }
        let channel = found.entry((p.unit, name)).or_default();
        let slot = match role {
            AmpPin::InP => &mut channel.pos,
            AmpPin::InN => &mut channel.neg,
            AmpPin::Out => &mut channel.out,
        };
        slot.get_or_insert(*pin);
    }
    let references: Vec<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Reference)
        .collect();
    found
        .into_iter()
        .filter_map(|((_, name), channel)| {
            // `REF1` of channel 1; on a part of one channel every reference counts
            let own: Vec<PinId> = references
                .iter()
                .copied()
                .filter(|p| !name.is_empty() && b.pin(*p).name.ends_with(&name))
                .collect();
            Some(SenseAmp {
                part,
                pos: channel.pos?,
                neg: channel.neg?,
                out: channel.out,
                references: if own.is_empty() {
                    references.clone()
                } else {
                    own
                },
            })
        })
        .collect()
}

/// An ADC input and what it measures against
#[derive(Clone, Copy)]
pub(super) struct AdcInput {
    pub pin: PinId,
    /// The pin the ADC takes its reference from
    pub reference: PinId,
    pub reference_net: NetId,
}

/// The ADC inputs that read `net`, directly or through series parts and analog switches
pub(super) fn adc_inputs(cx: &Ctx, net: NetId) -> Vec<AdcInput> {
    let b = cx.board();
    let power = cx.power();
    let graph = cx.conduction();
    let limits = Limits {
        parts_max: ADC_PATH_PARTS_MAX,
        ..Limits::default()
    };
    let mut nets = BTreeSet::from([net]);
    for path in graph.reach(power, net, Mode::Logic, limits) {
        let passive = path.edges.iter().all(|i| {
            let edge = &graph.edges[*i];
            edge.element == Element::PassGate || series_ohms(edge).is_some()
        });
        if passive && !power.is_power_net(path.end) {
            nets.insert(path.end);
        }
    }
    nets.into_iter()
        .flat_map(|n| net_pins(b, n))
        .filter_map(|pin| adc_input(cx, pin))
        .collect()
}

/// The pin as an ADC input: an MCU's by the vendor's pin data, another IC's by its use beside one reference
fn adc_input(cx: &Ctx, pin: PinId) -> Option<AdcInput> {
    let b = cx.board();
    let part = b.pin(pin).part;
    if !cx.fitted(part) {
        return None;
    }
    let (reference, reference_net) = match cx.classes().get(part) {
        PartClass::Mcu | PartClass::Soc => {
            let can = cx.mcu_pins().pins.get(&pin)?;
            let converts = can
                .signals
                .iter()
                .any(|s| s.peripheral.starts_with("ADC") && s.signal.starts_with("IN"));
            if !converts {
                return None;
            }
            let reference = MCU_REFERENCES.iter().find_map(|name| {
                named_pins(cx.view(), part, &[(*name).to_owned()])
                    .first()
                    .copied()
            })?;
            (reference, connected(cx, Some(reference))?)
        }
        PartClass::Ic if cx.pins().what(pin) == Some(PinUse::AnalogInput) => {
            // The low side of a differential reference is on ground
            let by_net: BTreeMap<NetId, PinId> = cx
                .pins()
                .of_part(cx.view(), part, |u| u == PinUse::Reference)
                .filter_map(|p| Some((connected(cx, Some(p))?, p)))
                .filter(|(n, _)| !cx.power().is_ground(*n))
                .collect();
            let mut by_net = by_net.into_iter();
            let (Some((net, reference)), None) = (by_net.next(), by_net.next()) else {
                return None;
            };
            (reference, net)
        }
        _ => return None,
    };
    Some(AdcInput {
        pin,
        reference,
        reference_net,
    })
}
