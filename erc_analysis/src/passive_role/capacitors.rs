//! The roles of capacitors

use super::PassiveRole;
use super::circuit::{Circuit, is_capacitor, is_resistor};
use super::ledger::{Basis, Ledger};
use crate::analog::{AmpPin, amp_pin};
use crate::conduction::{Edge, Element};
use crate::feed::{LinkKind, SourceKind};
use crate::pins::PinUse;
use crate::power::GroundKind;
use crate::power_tree::{Converter, ConverterKind};
use erc_model::{NetId, PartClass, PinId};
use std::collections::BTreeSet;

/// The least capacitance that counts as a converter's input or output capacitor where a larger one is there too, F
const CONVERTER_FARADS_MIN: f64 = 1e-6;
/// The least capacitance of a bulk capacitor that is not polarized, F
const BULK_FARADS_MIN: f64 = 4.7e-6;
/// The least capacitance of a capacitor that keeps a supply up by itself (a double-layer capacitor), F
const BACKUP_FARADS_MIN: f64 = 10e-3;

const NOISE_PINS: [&str; 5] = ["NR", "BYP", "BYPASS", "CBYP", "REFCAP"];
pub(super) const SET_PINS: [&str; 1] = ["SET"];
pub(super) const TIMING_PINS: [&str; 12] = [
    "CT", "TMR", "TIMER", "CDELAY", "CDLY", "DELAY", "RT", "FREQ", "FSW", "CD", "CTMR", "ROSC",
];

fn farads(edge: &Edge) -> Option<f64> {
    match edge.element {
        Element::Capacitor(farads) => farads,
        _ => None,
    }
}

pub(super) fn assign(ledger: &mut Ledger) {
    let c = ledger.circuit;
    for converter in &c.tree.converters {
        // A load switch makes no rail: what is behind it belongs to the loads
        if converter.kind == ConverterKind::LoadSwitch {
            continue;
        }
        if let Some(net) = converter.output {
            of_converter(ledger, converter, net, PassiveRole::OutputCap);
        }
        for net in &converter.inputs {
            of_converter(ledger, converter, *net, PassiveRole::InputCap);
        }
    }
    for edge in c.conduction.edges.iter().filter(|e| is_capacitor(e)) {
        capacitor(ledger, edge);
    }
}

/// The capacitors of a converter at one of its rails: on its own sheet where that has any, small ones beside larger
/// ones left out
fn of_converter(ledger: &mut Ledger, converter: &Converter, net: NetId, role: PassiveRole) {
    let c = ledger.circuit;
    let sheet = |part| c.view.board.part(part).sheet;
    let mut found: Vec<(&Edge, f64)> = c
        .edges(net)
        .filter(|e| c.power.is_ground(e.far(net)))
        .filter_map(|e| Some((e, farads(e)?)))
        .collect();
    let near = |(e, _): &(&Edge, f64)| sheet(e.part) == sheet(converter.part);
    if found.iter().any(near) {
        found.retain(near);
    }
    let largest = found.iter().map(|(_, f)| *f).fold(0.0, f64::max);
    // Not quite the limit itself: a value read from text can be a rounding below it
    let least = CONVERTER_FARADS_MIN.min(largest) * 0.999;
    let mut pins = pins_of(c, converter, net);
    if pins.is_empty() {
        pins = converter
            .switch_node
            .map(|n| pins_of(c, converter, n))
            .unwrap_or_default();
    }
    let side = if role == PassiveRole::OutputCap {
        "output"
    } else {
        "input"
    };
    for (edge, value) in found {
        if value >= least {
            let why = format!(
                "on {}, the {side} of {}",
                c.name(net),
                c.designator(converter.part)
            );
            ledger.add(edge, role, pins.clone(), Basis::Stated, why);
        }
    }
}

fn pins_of(c: Circuit, converter: &Converter, net: NetId) -> Vec<PinId> {
    c.pins_on(net)
        .filter(|p| c.part_of(*p) == converter.part)
        .collect()
}

