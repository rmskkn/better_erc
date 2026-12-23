//! What drives the LED of an optocoupler, for `RATE-23`: an IC pin or the rails, through resistors.

use super::diode_source::{Channels, Toward, behind};
use crate::Ctx;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

/// One end of the LED's drive
pub(super) struct End {
    pub volts: f64,
    pub ohms: f64,
    pub resistors: BTreeSet<PartId>,
    /// The rails its voltage comes from
    pub rails: BTreeSet<NetId>,
    /// The IC pin that drives it
    pub pin: Option<PinId>,
}

/// The end of the LED at `net` with its drive on: a pin at its supply or at 0 V, else the rails with the transistors
/// in the way on. `None` when a connector or several pins may drive it, or something has no known value.
pub(super) fn end(cx: &Ctx, led: &Edge, net: NetId, toward: Toward) -> Option<End> {
    let nets = drive_nets(cx, net, led.far(net));
    match pins_on(cx, led.part, &nets)?[..] {
        [] => {
            let behind = behind(cx, led, net, toward, Channels::Conducting)?;
            Some(End {
                volts: behind.volts,
                ohms: behind.ohms,
                resistors: behind.resistors,
                rails: behind.rails,
                pin: None,
            })
        }
        [pin] => at_pin(cx, net, led.far(net), pin, toward),
        _ => None,
    }
}

/// What a resistor or a part without a voltage drop adds to the way
fn series_ohms(edge: &Edge) -> Option<f64> {
    match edge.element {
        Element::Resistor(ohms) => ohms,
        Element::Short | Element::Ferrite | Element::Fuse => Some(0.0),
        _ => None,
    }
}

/// The nets the drive comes over: those behind resistors, up to the rails, not over the LED's other end
fn drive_nets(cx: &Ctx, start: NetId, other: NetId) -> BTreeSet<NetId> {
    let mut nets = BTreeSet::new();
    let mut open = vec![start];
    while let Some(net) = open.pop() {
        if net == other || cx.power().is_power_net(net) || !nets.insert(net) {
            continue;
        }
        let passed = |e: &&Edge| {
            matches!(
                e.element,
                Element::Resistor(_) | Element::Short | Element::Ferrite | Element::Fuse
            )
        };
        open.extend(
            cx.conduction()
                .edges_at(net)
                .filter(passed)
                .map(|e| e.far(net)),
        );
    }
    nets
}

/// The IC pins that can drive the nets; `None` when a connector or a pin of unknown function sits there
fn pins_on(cx: &Ctx, own: PartId, nets: &BTreeSet<NetId>) -> Option<Vec<PinId>> {
    let b = cx.board();
    let mut pins = Vec::new();
    for pin in nets.iter().flat_map(|n| net_pins(b, *n)) {
        let part = b.pin(pin).part;
        if part == own || !cx.fitted(part) {
            continue;
        }
        let class = cx.classes().get(part);
        if class.is_connector() {
            return None;
        }
        if class.is_ic() {
            match cx.pins().drive(pin)? {
                Drive::Input => {}
                _ => pins.push(pin),
            }
        }
    }
    Some(pins)
}

fn at_pin(cx: &Ctx, start: NetId, other: NetId, pin: PinId, toward: Toward) -> Option<End> {
    let model = cx.pins().get(pin)?;
    let drive = model.drive.as_ref()?.value;
    let (volts, rails) = match (toward, drive) {
        (Toward::High, Drive::OpenDrain) | (Toward::Low, Drive::OpenSource) => return None,
        (Toward::Low, _) => (0.0, BTreeSet::new()),
        (Toward::High, _) => {
            let supply = model.supply.as_ref()?.value;
            let volts = cx.power_tree().volts_max(supply)?;
            (volts, BTreeSet::from([supply]))
        }
    };
    let mut out = End {
        volts,
        ohms: 0.0,
        resistors: BTreeSet::new(),
        rails,
        pin: Some(pin),
    };
    let goal = cx.board().pin(pin).net?;
    let mut net = start;
    let mut seen = BTreeSet::from([start, other]);
    while net != goal {
        // A branch on the way divides the current
        let ways: Vec<(&Edge, f64)> = cx
            .conduction()
            .edges_at(net)
            .filter(|e| !seen.contains(&e.far(net)))
            .filter_map(|e| Some((e, series_ohms(e)?)))
            .collect();
        let [(edge, ohms)] = ways[..] else {
            return None;
        };
        out.ohms += ohms;
        if ohms > 0.0 {
            out.resistors.insert(edge.part);
        }
        net = edge.far(net);
        seen.insert(net);
    }
    Some(out)
}
