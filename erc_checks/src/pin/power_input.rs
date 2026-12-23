//! What a power input of the board is, for `PIN-1`, `PIN-5`, `PIN-12` and `PIN-17`: the connector or battery pins that
//! bring a supply in, told apart from those the board feeds itself and from headers that pass a supply on.
//!
//! A battery, a barrel jack and a USB port other than a Type-A receptacle are there to bring power in: each is an
//! input unless a supply made on the board feeds its net. Any other connector is one only when its rail leads to a
//! converter, nothing on the board feeds the rail in any way, and it is not a second connector further along another
//! input. A rail that another board regulates is therefore no input here.

use super::{Port, loads_on, ports};
use crate::Ctx;
use erc_analysis::conduction::Element;
use erc_analysis::connector::is_plug;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::ConverterKind;
use erc_model::class::{ConnectorKind, RegulatorKind};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// A connector's or battery's pins that bring a supply in
#[derive(Clone, Debug)]
pub(crate) struct PowerInput {
    pub port: Port,
    pub kind: InputKind,
    /// The nets its power gets to, each with the parts on the way
    pub reached: BTreeMap<NetId, Vec<PartId>>,
    /// The parts between it and the nearest load
    distance: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InputKind {
    Battery,
    Barrel,
    Usb,
    TerminalBlock,
    /// A header or a connector of another or no stated kind
    Other,
}

impl InputKind {
    fn of(cx: &Ctx, part: PartId) -> InputKind {
        let kind = match cx.classes().get(part) {
            PartClass::Battery => return InputKind::Battery,
            PartClass::Connector { kind: Some(kind) } => kind,
            _ => return InputKind::Other,
        };
        match kind {
            ConnectorKind::Barrel => InputKind::Barrel,
            ConnectorKind::TerminalBlock => InputKind::TerminalBlock,
            ConnectorKind::UsbB | ConnectorKind::UsbMicro | ConnectorKind::UsbC => InputKind::Usb,
            ConnectorKind::UsbA if is_plug(cx.board(), part) => InputKind::Usb,
            _ => InputKind::Other,
        }
    }

    /// Whether such a part is there to bring power in
    fn is_supply(self) -> bool {
        matches!(
            self,
            InputKind::Battery | InputKind::Barrel | InputKind::Usb
        )
    }
}

/// Whether a link carries a supply on: every part but a resistor above [`MAX_FEED_OHMS`]
pub(super) fn carries(l: &Link) -> bool {
    l.kind != LinkKind::Resistor || l.ohms.is_some_and(|o| o <= MAX_FEED_OHMS)
}

/// Whether a link carries a supply on whatever a switch, transistor or jumper is set to
pub(super) fn always_carries(l: &Link) -> bool {
    carries(l)
        && !matches!(
            l.kind,
            LinkKind::Transistor | LinkKind::Switch | LinkKind::Jumper
        )
}

/// The power inputs of the board, by part and net
pub(crate) fn power_inputs(cx: &Ctx) -> Vec<PowerInput> {
    let made = made_on_board(cx);
    let fed = cx.feeds().reach(made.iter().copied(), &carries);
    let always_fed = cx.feeds().reach(made, &always_carries);
    let found: Vec<PowerInput> = ports(cx)
        .into_iter()
        .filter_map(|(port, _)| power_input(cx, port, &fed, &always_fed))
        .collect();
    let passed_on: Vec<bool> = found
        .iter()
        .map(|p| found.iter().any(|other| passes_on(other, p)))
        .collect();
    found
        .into_iter()
        .zip(passed_on)
        .filter(|(_, passed_on)| !passed_on)
        .map(|(input, _)| input)
        .collect()
}

/// The terminal blocks that bring a supply in on one of `nets`
pub(crate) fn terminal_blocks(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    power_inputs(cx)
        .into_iter()
        .filter(|i| i.kind == InputKind::TerminalBlock && nets.contains(&i.port.net))
        .map(|i| i.port.part)
        .collect()
}

/// The nets a supply is made on: the outputs of converters, load switches and other parts with a power output. A
/// charger's is the battery it charges, and an analog switch only passes a voltage on.
fn made_on_board(cx: &Ctx) -> BTreeSet<NetId> {
    let charger = |p: PartId| {
        cx.classes().get(p)
            == PartClass::Regulator {
                kind: Some(RegulatorKind::Charger),
            }
    };
    let converted = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| c.kind != ConverterKind::Charger)
        .filter_map(|c| c.output);
    let driven = cx
        .feeds()
        .sources
        .iter()
        .filter(|(net, _)| !cx.power().switching_nodes.contains(*net))
        .filter(|(_, sources)| {
            sources.iter().any(|s| match s.kind {
                SourceKind::Regulator => !charger(s.part),
                SourceKind::LoadSwitch => true,
                SourceKind::PowerOut => cx.classes().get(s.part) != PartClass::AnalogSwitch,
                SourceKind::Connector | SourceKind::Battery => false,
            })
        })
        .map(|(net, _)| *net);
    converted.chain(driven).collect()
}

