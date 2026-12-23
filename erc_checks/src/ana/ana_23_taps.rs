//! The current-sense resistors that an IC measures across, and where the lines to it leave their nets (`ANA-23`,
//! `PAS-32`)

use super::analog_path::{joined, series_ohms};
use crate::Ctx;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::pins::PinUse;
use erc_model::class::DiodeKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The most resistance between a shunt and the input that senses it, Ω
const FILTER_OHMS_MAX: f64 = 1_000.0;

/// A resistor below this passes the current of a supply on, Ω
const PASSING_OHMS_MAX: f64 = 1.0;

/// One end of a shunt and what senses it
pub(crate) struct SensedEnd {
    /// The shunt's own pin
    pub pin: PinId,
    pub net: NetId,
    /// The pins on the net that a sense line starts at: an input itself, or the filter resistor or net tie before it
    pub taps: BTreeSet<PinId>,
    /// The parts between the shunt and the input that the current flows through too
    pub in_path: BTreeSet<PartId>,
}

/// A shunt that an IC measures across
pub(crate) struct SensedShunt {
    pub part: PartId,
    pub ohms: f64,
    pub ends: [SensedEnd; 2],
    /// The parts that measure
    pub readers: BTreeSet<PartId>,
}

/// The shunts of the board that a part gives a reading of. A converter or load switch only limits its current by one.
pub(crate) fn sensed_shunts(cx: &Ctx) -> Vec<SensedShunt> {
    let mut seen = BTreeSet::new();
    cx.passive_roles()
        .with_role(PassiveRole::Shunt)
        .filter(|(part, _)| cx.board().part(*part).pins.len() == 2 && seen.insert(*part))
        .filter_map(|(part, fact)| {
            let pins = fact.value.pins;
            shunt(cx, part, [pins.0, pins.1], &fact.value.serves)
        })
        .collect()
}

/// Whether a pin's part gives a reading of the current, and does not just limit it
fn measures(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    cx.fitted(part) && class.is_ic() && !class.is_regulator() && class != PartClass::LoadSwitch
}

/// A way from an end of the shunt to an input: the first part on it, or the input itself
struct Way<'e> {
    first: PinId,
    edge: Option<&'e Edge>,
    readers: BTreeSet<PartId>,
}

fn shunt(cx: &Ctx, part: PartId, pins: [PinId; 2], serves: &[PinId]) -> Option<SensedShunt> {
    let b = cx.board();
    let ohms = cx.values().get(part).value.filter(|v| *v > 0.0)?;
    let nets = [b.pin(pins[0]).net?, b.pin(pins[1]).net?];
    if nets[0] == nets[1] {
        return None;
    }
    let ways = [0, 1].map(|i| ways(cx, part, nets[i], nets[1 - i], serves));
    let read = |i: usize| -> BTreeSet<PartId> {
        ways[i]
            .iter()
            .flat_map(|w| w.readers.iter().copied())
            .collect()
    };
    let (first, second) = (read(0), read(1));
    let grounded = nets.iter().position(|n| cx.power().is_ground(*n));
    // An amplifier senses both ends; one that senses the end off ground reads the voltage of a grounded shunt
    let readers: BTreeSet<PartId> = match grounded {
        Some(0) => second,
        Some(_) => first,
        None => first.intersection(&second).copied().collect(),
    };
    if readers.is_empty() {
        return None;
    }
    let end = |i: usize| {
        let mut out = SensedEnd {
            pin: pins[i],
            net: nets[i],
            taps: BTreeSet::new(),
            in_path: BTreeSet::new(),
        };
        for way in ways[i].iter().filter(|w| !w.readers.is_disjoint(&readers)) {
            match way.edge {
                Some(edge) if passes_current(cx, edge, nets[i]) => {
                    // A net tie is copper: nothing tells how much of it the current flows through
                    if edge.element != Element::Short {
                        out.in_path.insert(edge.part);
                    }
                }
                _ => {
                    out.taps.insert(way.first);
                }
            }
        }
        out
    };
    let ends = [end(0), end(1)];
    Some(SensedShunt {
        part,
        ohms,
        ends,
        readers,
    })
}

