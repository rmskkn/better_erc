//! `DRV-15` Half bridge driven by one signal and its inverter with no dead time

use super::drv_gate::{Fet, NETS_MAX, fet};
use super::logic_drivers;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_model::class::{BjtPolarity, Channel};
use erc_model::{EcadPinType, NetId, NetKind, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Drv15;

static META: CheckMeta = CheckMeta {
    id: "DRV-15",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Most stages followed back from a gate
const STAGES_MAX: usize = 4;

/// Nets joined through resistors on the way back from a gate, up to the next inverter
struct Stage {
    nets: BTreeSet<NetId>,
    /// Whether they are at the opposite level of the gate
    inverted: bool,
    /// The inverter between them and the gate's side
    by: Option<PartId>,
    /// A capacitor or a diode on them may make the dead time
    delayed: bool,
}

/// One signal that switches both transistors of a half bridge in turn
struct Common {
    signal: NetId,
    inverters: BTreeSet<PartId>,
}

impl Check for Drv15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nodes with a MOSFET to a rail and one to ground, their gates followed back through resistors, NOT gates and
    /// transistor inverters to one signal: those whose two MOSFETs conduct at opposite levels of it, with an inverter
    /// on the way and no capacitor or diode that could delay an edge
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut nodes = BTreeSet::new();
        half_bridges(cx)
            .into_iter()
            .filter_map(|(high, low)| {
                let node = low.drain;
                let common = common(cx, &high, &low)?;
                if !nodes.insert(node) {
                    return None;
                }
                let rail = if high.channel == Channel::P {
                    high.source
                } else {
                    high.drain
                };
                let names = |net: NetId| &b.net(net).name;
                Some(
                    cx.finding(&META)
                        .parts([high.part, low.part])
                        .net(node)
                        .related_parts(common.inverters.iter().copied())
                        .related_nets([common.signal, rail, low.source, high.gate, low.gate])
                        .message(format!(
                            "{} and {} switch {} in turn, both from {} with {} in between and no dead time: at each edge both conduct, a short from {} to {}",
                            b.part(high.part).designator,
                            b.part(low.part).designator,
                            names(node),
                            names(common.signal),
                            designators(cx, common.inverters.iter().copied()),
                            names(rail),
                            names(low.source),
                        ))
                        .fix("a half-bridge driver with dead time, or two complementary timer outputs with dead time")
                        .build(),
                )
            })
            .collect()
    }
}

/// Pairs of a MOSFET from a rail and one to ground on the same node
fn half_bridges(cx: &Ctx) -> Vec<(Fet, Fet)> {
    let power = cx.power();
    let mut out = Vec::new();
    for low in cx.conduction().edges.iter().filter_map(|e| fet(cx, e)) {
        let node = low.drain;
        if low.channel != Channel::N || !power.is_ground(low.source) || power.is_ground(node) {
            continue;
        }
        let high = cx
            .conduction()
            .edges_at(node)
            .filter_map(|e| fet(cx, e))
            .find(|high| match high.channel {
                Channel::N => high.source == node && power.is_rail(high.drain),
                Channel::P => high.drain == node && power.is_rail(high.source),
            });
        if let Some(high) = high {
            out.push((high, low));
        }
    }
    out
}

/// The signal both gates follow, when it turns one MOSFET on as it turns the other off, through an inverter and
/// without a delay
fn common(cx: &Ctx, high: &Fet, low: &Fet) -> Option<Common> {
    let bridge = [high.part, low.part];
    let (of_high, of_low) = (
        trace(cx, high.gate, &bridge)?,
        trace(cx, low.gate, &bridge)?,
    );
    let (i, j) = (0..of_high.len())
        .flat_map(|i| (0..of_low.len()).map(move |j| (i, j)))
        .filter(|(i, j)| !of_high[*i].nets.is_disjoint(&of_low[*j].nets))
        .min_by_key(|(i, j)| i + j)?;
    let way = || of_high[..=i].iter().chain(&of_low[..=j]);
    let inverters: BTreeSet<PartId> = way().filter_map(|s| s.by).collect();
    let on_when_high = |fet: &Fet, stage: &Stage| (fet.channel == Channel::N) != stage.inverted;
    let in_turn = on_when_high(high, &of_high[i]) != on_when_high(low, &of_low[j]);
    if inverters.is_empty() || !in_turn || way().any(|s| s.delayed) {
        return None;
    }
    let shared: Vec<NetId> = of_high[i]
        .nets
        .intersection(&of_low[j].nets)
        .copied()
        .collect();
    let named = |net: &&NetId| cx.board().net(**net).kind == NetKind::Named;
    let signal = shared.iter().find(named).or(shared.first())?;
    Some(Common {
        signal: *signal,
        inverters,
    })
}

/// The stages from a gate back to the first net that no inverter drives. `None` for a gate on a rail or ground and
/// for a network that is too large.
fn trace(cx: &Ctx, gate: NetId, bridge: &[PartId]) -> Option<Vec<Stage>> {
    let mut stages = Vec::new();
    let mut at = gate;
    let mut by = None;
    while stages.len() < STAGES_MAX {
        let (nets, delayed) = joined(cx, at)?;
        let inverter = inverter(cx, &nets, bridge);
        stages.push(Stage {
            nets,
            inverted: stages.len() % 2 == 1,
            by,
            delayed,
        });
        let Some((part, input)) = inverter else {
            break;
        };
        if cx.power().is_power_net(input) {
            break;
        }
        by = Some(part);
        at = input;
    }
    Some(stages)
}