fn capacitor(ledger: &mut Ledger, edge: &Edge) {
    let c = ledger.circuit;
    let ends = [edge.a, edge.b];
    if ends.iter().all(|n| is_mains(c, *n)) {
        let why = format!("across the mains, {} to {}", c.name(edge.a), c.name(edge.b));
        ledger.add(edge, PassiveRole::MainsX, Vec::new(), Basis::Stated, why);
        return;
    }
    for net in ends {
        let bootstrap = c.used(net, &[PinUse::Bootstrap]);
        if !bootstrap.is_empty() {
            ledger.at_pins(edge, PassiveRole::Bootstrap, net, bootstrap);
            return;
        }
    }
    if across_battery(c, edge) {
        let why = format!("across the battery on {}", c.name(edge.a));
        ledger.add(
            edge,
            PassiveRole::BatteryDirect,
            Vec::new(),
            Basis::Stated,
            why,
        );
    }
    match ends.map(|n| c.power.is_ground(n)) {
        [true, true] => between_grounds(ledger, edge),
        [false, false] => between_nets(ledger, edge),
        [first, _] => {
            let net = if first { edge.b } else { edge.a };
            if c.power.is_rail(net) {
                on_rail(ledger, edge, net);
            } else if !ledger.taken(edge) {
                on_signal(ledger, edge, net);
            }
        }
    }
}

/// Whether a net has the class `Mains`, alone or with others: the effective class is a list
fn is_mains(c: Circuit, net: NetId) -> bool {
    c.view.board.net(net).class.get().is_some_and(|classes| {
        classes
            .split(',')
            .any(|class| class.trim().eq_ignore_ascii_case("mains"))
    })
}

/// Whether both ends are terminals of one battery
fn across_battery(c: Circuit, edge: &Edge) -> bool {
    let cells = |net: NetId| -> BTreeSet<_> {
        c.pins_on(net)
            .filter(|p| c.class_at(*p) == PartClass::Battery)
            .map(|p| c.part_of(p))
            .collect()
    };
    !cells(edge.a).is_disjoint(&cells(edge.b))
}

fn between_grounds(ledger: &mut Ledger, edge: &Edge) {
    if ledger.taken(edge) {
        return;
    }
    let c = ledger.circuit;
    let isolated = |net: NetId| {
        c.power
            .grounds
            .get(&net)
            .is_some_and(|g| g.kind == GroundKind::Isolated)
    };
    let group = |net: NetId| c.power.ground_group(net).map(|g| &g.grounds);
    let apart = group(edge.a) != group(edge.b) || group(edge.a).is_none();
    let (role, basis) = if apart && (isolated(edge.a) || isolated(edge.b)) {
        (PassiveRole::BarrierY, Basis::Pattern)
    } else {
        (PassiveRole::GroundLink, Basis::Stated)
    };
    let why = format!("from {} to {}", c.name(edge.a), c.name(edge.b));
    ledger.add(edge, role, Vec::new(), basis, why);
}

