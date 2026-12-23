//! The roles of resistors and thermistors

use super::PassiveRole;
use super::capacitors::{SET_PINS, TIMING_PINS};
use super::circuit::{Circuit, is_capacitor, is_resistor, ohms};
use super::inductors::grounded_capacitor;
use super::ledger::{Basis, Ledger};
use crate::conduction::{Edge, Element};
use crate::feed::MAX_FEED_OHMS;
use crate::names::diff_half;
use crate::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

/// A resistor that ends a line at its impedance, from the line to a supply or ground, ohms
pub(super) const LINE_OHMS: RangeInclusive<f64> = 20.0..=200.0;
/// A resistor across a differential pair, ohms
const PAIR_OHMS: RangeInclusive<f64> = 40.0..=240.0;
/// The largest series resistor at the driver of a line, ohms
const SERIES_TERMINATION_OHMS_MAX: f64 = 100.0;
/// A current-sense resistor is below this, ohms
const SHUNT_OHMS_MAX: f64 = 1.0;
/// The largest filter resistor between a current-sense resistor and what reads it, ohms
const SENSE_FILTER_OHMS_MAX: f64 = 1e3;
/// The same on the grounded side, ohms
const GROUND_FILTER_OHMS_MAX: f64 = 100.0;
/// Between two nets of a supply path, a resistor this small measures a current even where nothing reads it, ohms
const BARE_SHUNT_OHMS_MAX: f64 = 0.1;
/// The largest resistor that limits the current into a rail until a switch bridges it, ohms
const INRUSH_OHMS_MAX: f64 = 1e3;

pub(super) fn assign(ledger: &mut Ledger) {
    let c = ledger.circuit;
    for edge in c.conduction.edges.iter().filter(|e| is_resistor(e)) {
        if c.classes.get(edge.part).is_thermistor() {
            thermistor(ledger, edge);
        } else if ohms(edge) == Some(0.0) {
            let why = "its value is 0 Ω".to_owned();
            ledger.add(edge, PassiveRole::Link, Vec::new(), Basis::Stated, why);
        } else if !shunt(ledger, edge) && !ledger.taken(edge) {
            resistor(ledger, edge);
        }
    }
}

fn thermistor(ledger: &mut Ledger, edge: &Edge) {
    let c = ledger.circuit;
    let ends = [edge.a, edge.b];
    let names = format!("between {} and {}", c.name(edge.a), c.name(edge.b));
    if ends.iter().all(|n| c.power.is_rail(*n)) {
        ledger.add(
            edge,
            PassiveRole::InrushLimiter,
            Vec::new(),
            Basis::Pattern,
            format!("a thermistor {names}"),
        );
        return;
    }
    let readers: Vec<PinId> = ends
        .iter()
        .filter(|n| !c.is_power(**n))
        .flat_map(|n| c.chips(*n))
        .collect();
    let why = format!("a thermistor {names}");
    ledger.add(
        edge,
        PassiveRole::TemperatureSense,
        readers,
        Basis::Stated,
        why,
    );
}

/// The pins that measure at a net: a sense input or an ADC on it, or behind a small filter resistor
fn sensing(c: Circuit, net: NetId, edge: &Edge) -> Vec<PinId> {
    let grounded = c.power.is_ground(net);
    let reads = |n: NetId| -> Vec<PinId> {
        let mut pins = c.used(n, &[PinUse::Sense, PinUse::AnalogInput]);
        if !grounded {
            pins.extend(c.pins_on(n).filter(|p| c.adc(*p)));
        }
        pins
    };
    let mut pins = if grounded { Vec::new() } else { reads(net) };
    // Many small resistors end on a ground: only a very small one can be the filter of a sense input
    let filter_max = if grounded {
        GROUND_FILTER_OHMS_MAX
    } else {
        SENSE_FILTER_OHMS_MAX
    };
    for filter in c.others(net, edge) {
        let far = filter.far(net);
        let small = ohms(filter).is_some_and(|r| (SHUNT_OHMS_MAX..=filter_max).contains(&r));
        if small && !c.is_power(far) {
            pins.extend(reads(far));
        }
    }
    pins
}

