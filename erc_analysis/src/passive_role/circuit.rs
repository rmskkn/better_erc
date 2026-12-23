//! The analyses the roles are read from, and the questions the rules ask of a net

use crate::analog::{is_analog_input, is_setting_pin};
use crate::class::PartClasses;
use crate::conduction::{Conduction, Edge, Element};
use crate::feed::Feeds;
use crate::graph::net_pins;
use crate::pins::{PinUse, Pins};
use crate::power::Power;
use crate::power_tree::PowerTree;
use crate::value::Values;
use erc_model::part_data::{McuPins, PartEntry};
use erc_model::{NetId, PartClass, PartId, PinId, View};
use std::collections::{BTreeMap, BTreeSet};

/// What [`PassiveRoles::of`](super::PassiveRoles::of) reads: the board as one variant mounts it, with its analyses
#[derive(Clone, Copy)]
pub struct Circuit<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    pub power: &'a Power,
    pub feeds: &'a Feeds,
    pub pins: &'a Pins,
    pub tree: &'a PowerTree,
    pub conduction: &'a Conduction,
    pub data: &'a BTreeMap<PartId, PartEntry>,
    pub mcu: &'a McuPins,
}

impl<'a> Circuit<'a> {
    pub(super) fn part_of(self, pin: PinId) -> PartId {
        self.view.board.pin(pin).part
    }

    pub(super) fn class_at(self, pin: PinId) -> PartClass {
        self.classes.get(self.part_of(pin))
    }

    pub(super) fn name(self, net: NetId) -> &'a str {
        &self.view.board.net(net).name
    }

    pub(super) fn designator(self, part: PartId) -> &'a str {
        &self.view.board.part(part).designator
    }

    /// `U1.FB`, or `U1.3` for a pin without a name
    pub(super) fn pin_label(self, pin: PinId) -> String {
        let inst = self.view.board.pin(pin);
        let name = if inst.name.is_empty() || inst.name == "~" {
            &inst.number
        } else {
            &inst.name
        };
        format!("{}.{name}", self.designator(inst.part))
    }

    pub(super) fn is_power(self, net: NetId) -> bool {
        self.power.is_power_net(net)
    }

    /// The pins of fitted parts on a net
    pub(super) fn pins_on(self, net: NetId) -> impl Iterator<Item = PinId> + 'a {
        let view = self.view;
        net_pins(view.board, net).filter(move |p| view.fitted(view.board.pin(*p).part))
    }

    /// The pins on a net with one of some uses
    pub(super) fn used(self, net: NetId, uses: &[PinUse]) -> Vec<PinId> {
        self.pins_on(net)
            .filter(|p| self.pins.what(*p).is_some_and(|u| uses.contains(&u)))
            .collect()
    }

    /// The pins of ICs on a net, and of parts whose class is not known
    pub(super) fn chips(self, net: NetId) -> Vec<PinId> {
        self.pins_on(net)
            .filter(|p| {
                let class = self.class_at(*p);
                class.is_ic() || class == PartClass::Unknown
            })
            .collect()
    }

    pub(super) fn connectors(self, net: NetId) -> Vec<PinId> {
        self.pins_on(net)
            .filter(|p| self.class_at(*p).is_connector())
            .collect()
    }

    /// The gates and bases on a net
    pub(super) fn gates(self, net: NetId) -> Vec<PinId> {
        self.used(net, &[PinUse::Gate, PinUse::Base])
    }

    pub(super) fn edges(self, net: NetId) -> impl Iterator<Item = &'a Edge> {
        self.conduction.edges_at(net)
    }

    /// The other passives and channels at a net
    pub(super) fn others(self, net: NetId, edge: &'a Edge) -> impl Iterator<Item = &'a Edge> {
        self.edges(net).filter(move |e| !same(e, edge))
    }

    /// The pins on a net that are no pin of the passive `edge` belongs to, test points left out
    pub(super) fn beyond(self, net: NetId, edge: &Edge) -> Vec<PinId> {
        self.pins_on(net)
            .filter(|p| self.part_of(*p) != edge.part && self.class_at(*p) != PartClass::TestPoint)
            .collect()
    }

    /// Whether a net is a converter's switching node
    pub(super) fn switches(self, net: NetId) -> bool {
        !self.is_power(net)
            && (self.power.switching_nodes.contains(&net)
                || !self.used(net, &[PinUse::SwitchNode]).is_empty())
    }

    /// Whether an ADC reads a pin: an analog input that is no amplifier's, by its use or its name, or an MCU pin
    /// that can be one. The last is a guess: the firmware decides.
    pub(super) fn adc(self, pin: PinId) -> bool {
        let class = self.class_at(pin);
        if matches!(class, PartClass::Opamp | PartClass::Comparator) {
            return false;
        }
        let can_be = self.mcu.pins.get(&pin).is_some_and(|m| {
            m.signals
                .iter()
                .any(|s| s.peripheral.starts_with("ADC") && s.signal.starts_with("IN"))
        });
        let name = &self.view.board.pin(pin).name;
        match self.pins.what(pin) {
            Some(PinUse::AnalogInput) => true,
            Some(PinUse::Gpio) => can_be,
            None => can_be || (class.is_ic() && is_analog_input(name) && !is_setting_pin(name)),
            _ => false,
        }
    }

    /// The pins of chips on a net that have one of `words` as a part of their name (`SS/TR` has `SS`)
    pub(super) fn named(self, net: NetId, words: &[&str]) -> Vec<PinId> {
        self.chips(net)
            .into_iter()
            .filter(|p| {
                self.view
                    .board
                    .pin(*p)
                    .name
                    .to_uppercase()
                    .split(['/', '_', ' '])
                    .any(|w| words.contains(&w))
            })
            .collect()
    }

    /// Whether the board reads a passive in this channel; the windings of a transformer are none
    pub(super) fn is_passive(self, edge: &Edge) -> bool {
        match edge.element {
            Element::Resistor(_) | Element::Capacitor(_) | Element::Ferrite => true,
            Element::Inductor => self.classes.get(edge.part) != PartClass::Transformer,
            _ => false,
        }
    }

    /// The fitted passives: by their class, and the chokes that only their windings show
    pub(super) fn passives(self) -> BTreeSet<PartId> {
        let by_class = self.view.fitted_components().filter(|p| {
            let class = self.classes.get(*p);
            class.is_resistor()
                || class.is_thermistor()
                || class.is_capacitor()
                || matches!(class, PartClass::Inductor | PartClass::FerriteBead)
        });
        let by_edge = self
            .conduction
            .edges
            .iter()
            .filter(|e| self.is_passive(e))
            .map(|e| e.part);
        by_class.chain(by_edge).collect()
    }
}

/// Whether two edges are the same element of one part
pub(super) fn same(a: &Edge, b: &Edge) -> bool {
    a.part == b.part && a.pins == b.pins
}

/// The resistance of a resistor, ohms, when its value reads
pub(super) fn ohms(edge: &Edge) -> Option<f64> {
    match edge.element {
        Element::Resistor(ohms) => ohms,
        _ => None,
    }
}

pub(super) fn is_resistor(edge: &Edge) -> bool {
    matches!(edge.element, Element::Resistor(_))
}

pub(super) fn is_capacitor(edge: &Edge) -> bool {
    matches!(edge.element, Element::Capacitor(_))
}
