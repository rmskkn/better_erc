//! The power structure (NET-5) on top of [`crate::power`] and [`crate::feed`]: converters with their inputs,
//! outputs and enables, the voltage of each rail by every source that states one, and the parts each rail feeds.
//!
//! What a converter's pins do comes from the pin model alone; the class and the parts around the switching node
//! say which way it converts. A voltage goes on through parts that drop none: ferrites, fuses, filter inductors, net
//! ties, 0 Ω resistors and load switches, always away from what makes it. A jumper may be open or select between
//! rails, so nothing passes one.
//!
//! The statements about a rail rank in this order: the project file, the internals of a module, the part database's
//! output voltage, the part number, the feedback divider, the net's name. A passed voltage ranks just under the
//! statement it comes from.

mod channel;
mod converters;
mod passing;
#[cfg(test)]
mod tests;
mod voltages;

use crate::class::PartClasses;
use crate::feed::{Feeds, Link, LinkKind};
use crate::graph::{net_pins, part_nets};
use crate::pins::{PinUse, Pins};
use crate::power::Power;
use crate::value::Values;
use erc_model::part_data::PartEntry;
use erc_model::{Fact, Facts, NetId, NetKind, PartClass, PartId, PinId, RoleKind, View};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What a converter does
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConverterKind {
    Linear,
    Buck,
    Boost,
    BuckBoost,
    /// An inverting or isolated converter, or a switching one whose kind is not known
    Switching,
    Charger,
    LoadSwitch,
}

/// A voltage with its limits, volts
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub min: f64,
    pub nominal: f64,
    pub max: f64,
}

/// What sets a rail's voltage
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoltageBy {
    Project,
    /// The net's name
    Name,
    /// The regulator's part number or database entry
    FixedOutput(PartId),
    /// A feedback divider with the regulator's reference
    Divider(PartId),
    /// The rail in front of a link or load switch
    Passed(NetId),
}

/// A part that makes one rail from another
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Converter {
    pub part: PartId,
    pub kind: ConverterKind,
    /// The nets of its supply inputs
    pub inputs: BTreeSet<NetId>,
    /// The input its output current comes from, a bias or logic supply left out; `None` with several (a power mux)
    pub power_input: Option<NetId>,
    /// The rail it makes, behind its inductor for a switching converter
    pub output: Option<NetId>,
    pub switch_node: Option<NetId>,
    pub enable: Option<PinId>,
    pub feedback: Option<PinId>,
}

/// The power structure of a board as one variant mounts it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerTree {
    /// By part, one per output of a part with several
    pub converters: Vec<Converter>,
    /// Every statement of a rail's voltage, resolved by rank
    pub voltages: BTreeMap<NetId, Facts<(Span, VoltageBy)>>,
    /// The parts that take their supply from each rail, by the pin that does
    pub loads: BTreeMap<NetId, BTreeSet<PinId>>,
}

impl PowerTree {
    #[allow(
        clippy::too_many_arguments,
        reason = "one argument per analysis it builds on"
    )]
    pub fn of(
        view: View,
        classes: &PartClasses,
        values: &Values,
        power: &Power,
        feeds: &Feeds,
        pins: &Pins,
        data: &BTreeMap<PartId, PartEntry>,
    ) -> PowerTree {
        let src = Sources {
            view,
            classes,
            values,
            power,
            feeds,
            pins,
            data,
        };
        let converters = converters::all(src);
        let mut voltages = voltages::stated(src, &converters);
        passing::pass(src, &converters, &mut voltages);
        PowerTree {
            converters,
            voltages,
            loads: src.loads(),
        }
    }

    /// The best statement of a rail's voltage
    pub fn voltage(&self, net: NetId) -> Option<&Fact<(Span, VoltageBy)>> {
        self.voltages.get(&net)?.resolve()
    }

    /// The highest voltage the net reaches, volts
    pub fn volts_max(&self, net: NetId) -> Option<f64> {
        self.voltage(net).map(|f| f.value.0.max)
    }

    pub fn volts(&self, net: NetId) -> Option<f64> {
        self.voltage(net).map(|f| f.value.0.nominal)
    }

    /// The converter that makes a rail
    pub fn made_by(&self, net: NetId) -> Option<&Converter> {
        self.converters.iter().find(|c| c.output == Some(net))
    }

    /// The converters of a part
    pub fn of_part(&self, part: PartId) -> impl Iterator<Item = &Converter> {
        self.converters.iter().filter(move |c| c.part == part)
    }
}