/// The ways from `net` to inputs that sense it, not through the shunt
fn ways<'c>(
    cx: &'c Ctx,
    shunt: PartId,
    net: NetId,
    other: NetId,
    serves: &[PinId],
) -> Vec<Way<'c>> {
    let b = cx.board();
    let senses = |pin: &PinId| {
        measures(cx, *pin) && (cx.pins().what(*pin) == Some(PinUse::Sense) || serves.contains(pin))
    };
    let mut out: Vec<Way> = net_pins(b, net)
        .filter(senses)
        .map(|pin| Way {
            first: pin,
            edge: None,
            readers: BTreeSet::from([b.pin(pin).part]),
        })
        .collect();
    for edge in cx.conduction().edges_at(net) {
        let far = edge.far(net);
        let small = series_ohms(edge).is_some_and(|ohms| ohms <= FILTER_OHMS_MAX);
        if edge.part == shunt || !small || far == other || far == net || cx.power().is_ground(far) {
            continue;
        }
        let on = |e: &Edge| {
            let back = [e.a, e.b].iter().any(|n| *n == net || *n == other);
            series_ohms(e).filter(|_| !back)
        };
        let readers: BTreeSet<PartId> = joined(cx, far, FILTER_OHMS_MAX, false, &on)
            .into_keys()
            .flat_map(|n| net_pins(b, n))
            .filter(senses)
            .map(|pin| b.pin(pin).part)
            .collect();
        if !readers.is_empty() {
            out.push(Way {
                first: edge.pin_at(net),
                edge: Some(edge),
                readers,
            });
        }
    }
    out
}

/// Whether a part before an input also feeds something: a pin that takes or gives a supply's current is behind it
fn passes_current(cx: &Ctx, edge: &Edge, net: NetId) -> bool {
    series_ohms(edge).is_some_and(|ohms| ohms < PASSING_OHMS_MAX)
        && current_pins(cx, edge.far(net))
            .iter()
            .any(|pin| cx.board().pin(*pin).part != edge.part)
}

/// The pins that put a supply's current on a net or take it off: those of connectors, coils, switches, fuses and
/// diodes, the supply, ground and output pins of ICs, and the ends of resistors that hardly limit it
pub(crate) fn current_pins(cx: &Ctx, net: NetId) -> Vec<PinId> {
    let b = cx.board();
    net_pins(b, net)
        .filter(|pin| cx.fitted(b.pin(*pin).part) && carries(cx, *pin))
        .collect()
}

fn carries(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if class.is_ic() || class.is_transistor() {
        return matches!(
            cx.pins().what(pin),
            Some(
                PinUse::Supply
                    | PinUse::Ground
                    | PinUse::PowerOutput
                    | PinUse::SwitchNode
                    | PinUse::Drain
                    | PinUse::Source
                    | PinUse::Collector
                    | PinUse::Emitter
            )
        );
    }
    match class {
        PartClass::Resistor => {
            let ohms = cx.values().get(part).value;
            ohms.is_some_and(|ohms| ohms < PASSING_OHMS_MAX)
        }
        PartClass::Diode { kind } => !matches!(
            kind,
            Some(DiodeKind::Zener | DiodeKind::Tvs { .. } | DiodeKind::Led)
        ),
        PartClass::Connector { .. }
        | PartClass::Inductor
        | PartClass::FerriteBead
        | PartClass::Fuse { .. }
        | PartClass::Switch { .. }
        | PartClass::Relay
        | PartClass::SolidStateRelay
        | PartClass::Motor
        | PartClass::Solenoid
        | PartClass::Battery
        | PartClass::Transformer
        | PartClass::NetTie
        | PartClass::Jumper
        | PartClass::Mated => true,
        _ => false,
    }
}
