//! `DRV-11` MOSFET body diode conducting in the off state

use super::logic_drivers;
use crate::meta::*;
use crate::short::short_9::forward_biased;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::{MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Drv11;

static META: CheckMeta = CheckMeta {
    id: "DRV-11",
    category: "DRV",
    severity: Severity::Error,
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
        name: "feed_ohms",
        default: MAX_FEED_OHMS,
        unit: "ohm",
        doc: "the largest series resistor that still counts as a supply path",
        choices: &[],
    }],
};

impl Check for Drv11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MOSFETs that logic or a button switches, whose body diode passes the current they are to switch: from a
    /// supplied rail to a net nothing else supplies, or from a load to ground. One whose diode shorts two rails of
    /// known voltage is `SHORT-9`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for diode in &cx.conduction().edges {
            if diode.element != Element::BodyDiode || forward_biased(cx, diode).is_some() {
                continue;
            }
            let to_ground = cx.power().is_ground(diode.b);
            let conducts = if to_ground {
                sinks_a_load(cx, diode)
            } else {
                feeds_a_load(cx, diode)
            };
            if !conducts {
                continue;
            }
            if let Some(driver) = gate_of(cx, diode).and_then(|gate| switched_by(cx, gate)) {
                out.push(finding(cx, diode, to_ground, driver));
            }
        }
        out
    }
}

/// The gate net of the transistor a body diode belongs to
fn gate_of(cx: &Ctx, diode: &Edge) -> Option<NetId> {
    cx.conduction()
        .edges_at(diode.a)
        .find_map(|e| match e.element {
            Element::Transistor { control }
                if e.part == diode.part && e.far(diode.a) == diode.b =>
            {
                control
            }
            _ => None,
        })
}

/// Whether the diode takes a load's current to ground. A rail at its anode may be a negative one; a second body
/// diode that starts there makes a back-to-back pair.
fn sinks_a_load(cx: &Ctx, diode: &Edge) -> bool {
    !cx.power().is_power_net(diode.a)
        && !cx.conduction().edges_at(diode.a).any(|e| {
            e.element == Element::BodyDiode && e.a == diode.a && !cx.power().is_ground(e.b)
        })
}

/// Whether the diode takes a rail that has a supply to a net that has no other one
fn feeds_a_load(cx: &Ctx, diode: &Edge) -> bool {
    if !cx.power().is_rail(diode.a) {
        return false;
    }
    let supply = joined(cx, diode.a);
    let load = joined(cx, diode.b);
    // A rail with only a connector may be the output of a switch the right way round, its input a rail whose source
    // the board does not show
    let outward = cx.power().is_rail(diode.b);
    supply.is_disjoint(&load)
        && supplied(cx, &supply, outward)
        && !load.iter().any(|n| may_be_fed(cx, *n, diode))
}

/// The nets joined to `start` by parts that carry a supply on: ferrites, fuses, inductors, shorts, small resistors
fn joined(cx: &Ctx, start: NetId) -> BTreeSet<NetId> {
    let ohms_max = cx.param(&META, "feed_ohms");
    let mut nets = BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(net) = queue.pop() {
        for edge in cx.conduction().edges_at(net) {
            let carries = match edge.element {
                Element::Ferrite | Element::Fuse | Element::Inductor | Element::Short => true,
                Element::Resistor(ohms) => ohms.is_some_and(|r| r <= ohms_max),
                _ => false,
            };
            let far = edge.far(net);
            if carries && !cx.power().is_ground(far) && nets.insert(far) {
                queue.push(far);
            }
        }
    }
    nets
}

/// Whether a source, with `on_board` one other than a connector, is on one of the nets or behind a diode into one
fn supplied(cx: &Ctx, nets: &BTreeSet<NetId>, on_board: bool) -> bool {
    let has_source = |n: NetId| {
        let sources = cx.feeds().sources_on(n);
        sources
            .iter()
            .any(|s| !on_board || s.kind != SourceKind::Connector)
    };
    nets.iter().any(|n| {
        has_source(*n)
            || cx
                .conduction()
                .edges_at(*n)
                .any(|e| e.element == Element::Diode && e.b == *n && has_source(e.a))
    })
}