/// Writes a current-sense resistor down; false for any other resistor
fn shunt(ledger: &mut Ledger, edge: &Edge) -> bool {
    let c = ledger.circuit;
    let Some(value) = ohms(edge).filter(|r| *r > 0.0 && *r < SHUNT_OHMS_MAX) else {
        return false;
    };
    let (a, b) = (sensing(c, edge.a, edge), sensing(c, edge.b, edge));
    let parts =
        |pins: &[PinId]| -> BTreeSet<PartId> { pins.iter().map(|p| c.part_of(*p)).collect() };
    let (on_a, on_b) = (parts(&a), parts(&b));
    let both: BTreeSet<PartId> = on_a.intersection(&on_b).copied().collect();
    let grounded = c.power.is_ground(edge.a) || c.power.is_ground(edge.b);
    let mut serves: Vec<PinId> = if both.is_empty() && grounded {
        a.into_iter().chain(b).collect()
    } else {
        a.into_iter()
            .chain(b)
            .filter(|p| both.contains(&c.part_of(*p)))
            .collect()
    };
    serves.sort_unstable();
    serves.dedup();
    if !serves.is_empty() {
        let labels: Vec<String> = serves.iter().map(|p| c.pin_label(*p)).collect();
        let why = format!("{} measure across it", labels.join(", "));
        ledger.add(edge, PassiveRole::Shunt, serves, Basis::Pins, why);
        return true;
    }
    let both_grounds = c.power.is_ground(edge.a) && c.power.is_ground(edge.b);
    if value > BARE_SHUNT_OHMS_MAX || both_grounds {
        return false;
    }
    let why = "too small for any other use".to_owned();
    ledger.add(edge, PassiveRole::Shunt, Vec::new(), Basis::Pattern, why);
    true
}

fn resistor(ledger: &mut Ledger, edge: &Edge) {
    let c = ledger.circuit;
    let ends = [edge.a, edge.b];
    for net in ends {
        let pins = setting_pins(c, net);
        if c.power.is_ground(edge.far(net)) && !pins.is_empty() {
            ledger.at_pins(edge, PassiveRole::SetResistor, net, pins);
            return;
        }
    }
    let signals: Vec<NetId> = ends.into_iter().filter(|n| !c.is_power(*n)).collect();
    if let Some(led) = lit_led(c, &signals) {
        let why = format!("in series with {}", c.designator(led));
        ledger.add(
            edge,
            PassiveRole::LedResistor,
            Vec::new(),
            Basis::Stated,
            why,
        );
        return;
    }
    match signals.as_slice() {
        [] => between_power(ledger, edge),
        [net] => to_power(ledger, edge, *net, edge.far(*net)),
        [a, b] => between_signals(ledger, edge, *a, *b),
        _ => {}
    }
}

/// The pins on a net that a resistor sets something at
fn setting_pins(c: Circuit, net: NetId) -> Vec<PinId> {
    let mut pins = c.used(net, &[PinUse::Setting]);
    for words in [&SET_PINS[..], &TIMING_PINS[..]] {
        for pin in c.named(net, words) {
            if c.class_at(pin).is_regulator() && !pins.contains(&pin) {
                pins.push(pin);
            }
        }
    }
    pins
}

/// The LED, or the jack with one, on a net that no chip is on: with a chip there the resistor is not in the LED's
/// path alone
fn lit_led(c: Circuit, signals: &[NetId]) -> Option<PartId> {
    signals
        .iter()
        .filter(|n| c.chips(**n).is_empty())
        .flat_map(|n| c.edges(*n))
        .find(|e| {
            let class = c.classes.get(e.part);
            e.element == Element::Diode && (class.is_led() || class.is_connector())
        })
        .map(|e| e.part)
}

fn between_power(ledger: &mut Ledger, edge: &Edge) {
    let c = ledger.circuit;
    let grounds = [edge.a, edge.b]
        .iter()
        .filter(|n| c.power.is_ground(**n))
        .count();
    let small = |limit: f64| ohms(edge).is_some_and(|r| r <= limit);
    let bridged = c.edges(edge.a).any(|e| {
        e.far(edge.a) == edge.b && matches!(e.element, Element::Transistor { .. } | Element::Switch)
    });
    let (role, basis) = match grounds {
        2 => (PassiveRole::GroundLink, Basis::Stated),
        1 => (PassiveRole::Discharge, Basis::Stated),
        _ if bridged && small(INRUSH_OHMS_MAX) => (PassiveRole::InrushLimiter, Basis::Pattern),
        _ if small(MAX_FEED_OHMS) => (PassiveRole::RailFilter, Basis::Stated),
        _ => (PassiveRole::Series, Basis::Pattern),
    };
    let why = format!("between {} and {}", c.name(edge.a), c.name(edge.b));
    ledger.add(edge, role, Vec::new(), basis, why);
}