/// The nets joined to `net` through resistors, and whether a capacitor, a diode or an inductor is on them
fn joined(cx: &Ctx, net: NetId) -> Option<(BTreeSet<NetId>, bool)> {
    let power = cx.power();
    if power.is_power_net(net) {
        return None;
    }
    let mut nets = BTreeSet::from([net]);
    let mut open = vec![net];
    let mut delayed = false;
    while let Some(at) = open.pop() {
        for edge in cx.conduction().edges_at(at) {
            let far = edge.far(at);
            match edge.element {
                Element::Resistor(_) | Element::Short | Element::Ferrite => {
                    if !power.is_power_net(far) && nets.insert(far) {
                        open.push(far);
                    }
                }
                Element::Capacitor(_) | Element::Diode | Element::Inductor | Element::Coupled => {
                    delayed = true;
                }
                _ => {}
            }
        }
        if nets.len() > NETS_MAX {
            return None;
        }
    }
    Some((nets, delayed))
}

/// The one inverter that drives a set of joined nets, with the net of its input
fn inverter(cx: &Ctx, nets: &BTreeSet<NetId>, bridge: &[PartId]) -> Option<(PartId, NetId)> {
    let outputs: BTreeSet<PinId> = nets.iter().flat_map(|n| logic_drivers(cx, *n)).collect();
    let pulls: Vec<(NetId, &Edge)> = nets
        .iter()
        .flat_map(|net| cx.conduction().edges_at(*net).map(|e| (*net, e)))
        .filter(|(net, e)| {
            matches!(e.element, Element::Transistor { .. })
                && !bridge.contains(&e.part)
                && cx.power().is_ground(e.far(*net))
        })
        .collect();
    match (outputs.len(), &pulls[..]) {
        (1, []) => not_gate(cx, *outputs.first()?),
        (0, [(_, pull)]) => {
            let Element::Transistor {
                control: Some(control),
            } = pull.element
            else {
                return None;
            };
            let pulls_low = matches!(
                cx.classes().get(pull.part),
                PartClass::Mosfet {
                    channel: Some(Channel::N)
                } | PartClass::Bjt {
                    polarity: Some(BjtPolarity::Npn)
                }
            );
            let pulled_up = nets.iter().any(|net| {
                cx.conduction().edges_at(*net).any(|e| {
                    cx.power().is_rail(e.far(*net))
                        && (matches!(e.element, Element::Resistor(_)) || e.element == pull.element)
                })
            });
            (pulls_low && pulled_up).then_some((pull.part, control))
        }
        _ => None,
    }
}

/// The part and the input net of a NOT gate by its output: a unit of a logic part with one plain input and one output
/// that the symbol draws inverted
fn not_gate(cx: &Ctx, output: PinId) -> Option<(PartId, NetId)> {
    let b = cx.board();
    let out = b.pin(output);
    let part = b.part(out.part);
    if !matches!(cx.classes().get(out.part), PartClass::Logic { .. }) {
        return None;
    }
    let symbol = &b.symbols[part.symbol?.index()];
    let bubble = |pin: PinId| {
        let pin = b.pin(pin);
        symbol
            .pins
            .iter()
            .find(|d| d.number == pin.number && d.body_style <= 1)
            .is_some_and(|d| d.style.starts_with("inverted"))
    };
    let of_unit = |types: &[EcadPinType]| -> Vec<PinId> {
        part.pins
            .iter()
            .copied()
            .filter(|p| {
                let pin = b.pin(*p);
                pin.unit == out.unit && pin.etype.get().is_some_and(|t| types.contains(t))
            })
            .collect()
    };
    let inputs = of_unit(&[EcadPinType::Input]);
    let outputs = of_unit(&[
        EcadPinType::Output,
        EcadPinType::TriState,
        EcadPinType::OpenCollector,
    ]);
    let ([input], [_]) = (&inputs[..], &outputs[..]) else {
        return None;
    };
    if bubble(*input) || !bubble(output) {
        return None;
    }
    // On its own output it oscillates, alone on its net it has no signal
    let net = b.pin(*input).net?;
    (Some(net) != out.net && net_pins(b, net).count() > 1).then_some((out.part, net))
}

inventory::submit!(Registered(&Drv15));

#[cfg(test)]
mod tests {
    #[test]
    fn no_dead_time() {
        // Q1 and Q2 from one signal, the lower one through a NOT gate; Q3 and Q4 with a transistor inverter for the
        // upper gate and a NOT gate for the lower one. Right: two signals (Q5, Q6), a gate driver (Q7, Q8), a delay
        // of resistor, diode and capacitor at both gates (Q9, Q10)
        let found = crate::testing::fingerprints(&super::Drv15, "drv-15_no_dead_time");
        assert_eq!(
            found,
            [
                "DRV-15:net /NODE_1|part Q1|part Q2",
                "DRV-15:net /NODE_2|part Q3|part Q4",
            ],
            "{found:?}"
        );
    }
}