fn on_rail(ledger: &mut Ledger, edge: &Edge, rail: NetId) {
    let c = ledger.circuit;
    let value = farads(edge).unwrap_or(0.0);
    let polarized = c.classes.get(edge.part) == PartClass::Capacitor { polarized: true };
    let supply = c.used(rail, &[PinUse::Supply]);
    if value >= BACKUP_FARADS_MIN {
        let why = format!("large enough to keep {} up", c.name(rail));
        ledger.add(edge, PassiveRole::Hold, Vec::new(), Basis::Pattern, why);
        return;
    }
    let internal = c.used(rail, &[PinUse::InternalSupply]);
    // The pin may be tied to a rail another part makes
    if !internal.is_empty() && !fed_from_elsewhere(c, rail, &internal) {
        ledger.at_pins(edge, PassiveRole::InternalSupply, rail, internal);
    }
    let reference = c.used(rail, &[PinUse::Reference]);
    if !reference.is_empty() && supply.is_empty() {
        ledger.at_pins(edge, PassiveRole::RefDecoupling, rail, reference);
    }
    let bulk = value >= BULK_FARADS_MIN || polarized;
    if (value >= CONVERTER_FARADS_MIN || polarized) && enters_at_connector(c, rail) {
        let why = format!("{} comes in at a connector", c.name(rail));
        ledger.add(
            edge,
            PassiveRole::InputBulk,
            c.connectors(rail),
            Basis::Stated,
            why,
        );
    }
    if bulk {
        let why = format!("a large capacitor on {}", c.name(rail));
        ledger.add(edge, PassiveRole::Bulk, Vec::new(), Basis::Stated, why);
        return;
    }
    // Without a layout the sheet is the best sign of which pins it stands beside
    let sheet = |part| c.view.board.part(part).sheet;
    let near: Vec<PinId> = supply
        .iter()
        .copied()
        .filter(|p| sheet(c.part_of(*p)) == sheet(edge.part))
        .collect();
    if !near.is_empty() {
        let why = format!("on {} with supply pins on its sheet", c.name(rail));
        ledger.add(edge, PassiveRole::Decoupling, near, Basis::Stated, why);
    } else if !ledger.taken(edge) {
        let why = format!("on {}", c.name(rail));
        ledger.add(edge, PassiveRole::Decoupling, supply, Basis::Pattern, why);
    }
}

/// Whether a rail comes from another part than those with `pins`
fn fed_from_elsewhere(c: Circuit, rail: NetId, pins: &[PinId]) -> bool {
    let own = |part| pins.iter().any(|p| c.part_of(*p) == part);
    c.feeds
        .sources_on(rail)
        .iter()
        .any(|s| s.kind != SourceKind::PowerOut && !own(s.part))
        || c.tree.made_by(rail).is_some_and(|m| !own(m.part))
}

/// Whether power comes onto a rail at a connector and from nothing on the board: no source on the rail, and none
/// that makes a rail one filter or fuse away
fn enters_at_connector(c: Circuit, rail: NetId) -> bool {
    let sources = c.feeds.sources_on(rail);
    let made = |net: NetId| c.tree.made_by(net).is_some();
    let passes = |kind: LinkKind| {
        matches!(
            kind,
            LinkKind::Ferrite
                | LinkKind::Inductor
                | LinkKind::Resistor
                | LinkKind::Fuse
                | LinkKind::Jumper
                | LinkKind::NetTie
        )
    };
    !sources.is_empty()
        && sources.iter().all(|s| s.kind == SourceKind::Connector)
        && !made(rail)
        && !c
            .feeds
            .links_at(rail)
            .any(|l| passes(l.kind) && l.other(rail).is_some_and(made))
}