/// The input a port is, `None` when it is none; `fed` are the nets a supply made on the board gets to, `always_fed`
/// those it gets to without a transistor, switch or jumper
fn power_input(
    cx: &Ctx,
    port: Port,
    fed: &BTreeMap<NetId, Vec<PartId>>,
    always_fed: &BTreeMap<NetId, Vec<PartId>>,
) -> Option<PowerInput> {
    let feeds = cx.feeds();
    let kind = InputKind::of(cx, port.part);
    let has_load = |nets: &BTreeMap<NetId, Vec<PartId>>| nets.keys().any(|n| draws(cx, *n));
    let reached = feeds.reach([port.net], &carries);
    let is_input = if kind.is_supply() {
        // Behind a transistor from an on-board rail: a port the board switches on, unless a load sits on its side
        !always_fed.contains_key(&port.net)
            && (!fed.contains_key(&port.net) || has_load(&feeds.reach([port.net], &always_carries)))
    } else {
        !fed.contains_key(&port.net) && reached.keys().any(|n| feeds_converter(cx, *n))
    };
    if !is_input || alternating(cx, port.net) {
        return None;
    }
    let distance = reached
        .iter()
        .filter(|(n, _)| draws(cx, **n))
        .map(|(_, path)| path.len())
        .min()?;
    Some(PowerInput {
        port,
        kind,
        reached,
        distance,
    })
}

/// Whether `p` is a connector further along the supply that `from` brings in
fn passes_on(from: &PowerInput, p: &PowerInput) -> bool {
    if from.port.part == p.port.part || p.kind.is_supply() || p.kind == InputKind::TerminalBlock {
        return false;
    }
    from.reached.contains_key(&p.port.net)
        && (from.kind.is_supply() || (from.port.net != p.port.net && from.distance > p.distance))
}

/// The pins on `net` that take a supply, those of connectors and batteries left out
pub(super) fn loads(cx: &Ctx, net: NetId) -> BTreeSet<PinId> {
    let brings_power = |p: &PinId| {
        let class = cx.classes().get(cx.board().pin(*p).part);
        class.is_connector() || class == PartClass::Battery
    };
    let by_use = cx.power_tree().loads.get(&net).into_iter().flatten();
    loads_on(cx, [net])
        .into_iter()
        .chain(by_use.copied())
        .filter(|p| !brings_power(p))
        .collect()
}

fn draws(cx: &Ctx, net: NetId) -> bool {
    !loads(cx, net).is_empty()
}

/// Whether a converter takes its supply from `net`: one of the power tree, or a part with a switching node
fn feeds_converter(cx: &Ctx, net: NetId) -> bool {
    loads(cx, net).into_iter().any(|pin| {
        let part = cx.board().pin(pin).part;
        cx.power_tree()
            .of_part(part)
            .any(|c| c.kind != ConverterKind::LoadSwitch)
            || cx
                .pins()
                .of_part(cx.view(), part, |u| u == PinUse::SwitchNode)
                .next()
                .is_some()
    })
}

/// Whether `net` is an AC input of a diode bridge: one diode takes current from it, another gives it current
fn alternating(cx: &Ctx, net: NetId) -> bool {
    let diodes = || {
        cx.conduction()
            .edges_at(net)
            .filter(|e| e.element == Element::Diode)
    };
    diodes().any(|e| e.a == net) && diodes().any(|e| e.b == net && !cx.power().is_ground(e.a))
}
