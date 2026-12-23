//! `PIN-1` No reverse polarity protection on a power input

use super::power_input::{PowerInput, carries, loads, power_inputs};
use super::{designators, pin_list};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind};
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Pin1;

static META: CheckMeta = CheckMeta {
    id: "PIN-1",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pin1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each power input on a connector or battery that can be wired or put in the wrong way round, followed the way a
    /// reversed supply would drive current: a supply pin reached with no diode or transistor that blocks, and no diode
    /// to ground that blows a fuse, is a finding
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        power_inputs(cx)
            .iter()
            .filter(|i| reversible(cx, i.port.part) && grounded(cx, i) && !return_switched(cx, i))
            .filter_map(|i| unprotected(cx, i))
            .collect()
    }
}

/// The largest resistor in a return that is a shunt and not a load or a pull-down, Ω
const RETURN_OHMS_MAX: f64 = 1.0;

/// Whether a part can be connected the wrong way round; a connector whose contacts a standard places cannot
fn reversible(cx: &Ctx, part: PartId) -> bool {
    !matches!(
        cx.classes().get(part),
        PartClass::Connector {
            kind: Some(
                ConnectorKind::UsbA
                    | ConnectorKind::UsbB
                    | ConnectorKind::UsbMicro
                    | ConnectorKind::UsbC
                    | ConnectorKind::Hdmi
                    | ConnectorKind::MicroHdmi
                    | ConnectorKind::Rj45
                    | ConnectorKind::Card
                    | ConnectorKind::Fpc
                    | ConnectorKind::Coax
            )
        }
    )
}

/// The nets of the pins of an input's part
fn part_nets(cx: &Ctx, input: &PowerInput) -> BTreeSet<NetId> {
    erc_analysis::graph::part_nets(cx.board(), input.port.part)
}

/// Whether the current of a reversed supply gets from the part's return to a ground: a pin on one, or a shunt, a
/// fuse, a ferrite or a MOSFET whose body diode lets it through in between. A return that ends elsewhere is not
/// judged here.
fn grounded(cx: &Ctx, input: &PowerInput) -> bool {
    let mut open: Vec<NetId> = part_nets(cx, input)
        .into_iter()
        .filter(|n| !input.reached.contains_key(n))
        .collect();
    let mut seen: BTreeSet<NetId> = open.iter().copied().collect();
    while let Some(net) = open.pop() {
        if cx.power().is_ground(net) {
            return true;
        }
        for e in cx.conduction().edges_at(net) {
            let far = e.far(net);
            let passes = match e.element {
                Element::Resistor(ohms) => ohms.is_some_and(|o| o <= RETURN_OHMS_MAX),
                Element::Fuse | Element::Ferrite | Element::Inductor | Element::Short => true,
                Element::BodyDiode => e.a == net,
                _ => false,
            };
            // A part from the return to the supply is a load or a clamp, not the return
            if passes && !input.reached.contains_key(&far) && seen.insert(far) {
                open.push(far);
            }
        }
    }
    false
}

/// Whether the body diode of a transistor lets current from `from` to `to`
fn body_diode(cx: &Ctx, transistor: PartId, from: NetId, to: NetId) -> bool {
    cx.conduction().edges_at(from).any(|e| {
        e.part == transistor && e.element == Element::BodyDiode && (e.a, e.b) == (from, to)
    })
}

/// Whether a transistor between a pin of the part and a ground is held on by the input itself: an N-channel MOSFET
/// in the return, off when the supply is reversed. One whose body diode points to the ground blocks nothing.
fn return_switched(cx: &Ctx, input: &PowerInput) -> bool {
    let graph = cx.conduction();
    let held_by_input = |gate: NetId| {
        input.reached.contains_key(&gate)
            || graph.edges_at(gate).any(|e| {
                matches!(e.element, Element::Resistor(_))
                    && input.reached.contains_key(&e.far(gate))
            })
    };
    part_nets(cx, input)
        .into_iter()
        .filter(|n| !cx.power().is_ground(*n))
        .any(|net| {
            graph.edges_at(net).any(|e| match e.element {
                Element::Transistor {
                    control: Some(gate),
                } => {
                    let ground = e.far(net);
                    cx.power().is_ground(ground)
                        && held_by_input(gate)
                        && !body_diode(cx, e.part, net, ground)
                }
                _ => false,
            })
        })
}

/// Whether a link seen from the connector's side at `near` lets the current of a reversed supply through. A MOSFET
/// does when its body diode points to the connector; any other transistor and a diode count as blocking.
fn passes_reversed(cx: &Ctx, l: &Link, near: NetId, far: NetId) -> bool {
    match l.kind {
        LinkKind::Diode => false,
        LinkKind::Transistor => body_diode(cx, l.part, far, near),
        _ => carries(l),
    }
}