/// From a signal net to ground
fn on_signal(ledger: &mut Ledger, edge: &Edge, net: NetId) {
    let c = ledger.circuit;
    let used = |role: PassiveRole, uses: &[PinUse]| (role, c.used(net, uses));
    let named = |role: PassiveRole, words: &[&str]| (role, c.named(net, words));
    let set: Vec<PinId> = c
        .named(net, &SET_PINS)
        .into_iter()
        .filter(|p| c.class_at(*p).is_regulator())
        .collect();
    let at_pins = [
        used(PassiveRole::SoftStart, &[PinUse::SoftStart]),
        used(PassiveRole::Compensation, &[PinUse::Compensation]),
        named(PassiveRole::LoopFilter, &super::networks::LOOP_FILTER_PINS),
        named(PassiveRole::NoiseFilter, &NOISE_PINS),
        (PassiveRole::SetBypass, set),
        named(PassiveRole::Timing, &TIMING_PINS),
        used(PassiveRole::SetBypass, &[PinUse::Setting]),
        used(PassiveRole::InternalSupply, &[PinUse::InternalSupply]),
        used(PassiveRole::RefDecoupling, &[PinUse::Reference]),
    ];
    if let Some((role, pins)) = at_pins.into_iter().find(|(_, pins)| !pins.is_empty()) {
        ledger.at_pins(edge, role, net, pins);
        return;
    }
    let crystals: Vec<PinId> = c
        .pins_on(net)
        .filter(|p| c.class_at(*p) == PartClass::Crystal)
        .collect();
    if !crystals.is_empty() {
        let why = format!("at a crystal on {}", c.name(net));
        ledger.add(edge, PassiveRole::CrystalLoad, crystals, Basis::Stated, why);
        return;
    }
    if let Some((role, pins)) = held_voltage(c, net) {
        let why = format!("holds the voltage on {} for an amplifier", c.name(net));
        ledger.add(edge, role, pins, Basis::Pattern, why);
        return;
    }
    if c.switches(net) {
        let why = format!("from the switching node {} to ground", c.name(net));
        let pins = c.used(net, &[PinUse::SwitchNode]);
        ledger.add(edge, PassiveRole::Snubber, pins, Basis::Stated, why);
        return;
    }
    let reset: Vec<PinId> = c
        .pins_on(net)
        .filter(|p| matches!(c.pins.what(*p), Some(PinUse::Reset { .. })))
        .collect();
    let gates = c.gates(net);
    let beyond = c.beyond(net, edge);
    let connectors = c.connectors(net);
    let in_line = c
        .others(net, edge)
        .any(|e| c.is_passive(e) && !is_capacitor(e) && !c.power.is_ground(e.far(net)));
    if !reset.is_empty() {
        ledger.at_pins(edge, PassiveRole::FilterCorner, net, reset);
    } else if !gates.is_empty() {
        ledger.at_pins(edge, PassiveRole::GateCap, net, gates);
    } else if in_line && beyond.len() > 1 {
        let why = format!("behind a series part on {}", c.name(net));
        ledger.add(
            edge,
            PassiveRole::FilterCorner,
            c.chips(net),
            Basis::Pattern,
            why,
        );
    } else if !connectors.is_empty() {
        ledger.add(
            edge,
            PassiveRole::EmiFilter,
            connectors,
            Basis::Pattern,
            format!("on {} at a connector", c.name(net)),
        );
    }
}

/// A capacitor's net at an op-amp's non-inverting input: charged through a diode it holds a peak, through a switch
/// a sample
fn held_voltage(c: Circuit, net: NetId) -> Option<(PassiveRole, Vec<PinId>)> {
    let board = c.view.board;
    let inputs: Vec<PinId> = c
        .pins_on(net)
        .filter(|p| {
            let pin = board.pin(*p);
            c.class_at(*p) == PartClass::Opamp
                && amp_pin(&pin.name, pin.etype.get().copied())
                    .is_some_and(|(what, _)| what == AmpPin::InP)
        })
        .collect();
    if inputs.is_empty() {
        return None;
    }
    let peak = c
        .edges(net)
        .any(|e| e.element == Element::Diode && e.b == net && !c.is_power(e.a));
    if peak {
        return Some((PassiveRole::PeakDetector, inputs));
    }
    // A switch to ground only discharges the capacitor of a filter
    let sampled = c.edges(net).any(|e| {
        matches!(
            e.element,
            Element::PassGate | Element::Transistor { .. } | Element::Switch
        ) && !c.power.is_ground(e.far(net))
    });
    sampled.then_some((PassiveRole::Hold, inputs))
}

