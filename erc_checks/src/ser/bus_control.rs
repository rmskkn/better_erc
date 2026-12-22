//! What sets the level of a transceiver's control pin: a rail, a controller's output, something else, or nothing.

use super::bus_transceiver::wired;
use crate::Ctx;
use erc_analysis::conduction::{Edge, Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_model::part_data::ResetState;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance};

/// What a control pin's net leads to
#[derive(Default)]
pub(super) struct Wiring {
    /// The pin sits at a ground, or DC paths over parts lead to one
    pub to_ground: bool,
    /// The same for a rail
    pub to_rail: bool,
    /// A rail or ground is behind a switch, a transistor or an open jumper
    pub switched: bool,
    /// The pins of MCUs, SoCs and FPGAs that can set the net
    pub controllers: Vec<PinId>,
    /// Something else may set it: a connector, a gate's output, a transistor, a diode
    pub others: bool,
}

/// The wiring of a control pin; the default for one that is on no net or alone on it
pub(super) fn wiring(cx: &Ctx, pin: PinId) -> Wiring {
    let b = cx.board();
    let own = b.pin(pin).part;
    let mut out = Wiring::default();
    let Some(net) = b.pin(pin).net else {
        return out;
    };
    let power = cx.power();
    if power.is_power_net(net) {
        out.to_ground = power.is_ground(net);
        out.to_rail = !out.to_ground;
        return out;
    }
    let ends = |mode: Mode| -> Vec<NetId> {
        cx.conduction()
            .reach(power, net, mode, Limits::default())
            .into_iter()
            .map(|path| path.end)
            .filter(|n| power.is_power_net(*n))
            .collect()
    };
    let steady = ends(Mode::Dc);
    out.to_ground = steady.iter().any(|n| power.is_ground(*n));
    out.to_rail = steady.iter().any(|n| !power.is_ground(*n));
    out.switched = !ends(Mode::Logic).is_empty();
    for wire in wired(cx, net, f64::INFINITY) {
        out.others |= cx.conduction().edges_at(wire).any(|e| leads_on(cx, e));
        for other in net_pins(b, wire) {
            let part = b.pin(other).part;
            if part == own || !cx.fitted(part) {
                continue;
            }
            if cx.classes().get(part).is_programmable() {
                out.controllers.push(other);
            } else if is_passive(cx, part) {
                out.others |= !followed(cx, part, wire);
            } else if cx.pins().drive(other) != Some(Drive::Input) {
                out.others = true;
            }
        }
    }
    out.controllers.sort();
    out
}

/// Whether a channel may bring a level that the wiring does not follow: a switch, a transistor, a buffer, a diode, a
/// jumper, a resistor whose value does not read
fn leads_on(cx: &Ctx, edge: &Edge) -> bool {
    match edge.element {
        Element::Resistor(ohms) => ohms.is_none(),
        Element::Short => cx.classes().get(edge.part) == PartClass::Jumper,
        Element::Inductor
        | Element::Ferrite
        | Element::Fuse
        | Element::Capacitor(_)
        | Element::Clamp
        | Element::Coupled => false,
        _ => true,
    }
}

/// A part that sets no level by itself; where it leads is told by its channels
fn is_passive(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_resistor()
        || class.is_thermistor()
        || class.is_capacitor()
        || class.is_dc_tie()
        || class.is_fuse()
        || class.is_diode()
        || matches!(class, PartClass::Inductor | PartClass::TestPoint)
}

/// Whether the conduction graph has the channels of a passive part at `net`; a test point has none to follow
fn followed(cx: &Ctx, part: PartId, net: NetId) -> bool {
    cx.classes().get(part) == PartClass::TestPoint
        || cx.conduction().edges_at(net).any(|e| e.part == part)
}

/// The state of the controllers' pins until firmware sets them: `None` when one of them holds a level by itself.
/// Without data on a pin it is taken for an input without a pull, which most controllers have.
pub(super) fn floats_in_reset(cx: &Ctx, controllers: &[PinId]) -> Option<(String, Provenance)> {
    let states: Vec<&Fact<ResetState>> = controllers
        .iter()
        .filter_map(|p| cx.pins().get(*p)?.reset.as_ref())
        .collect();
    if states
        .iter()
        .any(|s| !matches!(s.value, ResetState::HighZ | ResetState::Analog))
    {
        return None;
    }
    let value = "an input without a pull".to_owned();
    match states.first() {
        Some(state) if states.len() == controllers.len() => Some((value, state.source.clone())),
        _ => Some((
            value,
            Provenance::Assumed {
                rule: "a controller's pin floats from reset until firmware sets it".to_owned(),
            },
        )),
    }
}