/// From a signal net to a rail or a ground
fn to_power(ledger: &mut Ledger, edge: &Edge, net: NetId, power: NetId) {
    let c = ledger.circuit;
    let beyond = c.beyond(net, edge);
    let connected = |p: &PinId| c.pins.what(*p) != Some(PinUse::NoConnect);
    if !beyond.iter().any(connected) {
        return;
    }
    let names = format!("from {} to {}", c.name(net), c.name(power));
    let thermistor = c
        .edges(net)
        .any(|e| c.classes.get(e.part).is_thermistor() && is_resistor(e));
    if thermistor {
        let why = format!("biases the thermistor on {}", c.name(net));
        ledger.add(
            edge,
            PassiveRole::TemperatureSense,
            c.chips(net),
            Basis::Stated,
            why,
        );
        return;
    }
    let reference = c.used(net, &[PinUse::Reference]);
    let supplied = c.used(net, &[PinUse::Reference, PinUse::Supply]);
    if c.power.is_rail(power) && !supplied.is_empty() && grounded_capacitor(c, net) {
        ledger.at_pins(edge, PassiveRole::RailFilter, net, supplied);
        return;
    }
    if !reference.is_empty() && c.power.is_ground(power) {
        ledger.at_pins(edge, PassiveRole::SetResistor, net, reference);
        return;
    }
    let compensation = c.used(net, &[PinUse::Compensation]);
    if !compensation.is_empty() {
        ledger.at_pins(edge, PassiveRole::Compensation, net, compensation);
        return;
    }
    let feedback = c.used(net, &[PinUse::Feedback]);
    if !feedback.is_empty() {
        // Alone it is half of a divider whose other half is not there
        if c.others(net, edge).any(is_resistor) {
            let why = format!("one of several resistors at a feedback pin, {names}");
            ledger.add(
                edge,
                PassiveRole::FeedbackDivider,
                feedback,
                Basis::Pattern,
                why,
            );
        }
        return;
    }
    let chips = c.chips(net);
    let gates = c.gates(net);
    let ends_line = ohms(edge).is_some_and(|r| LINE_OHMS.contains(&r));
    if ends_line && gates.is_empty() && !chips.is_empty() {
        ledger.add(
            edge,
            PassiveRole::BusTermination,
            chips,
            Basis::Pattern,
            names,
        );
        return;
    }
    let connectors = c.connectors(net);
    let only_connector = !connectors.is_empty() && connectors.len() == beyond.len();
    if only_connector && ohms(edge).is_some_and(|r| r <= INRUSH_OHMS_MAX) {
        ledger.add(
            edge,
            PassiveRole::ConnectorSeries,
            connectors,
            Basis::Pattern,
            names,
        );
        return;
    }
    let emitters = c.used(net, &[PinUse::Source, PinUse::Emitter]);
    if !emitters.is_empty() && gates.is_empty() && chips.is_empty() {
        let why = format!("in the path of a transistor, {names}");
        ledger.add(edge, PassiveRole::Series, emitters, Basis::Pattern, why);
        return;
    }
    let serves = if chips.is_empty() { gates } else { chips };
    ledger.add(edge, PassiveRole::Pull, serves, Basis::Stated, names);
}

fn between_signals(ledger: &mut Ledger, edge: &Edge, a: NetId, b: NetId) {
    let c = ledger.circuit;
    let ends = [a, b];
    let names = format!("between {} and {}", c.name(a), c.name(b));
    let at =
        |uses: &[PinUse]| -> Vec<PinId> { ends.iter().flat_map(|n| c.used(*n, uses)).collect() };
    let mut clock = at(&[PinUse::CrystalIn, PinUse::CrystalOut]);
    let crystal = ends
        .iter()
        .flat_map(|n| c.pins_on(*n))
        .any(|p| c.class_at(p) == PartClass::Crystal);
    if crystal || !clock.is_empty() {
        clock.sort_unstable();
        let why = format!("at an oscillator, {names}");
        ledger.add(
            edge,
            PassiveRole::OscillatorResistor,
            clock,
            Basis::Stated,
            why,
        );
        return;
    }
    for (role, uses) in [
        (PassiveRole::FeedbackDivider, PinUse::Feedback),
        (PassiveRole::Compensation, PinUse::Compensation),
    ] {
        let pins = at(&[uses]);
        if !pins.is_empty() {
            let why = format!("a further resistor of the network, {names}");
            ledger.add(edge, role, pins, Basis::Pattern, why);
            return;
        }
    }
    for net in ends {
        let gates = c.gates(net);
        if gates.is_empty() {
            continue;
        }
        let sources = c.used(edge.far(net), &[PinUse::Source, PinUse::Emitter]);
        let own = |p: &PinId| gates.iter().any(|g| c.part_of(*g) == c.part_of(*p));
        let role = if sources.iter().any(own) {
            PassiveRole::Pull
        } else {
            PassiveRole::GateResistor
        };
        ledger.at_pins(edge, role, net, gates);
        return;
    }
    if let Some(serves) = pair_ends(c, edge).or_else(|| split_ends(c, edge)) {
        let why = format!("ends a differential pair, {names}");
        ledger.add(
            edge,
            PassiveRole::BusTermination,
            serves,
            Basis::Pattern,
            why,
        );
        return;
    }
    in_series(ledger, edge, ends, names);
}