/// Between two nets that are no ground
fn between_nets(ledger: &mut Ledger, edge: &Edge) {
    if ledger.taken(edge) {
        return;
    }
    let c = ledger.circuit;
    let ends = [edge.a, edge.b];
    let names = format!("between {} and {}", c.name(edge.a), c.name(edge.b));
    for (role, uses) in [
        (PassiveRole::FeedForward, PinUse::Feedback),
        (PassiveRole::Compensation, PinUse::Compensation),
    ] {
        for net in ends {
            let pins = c.used(net, &[uses]);
            if !pins.is_empty() {
                ledger.at_pins(edge, role, net, pins);
                return;
            }
        }
    }
    let flying = flying_pins(c, edge);
    if !flying.is_empty() {
        let why = format!("{names}, two pins of one charge pump");
        ledger.add(edge, PassiveRole::FlyingCap, flying, Basis::Pattern, why);
        return;
    }
    if rectified(c, edge) {
        let why = format!("across the output of a rectifier, {names}");
        ledger.add(edge, PassiveRole::Bulk, Vec::new(), Basis::Pattern, why);
        return;
    }
    if let Some(net) = ends.into_iter().find(|n| !c.gates(*n).is_empty()) {
        ledger.at_pins(edge, PassiveRole::GateCap, net, c.gates(net));
        return;
    }
    if ends.iter().any(|n| c.switches(*n)) {
        ledger.add(
            edge,
            PassiveRole::Snubber,
            Vec::new(),
            Basis::Pattern,
            format!("at a switching node, {names}"),
        );
        return;
    }
    let beside_resistor = c
        .edges(edge.a)
        .any(|e| is_resistor(e) && e.far(edge.a) == edge.b);
    if beside_resistor {
        return;
    }
    let parts =
        |net: NetId| -> BTreeSet<_> { c.chips(net).iter().map(|p| c.part_of(*p)).collect() };
    let shared: Vec<_> = parts(edge.a)
        .intersection(&parts(edge.b))
        .copied()
        .collect();
    let leaves = ends.iter().any(|n| !c.connectors(*n).is_empty());
    if !shared.is_empty() && !leaves {
        let pins = ends
            .iter()
            .flat_map(|n| c.chips(*n))
            .filter(|p| shared.contains(&c.part_of(*p)))
            .collect();
        let why = format!("across two inputs of one part, {names}");
        ledger.add(edge, PassiveRole::FilterCorner, pins, Basis::Pattern, why);
        return;
    }
    let live = |net: NetId| {
        !c.is_power(net)
            && (c.others(net, edge).next().is_some() || !c.beyond(net, edge).is_empty())
    };
    if live(edge.a) && live(edge.b) {
        ledger.add(
            edge,
            PassiveRole::Coupling,
            Vec::new(),
            Basis::Pattern,
            names,
        );
    }
}

/// The pins of a charge pump at both ends, named alike but for a sign or a letter at the end (`C1P` and `C1N`,
/// `CP+` and `CP-`)
fn flying_pins(c: Circuit, edge: &Edge) -> Vec<PinId> {
    let stem = |pin: PinId| -> Option<String> {
        let name = c.view.board.pin(pin).name.to_uppercase();
        let stem = name.strip_suffix(['+', '-', 'P', 'N', 'M', 'A', 'B', 'H', 'L'])?;
        let base = stem.trim_end_matches(|x: char| x.is_ascii_digit() || x == '_');
        matches!(base, "C" | "CP" | "CAP" | "CF" | "CFLY" | "FLY" | "CPUMP")
            .then(|| stem.to_owned())
    };
    for a in c.chips(edge.a) {
        for b in c.chips(edge.b) {
            if c.part_of(a) == c.part_of(b) && stem(a).is_some() && stem(a) == stem(b) {
                return vec![a, b];
            }
        }
    }
    Vec::new()
}

/// Whether a diode bridge drives one end up and the other down: two cathodes of one part at one, two anodes of it
/// at the other
fn rectified(c: Circuit, edge: &Edge) -> bool {
    let bridge = |plus: NetId, minus: NetId| {
        let diodes = |net: NetId, cathode: bool| -> Vec<_> {
            c.edges(net)
                .filter(|e| e.element == Element::Diode && (if cathode { e.b } else { e.a }) == net)
                .map(|e| e.part)
                .collect()
        };
        let (up, down) = (diodes(plus, true), diodes(minus, false));
        up.len() >= 2 && down.len() >= 2 && up.iter().any(|p| down.contains(p))
    };
    bridge(edge.a, edge.b) || bridge(edge.b, edge.a)
}
