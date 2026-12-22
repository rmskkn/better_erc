//! The converters of a board: which parts are one, how many outputs each has, which rail every output makes and which
//! of the part's pins belong to it.

use super::channel::{Channel, Stage, names_output, names_power_input};
use super::{Converter, ConverterKind, Sources, only};
use crate::divider::is_feedback_pin;
use crate::feed::{Link, LinkKind};
use crate::pins::PinUse;
use erc_model::class::RegulatorKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The largest current-sense resistor between a converter's inductor and the rail it makes, ohms
const SENSE_OHMS_MAX: f64 = 0.1;

pub(super) fn all(src: Sources) -> Vec<Converter> {
    src.view
        .fitted_components()
        .flat_map(|part| of_part(src, part))
        .collect()
}

/// A part's pins by what they do in a converter
struct Roles {
    supply: Vec<PinId>,
    output: Vec<PinId>,
    switch: Vec<PinId>,
    enable: Vec<PinId>,
    feedback: Vec<PinId>,
    bootstrap: bool,
}

impl Roles {
    fn of(src: Sources, part: PartId) -> Roles {
        let mut enable = src.used(part, |u| matches!(u, PinUse::Enable { .. }));
        if enable.is_empty() {
            // A regulator's shutdown pin is what turns it on
            enable = src.used(part, |u| matches!(u, PinUse::Standby { .. }));
        }
        Roles {
            supply: src.used(part, |u| u == PinUse::Supply),
            output: src.used(part, |u| u == PinUse::PowerOutput),
            switch: src.used(part, |u| u == PinUse::SwitchNode),
            enable,
            feedback: src.used(part, |u| u == PinUse::Feedback),
            bootstrap: !src.used(part, |u| u == PinUse::Bootstrap).is_empty(),
        }
    }
}

/// What is known of a converter before its circuit is read
#[derive(Clone, Copy)]
enum Family {
    Regulator(Option<RegulatorKind>),
    LoadSwitch,
}

/// One output of a part: its switching nodes, two for a buck-boost stage with the inductor between them, and the net
/// of its output pins
#[derive(Default)]
struct Output {
    switch: Vec<NetId>,
    pin_net: Option<NetId>,
    channel: Channel,
}

fn of_part(src: Sources, part: PartId) -> Vec<Converter> {
    let roles = Roles::of(src, part);
    let Some(family) = family(src, part, &roles) else {
        return Vec::new();
    };
    let mut outputs = switching_outputs(src, &roles);
    let charger = matches!(family, Family::Regulator(Some(RegulatorKind::Charger)));
    add_output_pins(src, &roles, charger, &mut outputs);
    if outputs.is_empty() {
        outputs.push(Output::default());
    }
    let found = (0..outputs.len())
        .map(|i| converter(src, part, family, &roles, &outputs, i))
        .collect();
    merge_phases(found)
}