/// A resistor in series in a signal: part of a filter, at a connector, at a driver, or none of these
fn in_series(ledger: &mut Ledger, edge: &Edge, ends: [NetId; 2], names: String) {
    let c = ledger.circuit;
    let filtered: Vec<PinId> = ends
        .iter()
        .flat_map(|n| c.edges(*n))
        .filter(|e| is_capacitor(e))
        .flat_map(|e| {
            ledger
                .of(e)
                .filter(|r| r.role == PassiveRole::FilterCorner)
                .flat_map(|r| r.serves.clone())
                .collect::<Vec<PinId>>()
        })
        .collect();
    let filters = ends
        .iter()
        .flat_map(|n| c.edges(*n))
        .any(|e| is_capacitor(e) && ledger.has(e, PassiveRole::FilterCorner));
    if filters {
        let why = format!("with a filter capacitor, {names}");
        ledger.add(
            edge,
            PassiveRole::FilterCorner,
            filtered,
            Basis::Pattern,
            why,
        );
    }
    let [on_a, on_b] = ends.map(|n| c.connectors(n));
    if on_a.is_empty() != on_b.is_empty() {
        let pins = if on_a.is_empty() { on_b } else { on_a };
        ledger.add(
            edge,
            PassiveRole::ConnectorSeries,
            pins,
            Basis::Pattern,
            names,
        );
        return;
    }
    if filters {
        return;
    }
    let [chips_a, chips_b] = ends.map(|n| c.chips(n));
    let small = ohms(edge).is_some_and(|r| r <= SERIES_TERMINATION_OHMS_MAX);
    if small && !chips_a.is_empty() && !chips_b.is_empty() {
        let pins = chips_a.into_iter().chain(chips_b).collect();
        ledger.add(
            edge,
            PassiveRole::SeriesTermination,
            pins,
            Basis::Pattern,
            names,
        );
        return;
    }
    if ends.iter().all(|n| !c.beyond(*n, edge).is_empty()) {
        ledger.add(edge, PassiveRole::Series, Vec::new(), Basis::Pattern, names);
    }
}

/// The pins a resistor across a differential pair is for: the nets are the halves of a pair by name, or one part
/// has the two halves at its ends
fn pair_ends(c: Circuit, edge: &Edge) -> Option<Vec<PinId>> {
    ohms(edge).filter(|r| PAIR_OHMS.contains(r))?;
    let halves = |x: &str, y: &str| match (diff_half(x), diff_half(y)) {
        (Some(x), Some(y)) => x.key() == y.key() && x.half != y.half,
        _ => false,
    };
    let pin_name = |p: &PinId| c.view.board.pin(*p).name.as_str();
    let (on_a, on_b) = (c.chips(edge.a), c.chips(edge.b));
    let mut serves = Vec::new();
    for a in &on_a {
        for b in &on_b {
            if c.part_of(*a) == c.part_of(*b) && halves(pin_name(a), pin_name(b)) {
                serves.extend([*a, *b]);
            }
        }
    }
    let named = halves(c.name(edge.a), c.name(edge.b));
    if serves.is_empty() && named {
        serves = on_a.into_iter().chain(on_b).collect();
    }
    (named || !serves.is_empty()).then_some(serves)
}

/// The pins of the line that one half of a split termination ends: two equal resistors meet at a capacitor to
/// ground, with nothing else there
fn split_ends(c: Circuit, edge: &Edge) -> Option<Vec<PinId>> {
    let value = ohms(edge).filter(|r| *r * 2.0 <= *PAIR_OHMS.end())?;
    [edge.a, edge.b].into_iter().find_map(|middle| {
        let mut others = c.others(middle, edge);
        let (first, second) = (others.next()?, others.next()?);
        let (half, capacitor) = if is_resistor(first) {
            (first, second)
        } else {
            (second, first)
        };
        let split = others.next().is_none()
            && ohms(half) == Some(value)
            && is_capacitor(capacitor)
            && c.power.is_ground(capacitor.far(middle))
            && c.chips(middle).is_empty();
        split.then(|| c.chips(edge.far(middle)))
    })
}