/// The nets a reversed supply on `from` gets to, each with the parts on the way
fn reversed_reach(cx: &Ctx, from: NetId) -> BTreeMap<NetId, Vec<PartId>> {
    let mut seen = BTreeMap::from([(from, Vec::new())]);
    let mut queue = VecDeque::from([(from, Vec::new())]);
    while let Some((net, path)) = queue.pop_front() {
        for l in cx.feeds().links_at(net) {
            let far = if l.a == net { l.b } else { l.a };
            if seen.contains_key(&far) || !passes_reversed(cx, l, net, far) {
                continue;
            }
            let mut on: Vec<PartId> = path.clone();
            on.push(l.part);
            seen.insert(far, on.clone());
            queue.push_back((far, on));
        }
    }
    seen
}

/// The fuses a reversed supply opens: a diode from ground to a net behind them shorts it
fn opened_fuses(cx: &Ctx, reached: &BTreeMap<NetId, Vec<PartId>>) -> BTreeSet<PartId> {
    let shorted = |net: NetId| {
        cx.conduction().edges_at(net).any(|e| {
            matches!(e.element, Element::Diode | Element::Zener)
                && e.b == net
                && cx.power().is_ground(e.a)
        })
    };
    reached
        .iter()
        .filter(|(net, _)| shorted(**net))
        .flat_map(|(_, path)| path.iter().copied())
        .filter(|p| cx.classes().get(*p).is_fuse())
        .collect()
}

/// Whether a part drives the gate of a MOSFET whose body diode blocks a reversed supply on `net`: the controller of an
/// ideal diode, made to stand the reversed supply itself
fn drives_blocking_gate(cx: &Ctx, part: PartId, net: NetId) -> bool {
    if matches!(
        cx.classes().get(part),
        PartClass::Mcu | PartClass::Soc | PartClass::Fpga
    ) {
        return false;
    }
    let nets = erc_analysis::graph::part_nets(cx.board(), part);
    cx.conduction().edges_at(net).any(|e| match e.element {
        Element::Transistor {
            control: Some(gate),
        } => e.part != part && nets.contains(&gate) && body_diode(cx, e.part, net, e.far(net)),
        _ => false,
    })
}

fn unprotected(cx: &Ctx, input: &PowerInput) -> Option<Finding> {
    let b = cx.board();
    let port = &input.port;
    let reached = reversed_reach(cx, port.net);
    let opened = opened_fuses(cx, &reached);
    // A load switch or eFuse may block reverse voltage; the part data does not say
    let exposed = |net: NetId| -> Vec<PinId> {
        loads(cx, net)
            .into_iter()
            .filter(|p| {
                let part = b.pin(*p).part;
                cx.classes().get(part) != PartClass::LoadSwitch
                    && !drives_blocking_gate(cx, part, net)
            })
            .collect()
    };
    let hit: Vec<(PinId, &Vec<PartId>)> = reached
        .iter()
        .filter(|(_, path)| !path.iter().any(|p| opened.contains(p)))
        .flat_map(|(net, path)| exposed(*net).into_iter().map(move |p| (p, path)))
        .collect();
    if hit.is_empty() {
        return None;
    }
    let parts: BTreeSet<PartId> = hit.iter().map(|(p, _)| b.pin(*p).part).collect();
    let between: BTreeSet<PartId> = hit
        .iter()
        .flat_map(|(_, path)| path.iter().copied())
        .collect();
    let path = if between.is_empty() {
        String::new()
    } else {
        format!(" through {}", designators(cx, between.iter().copied()))
    };
    Some(
        cx.finding(&META)
            .pins(port.pins.iter().copied())
            .net(port.net)
            .related_parts(between)
            .related_parts(parts.iter().copied())
            .message(format!(
                "power comes in on {} ({}) and reaches {}{path} with nothing that blocks a reversed supply",
                pin_list(cx, &port.pins),
                b.net(port.net).name,
                designators(cx, parts),
            ))
            .fix("a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking")
            .build(),
    )
}

inventory::submit!(Registered(&Pin1));

#[cfg(test)]
mod tests {
    #[test]
    fn reversible_inputs() {
        // J1 straight to U1, J2 behind a fuse only, J3 through a PMOS drawn the wrong way round, BT1. Right: J4 (a
        // diode), J5 (a PMOS), J6 (a diode to ground behind the fuse), J7 (an NMOS in the return), J8 (USB), J9 (an
        // output). J20's U21 sits in front of the fuse that D20 opens, J21's return NMOS is the wrong way round and
        // J22's return goes through a shunt. J23 is right: U24 drives the NMOS as an ideal diode.
        let found = crate::testing::fingerprints(&super::Pin1, "pin-1_reversed_inputs");
        assert_eq!(
            found,
            [
                "PIN-1:net +12V_A|pin J1.1",
                "PIN-1:net +12V_B|pin J2.1",
                "PIN-1:net +12V_C|pin J3.1",
                "PIN-1:net +12V_K|pin J20.1",
                "PIN-1:net +12V_M|pin J21.1",
                "PIN-1:net +12V_N|pin J22.1",
                "PIN-1:net +VBAT|pin BT1.1",
            ],
            "{found:?}"
        );
    }
}