/// Whether something besides the MOSFET of `diode` may supply a net: a source, a diode into it (another supply, or
/// the second MOSFET of a back-to-back pair), a switch, or an IC pin that is not known to only take power or a signal
fn may_be_fed(cx: &Ctx, net: NetId, diode: &Edge) -> bool {
    let power = cx.power();
    let by_part = cx.conduction().edges_at(net).any(|e| {
        let far = e.far(net);
        match e.element {
            Element::BodyDiode => e.b == net && far != diode.a && !power.is_ground(far),
            Element::Diode | Element::Zener => e.b == net && !power.is_ground(far),
            Element::Switch | Element::PassGate => !power.is_ground(far),
            _ => false,
        }
    });
    by_part
        || !cx.feeds().sources_on(net).is_empty()
        || net_pins(cx.board(), net).any(|pin| {
            let part = cx.board().pin(pin).part;
            cx.fitted(part) && may_drive(cx, part, pin)
        })
}

/// Whether a pin of an IC or of a part of no known class may put power on its net
fn may_drive(cx: &Ctx, part: PartId, pin: PinId) -> bool {
    let class = cx.classes().get(part);
    if !(class.is_ic() || class == PartClass::Unknown) {
        return false;
    }
    let takes = matches!(
        cx.pins().what(pin),
        Some(PinUse::Supply | PinUse::Sense | PinUse::Feedback | PinUse::AnalogInput)
    );
    let input = cx.pins().what(pin).is_some_and(PinUse::is_enable)
        || cx.pins().drive(pin) == Some(Drive::Input);
    !takes && !input
}

/// The pin that switches a gate: a logic output or a button, through resistors and through transistors that pull
/// the gate to a power net. `None` for a gate tied to a rail or ground (a reverse-polarity MOSFET, a level shifter)
/// and for one a controller of its own drives (an ideal diode).
fn switched_by(cx: &Ctx, gate: NetId) -> Option<PinId> {
    let power = cx.power();
    let mut seen = BTreeSet::from([gate]);
    let mut queue = vec![gate];
    while let Some(net) = queue.pop() {
        if power.is_power_net(net) {
            continue;
        }
        let logic = logic_drivers(cx, net).into_iter().find(|p| {
            let class = cx.classes().get(cx.board().pin(*p).part);
            class.is_programmable() || matches!(class, PartClass::Logic { .. })
        });
        if logic.is_some() {
            return logic;
        }
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            let next = match edge.element {
                Element::Resistor(_) | Element::Ferrite | Element::Short => Some(far),
                Element::Transistor { control } if power.is_power_net(far) => control,
                Element::Switch
                    if power.is_power_net(far) && cx.classes().get(edge.part).is_switch() =>
                {
                    return Some(edge.pin_at(net));
                }
                _ => None,
            };
            if let Some(next) = next
                && seen.insert(next)
            {
                queue.push(next);
            }
        }
    }
    None
}

fn finding(cx: &Ctx, diode: &Edge, to_ground: bool, driver: PinId) -> Finding {
    let b = cx.board();
    let (anode, cathode) = diode.pins;
    let q = &b.part(diode.part).designator;
    let (from, to) = (&b.net(diode.a).name, &b.net(diode.b).name);
    let effect = if to_ground {
        format!("the load on {from} stays on")
    } else {
        format!("{to} stays powered")
    };
    cx.finding(&META)
        .part(diode.part)
        .nets([diode.a, diode.b])
        .related_pins([driver])
        .message(format!(
            "the body diode of {q} conducts from {from} ({} pin) to {to} ({} pin) when {} turns {q} off: {effect}, a diode drop away",
            b.pin(anode).name,
            b.pin(cathode).name,
            pin_list(cx, &[driver]),
        ))
        .fix("swap source and drain, or put a second MOSFET back to back with it")
        .build()
}

inventory::submit!(Registered(&Drv11));

#[cfg(test)]
mod tests {
    #[test]
    fn body_diodes_past_the_switch() {
        // Right: Q5 (a high-side switch), Q6 (reverse polarity), Q7 (an ideal diode), Q8 (a level shifter), Q9 with
        // Q10 (back to back)
        let found = crate::testing::fingerprints(&super::Drv11, "drv-11_body_diodes");
        assert_eq!(
            found,
            [
                "DRV-11:net +3V3|net /VSENS|part Q4",
                "DRV-11:net +5V|net /VLOAD_A|part Q1",
                "DRV-11:net /LOAD_B|net GND|part Q3",
            ],
            "{found:?}"
        );
    }
}