/// The statements of each rail's voltage
type Voltages = BTreeMap<NetId, Facts<(Span, VoltageBy)>>;

/// The analyses the tree is read from
#[derive(Clone, Copy)]
struct Sources<'a> {
    view: View<'a>,
    classes: &'a PartClasses,
    values: &'a Values,
    power: &'a Power,
    feeds: &'a Feeds,
    pins: &'a Pins,
    data: &'a BTreeMap<PartId, PartEntry>,
}

impl Sources<'_> {
    /// The supply pins by the rail they are on: those of ICs and of modules no class is known for, and the pins
    /// the internals of a connector say take power (a fan's)
    fn loads(self) -> BTreeMap<NetId, BTreeSet<PinId>> {
        let b = self.view.board;
        let mut out: BTreeMap<NetId, BTreeSet<PinId>> = BTreeMap::new();
        for part in self.view.fitted_components() {
            let class = self.classes.get(part);
            let takes_supply = class.is_ic() || class == PartClass::Unknown;
            for pin in self.used(part, |u| u == PinUse::Supply) {
                let fed_inside = b
                    .internals
                    .role(pin)
                    .is_some_and(|r| r.kind == RoleKind::SupplyIn);
                if let Some(net) = self.live_net(pin)
                    && (takes_supply || fed_inside)
                {
                    out.entry(net).or_default().insert(pin);
                }
            }
        }
        out
    }

    /// The pins of a part with a use, in pin order
    fn used(self, part: PartId, wanted: fn(PinUse) -> bool) -> Vec<PinId> {
        self.pins.of_part(self.view, part, wanted).collect()
    }

    /// The net of a pin that is connected to something
    fn net(self, pin: PinId) -> Option<NetId> {
        let b = self.view.board;
        b.pin(pin)
            .net
            .filter(|n| b.net(*n).kind != NetKind::Unconnected)
    }

    /// The net of a pin that is connected to something other than a ground
    fn live_net(self, pin: PinId) -> Option<NetId> {
        self.net(pin).filter(|n| !self.power.is_ground(*n))
    }

    /// The nets on the other side of the fitted inductors on `net`, grounds included
    fn behind_inductors(self, net: NetId) -> BTreeSet<NetId> {
        let b = self.view.board;
        net_pins(b, net)
            .map(|p| b.pin(p).part)
            .filter(|p| self.view.fitted(*p) && self.classes.is(*p, PartClass::Inductor))
            .flat_map(|p| part_nets(b, p))
            .filter(|n| *n != net && b.net(*n).kind != NetKind::Unconnected)
            .collect()
    }

    /// Whether a link carries its rail's voltage on without a drop
    fn passes(self, link: &Link) -> bool {
        match link.kind {
            LinkKind::Ferrite | LinkKind::Fuse | LinkKind::NetTie | LinkKind::Internal => true,
            // One on a switching node is part of a converter
            LinkKind::Inductor => {
                let nodes = &self.power.switching_nodes;
                !nodes.contains(&link.a) && !nodes.contains(&link.b)
            }
            LinkKind::Resistor => link.ohms == Some(0.0),
            LinkKind::Jumper | LinkKind::Diode | LinkKind::Switch | LinkKind::Transistor => false,
        }
    }

    /// Whether two nets are one, or joined by links that pass a voltage on
    fn joined(self, a: NetId, b: NetId) -> bool {
        a == b
            || self
                .feeds
                .region([a], &|l: &Link| self.passes(l))
                .contains_key(&b)
    }
}

/// The one element of a set
fn only(set: &BTreeSet<NetId>) -> Option<NetId> {
    match set.len() {
        1 => set.first().copied(),
        _ => None,
    }
}