/// Whether a part converts or switches a supply: by its class, else by its library (`Regulator_Switching`), else by
/// an inductor on its switching node together with a feedback or output pin
fn family(src: Sources, part: PartId, roles: &Roles) -> Option<Family> {
    match src.classes.get(part) {
        PartClass::Regulator { kind } => Some(Family::Regulator(kind)),
        PartClass::LoadSwitch => Some(Family::LoadSwitch),
        PartClass::Ic | PartClass::Unknown => {
            let library = library(src, part);
            let converts = roles
                .switch
                .iter()
                .filter_map(|p| src.live_net(*p))
                .any(|n| !src.behind_inductors(n).is_empty())
                && !(roles.feedback.is_empty() && roles.output.is_empty());
            if library.contains("REGULATOR_LINEAR") {
                Some(Family::Regulator(Some(RegulatorKind::Ldo)))
            } else if switching_library(&library) || converts {
                Some(Family::Regulator(None))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The library a part's symbol is from, upper case
fn library(src: Sources, part: PartId) -> String {
    let id = &src.view.board.part(part).lib_id;
    id.split(':').next().unwrap_or(id).to_uppercase()
}

fn switching_library(library: &str) -> bool {
    library.contains("REGULATOR_SWITCHING") || library.contains("CONVERTER_DCDC")
}

/// One output per switching node, and one for two nodes with an inductor between them
fn switching_outputs(src: Sources, roles: &Roles) -> Vec<Output> {
    let mut outputs: Vec<Output> = Vec::new();
    for pin in &roles.switch {
        let Some(net) = src.live_net(*pin) else {
            continue;
        };
        if outputs.iter().any(|o| o.switch.contains(&net)) {
            continue;
        }
        let across = src.behind_inductors(net);
        if let Some(o) = outputs
            .iter_mut()
            .find(|o| o.switch.iter().any(|s| across.contains(s)))
        {
            o.switch.push(net);
            continue;
        }
        let mut channel = Channel::read(&src.view.board.pin(*pin).name);
        channel.stage = Some(Stage::Switching);
        outputs.push(Output {
            switch: vec![net],
            pin_net: None,
            channel,
        });
    }
    outputs
}

/// Adds the output pins: to the switching output they belong to, else as outputs of their own. A power output not
/// named as one (`VCC`) beside a switching node or a named output is the part's internal supply; a charger's are its
/// system rail and its battery.
fn add_output_pins(src: Sources, roles: &Roles, charger: bool, outputs: &mut Vec<Output>) {
    let b = src.view.board;
    let switching = outputs.len();
    let named = |p: PinId| names_output(&b.pin(p).name);
    let every = charger || (switching == 0 && !roles.output.iter().any(|p| named(*p)));
    let mut pins: Vec<(NetId, Channel)> = Vec::new();
    for pin in roles.output.iter().copied().filter(|p| every || named(*p)) {
        if let Some(net) = src.live_net(pin)
            && !pins.iter().any(|(n, _)| *n == net)
        {
            pins.push((net, Channel::read(&b.pin(pin).name)));
        }
    }
    let shared = pins.iter().filter(|(_, c)| c.is_shared()).count();
    let alone = pins.len() == 1;
    for (net, mut channel) in pins {
        let stages = &outputs[..switching];
        let behind = stages.iter().position(|o| {
            o.switch
                .iter()
                .any(|s| src.behind_inductors(*s).contains(&net))
        });
        let mut same = (0..switching).filter(|i| stages[*i].channel.is(&channel));
        let by_name = same.next().filter(|_| same.next().is_none());
        let sole = switching == 1 && (alone || (channel.is_shared() && shared == 1));
        if let Some(i) = behind.or(by_name).or(sole.then_some(0)) {
            outputs[i].pin_net.get_or_insert(net);
        } else if switching == 0 || charger || !channel.is_shared() {
            if switching > 0 {
                channel.stage = Some(Stage::Linear);
            }
            outputs.push(Output {
                switch: Vec::new(),
                pin_net: Some(net),
                channel,
            });
        }
    }
}

fn converter(
    src: Sources,
    part: PartId,
    family: Family,
    roles: &Roles,
    outputs: &[Output],
    i: usize,
) -> Converter {
    let out = &outputs[i];
    let (mut inputs, power_input) = inputs(src, &roles.supply, outputs, i);
    let (output, kind) = match family {
        Family::LoadSwitch => (out.pin_net, ConverterKind::LoadSwitch),
        Family::Regulator(kind) if out.switch.is_empty() => {
            let beside_switching = outputs.iter().any(|o| !o.switch.is_empty());
            (
                out.pin_net,
                direct_kind(src, part, roles, kind, beside_switching),
            )
        }
        Family::Regulator(kind) => switched(src, part, out, power_input, kind),
    };
    // A bias input fed back from the output
    if let Some(net) = output {
        inputs.remove(&net);
    }
    Converter {
        part,
        kind,
        inputs,
        power_input: power_input.filter(|n| Some(*n) != output),
        output,
        switch_node: out.switch.first().copied(),
        enable: one_pin(src, &paired(src, &roles.enable, outputs, i)),
        feedback: feedback_pin(src, &own_pins(src, &roles.feedback, outputs, i)),
    }
}

/// The kind of an output with no switching node on the board
fn direct_kind(
    src: Sources,
    part: PartId,
    roles: &Roles,
    kind: Option<RegulatorKind>,
    beside_switching: bool,
) -> ConverterKind {
    match kind {
        Some(RegulatorKind::Charger) => ConverterKind::Charger,
        _ if beside_switching => ConverterKind::Linear,
        Some(k) => kind_of(k),
        None if switching_library(&library(src, part))
            || has_frequency(src, part)
            || roles.bootstrap
            || !roles.switch.is_empty() =>
        {
            ConverterKind::Switching
        }
        None => ConverterKind::Linear,
    }
}

/// Whether the part data gives a switching frequency: a controller with its transistor outside has no switching pin
fn has_frequency(src: Sources, part: PartId) -> bool {
    let entry = src.data.get(&part);
    entry.is_some_and(|e| e.data.figures.contains_key("frequency"))
}

fn kind_of(kind: RegulatorKind) -> ConverterKind {
    match kind {
        RegulatorKind::Ldo => ConverterKind::Linear,
        RegulatorKind::Buck => ConverterKind::Buck,
        RegulatorKind::Boost => ConverterKind::Boost,
        RegulatorKind::BuckBoost => ConverterKind::BuckBoost,
        RegulatorKind::Charger => ConverterKind::Charger,
    }
}

/// The rail a switching output makes and its kind, by what its inductor and diode connect to
fn switched(
    src: Sources,
    part: PartId,
    out: &Output,
    power_input: Option<NetId>,
    kind: Option<RegulatorKind>,
) -> (Option<NetId>, ConverterKind) {
    let stated = kind.filter(|k| *k != RegulatorKind::Ldo);
    let or = |found: ConverterKind| stated.map_or(found, kind_of);
    let [node] = out.switch[..] else {
        return (out.pin_net, or(ConverterKind::BuckBoost));
    };
    let behind = src.behind_inductors(node);
    let Some(far) = only(&behind) else {
        return (out.pin_net, or(ConverterKind::Switching));
    };
    if src.power.is_ground(far) {
        return (inverted(src, part, node), ConverterKind::Switching);
    }
    let from_input = power_input.is_some_and(|i| src.joined(i, far));
    if stated != Some(RegulatorKind::Buck) {
        let rectified = diode_ends(src, node, |l| l.other(node))
            .filter(|k| *k != far && Some(*k) != power_input);
        let own_pin = out
            .pin_net
            .filter(|o| !src.joined(far, *o) && rail_behind(src, far) != *o);
        if let Some(rail) = rectified.or(own_pin) {
            return (Some(rail), or(ConverterKind::Boost));
        }
        if from_input || stated == Some(RegulatorKind::Boost) {
            return (None, or(ConverterKind::Switching));
        }
    }
    let output = (!from_input).then(|| rail_behind(src, far));
    (output, or(ConverterKind::Buck))
}

/// The negative rail of a converter with its inductor to ground: the one a buck regulator's own ground pins sit on,
/// else the anode of the diode into the switching node
fn inverted(src: Sources, part: PartId, node: NetId) -> Option<NetId> {
    let own: BTreeSet<NetId> = src
        .used(part, |u| u == PinUse::Ground)
        .into_iter()
        .filter_map(|p| src.net(p))
        .collect();
    only(&own)
        .filter(|n| !src.power.is_ground(*n))
        .or_else(|| diode_ends(src, node, |l| (l.forward == Some(node)).then_some(l.a)))
}

/// The one net that `end` picks from the diodes on a switching node
fn diode_ends(src: Sources, node: NetId, end: impl Fn(&Link) -> Option<NetId>) -> Option<NetId> {
    let ends: BTreeSet<NetId> = src
        .feeds
        .links_at(node)
        .filter(|l| l.kind == LinkKind::Diode)
        .filter_map(end)
        .collect();
    only(&ends)
}

/// The rail behind an inductor: its far net, or the rail one current-sense resistor or link further when that net is
/// no rail itself
fn rail_behind(src: Sources, far: NetId) -> NetId {
    if src.power.is_rail(far) {
        return far;
    }
    let sense = |l: &Link| {
        l.kind == LinkKind::Resistor && l.ohms.is_some_and(|r| r > 0.0 && r <= SENSE_OHMS_MAX)
    };
    let next: BTreeSet<NetId> = src
        .feeds
        .links_at(far)
        .filter(|l| src.passes(l) || sense(l))
        .filter_map(|l| l.other(far))
        .filter(|n| src.power.is_rail(*n))
        .collect();
    only(&next).unwrap_or(far)
}

/// The pins that belong to output `i` alone: all of them on a part with one output, else those whose name states its
/// channel and no other's
fn own_pins(src: Sources, pins: &[PinId], outputs: &[Output], i: usize) -> Vec<PinId> {
    if outputs.len() == 1 {
        return pins.to_vec();
    }
    pins.iter()
        .copied()
        .filter(|p| {
            let channel = Channel::read(&src.view.board.pin(*p).name);
            let mut fitting = (0..outputs.len()).filter(|o| channel.is(&outputs[*o].channel));
            fitting.next() == Some(i) && fitting.next().is_none()
        })
        .collect()
}

/// The pins of output `i`, else the ones all outputs share
fn paired(src: Sources, pins: &[PinId], outputs: &[Output], i: usize) -> Vec<PinId> {
    let own = own_pins(src, pins, outputs, i);
    if own.is_empty() {
        shared_pins(src, pins)
    } else {
        own
    }
}

fn shared_pins(src: Sources, pins: &[PinId]) -> Vec<PinId> {
    pins.iter()
        .copied()
        .filter(|p| Channel::read(&src.view.board.pin(*p).name).is_shared())
        .collect()
}

/// The supply nets of output `i`, and the one its output current comes from
fn inputs(
    src: Sources,
    supply: &[PinId],
    outputs: &[Output],
    i: usize,
) -> (BTreeSet<NetId>, Option<NetId>) {
    let nets = |pins: &[PinId]| -> BTreeSet<NetId> {
        pins.iter().filter_map(|p| src.live_net(*p)).collect()
    };
    let every = nets(supply);
    let single = only(&every);
    if single.is_some() {
        return (every, single);
    }
    let own = own_pins(src, supply, outputs, i);
    let mut all = own.clone();
    if outputs.len() > 1 {
        all.extend(shared_pins(src, supply));
    }
    let power = |pins: &[PinId]| -> Vec<PinId> {
        pins.iter()
            .copied()
            .filter(|p| names_power_input(&src.view.board.pin(*p).name))
            .collect()
    };
    let carrying = [power(&own), power(&all), all.clone()]
        .into_iter()
        .find(|pins| !pins.is_empty())
        .unwrap_or_default();
    (nets(&all), only(&nets(&carrying)))
}

/// The one pin of several candidates, or the first of several on one net
fn one_pin(src: Sources, pins: &[PinId]) -> Option<PinId> {
    let b = src.view.board;
    let first = *pins.first()?;
    pins.iter()
        .all(|p| b.pin(*p).net == b.pin(first).net)
        .then_some(first)
}

/// The pin that takes the divided output: `FB` before a pin that watches the output itself (`VOS`)
fn feedback_pin(src: Sources, pins: &[PinId]) -> Option<PinId> {
    let divided: Vec<PinId> = pins
        .iter()
        .copied()
        .filter(|p| is_feedback_pin(&src.view.board.pin(*p).name))
        .collect();
    one_pin(src, if divided.is_empty() { pins } else { &divided })
}

/// The phases of a part that make the same rail as one converter
fn merge_phases(found: Vec<Converter>) -> Vec<Converter> {
    let mut out: Vec<Converter> = Vec::new();
    for c in found {
        let twin = out
            .iter()
            .position(|o| o.output.is_some() && o.output == c.output);
        let Some(i) = twin else {
            out.push(c);
            continue;
        };
        let first = &mut out[i];
        first.inputs.extend(c.inputs);
        first.power_input = first.power_input.filter(|n| Some(*n) == c.power_input);
        first.enable = first.enable.filter(|p| Some(*p) == c.enable);
        first.feedback = first.feedback.or(c.feedback);
    }
    out
}
