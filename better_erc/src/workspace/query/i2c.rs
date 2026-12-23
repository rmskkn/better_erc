//! The I2C view: buses with their parts, addresses and pull-ups.

use super::{Named, On, Selection, Supply, stated};
use crate::workspace::ProjectName;
use erc_analysis::i2c::{BusIdx, I2cBus, Node};
use erc_analysis::i2c_address::I2cDevice;
use erc_model::{PartId, natural_cmp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// An I2C bus: a pair of SCL and SDA nets, over every board they run on
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct I2cBusRow {
    pub project: ProjectName,
    pub name: String,
    pub scl: Named,
    pub sda: Named,
    pub pull_up: Option<I2cPullUp>,
    /// Resistors to the pull-up's rail besides the pair
    pub redundant_pull_ups: Vec<Named>,
    pub nodes: Vec<I2cNode>,
    /// The other buses that are one electrical bus with it, by name
    pub joined: Vec<String>,
    /// The other buses its traffic reaches, over translators too, by name
    pub reached: Vec<String>,
}

/// The pull-up pair of a bus
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct I2cPullUp {
    pub scl: Named,
    pub sda: Named,
    /// The SCL resistor's value as written
    pub scl_value: Option<String>,
    /// The SDA resistor's value as written
    pub sda_value: Option<String>,
    pub rail: Named,
    /// The rail's nominal voltage
    pub volts: Option<f64>,
    /// Whether the rail is on in the chosen power state
    pub supply: Option<Supply>,
}

/// What a part does on a bus
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum I2cNodeKind {
    Device,
    Connector,
    TestPoint,
    /// An IC with another bus on its other side
    Translator,
    /// A FET per line to another bus
    DiscreteTranslator,
    /// A resistor, ferrite, net tie or jumper per line to another bus
    Tie,
    Unknown,
}

/// A part on a bus, or the pair of parts that join it to another one
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct I2cNode {
    pub kind: I2cNodeKind,
    /// One part, or the one on SCL and the one on SDA
    pub parts: Vec<Named>,
    /// The name of the bus on the other side
    pub other_side: Option<String>,
    /// Its addresses here, when the part data gives them
    pub device: Option<I2cDeviceRow>,
}

/// The 7-bit addresses a part answers to
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct I2cDeviceRow {
    /// Its address, when its straps settle it
    pub address: Option<u8>,
    /// The addresses its straps leave possible
    pub possible: Vec<u8>,
    /// How many addresses in a row it answers to
    pub count: u8,
    /// Addresses it shares with every part of its type
    pub shared: Vec<u8>,
    /// Document, table and page of the address
    pub doc: String,
}

impl Selection {
    /// The I2C buses with a net on a selected board, by name in natural order, each project's after the other
    pub fn i2c(&self) -> Vec<I2cBusRow> {
        let mut rows = Vec::new();
        for on in self.projects.iter().flat_map(|s| s.circuits()) {
            let buses = &on.circuit.analyses.i2c.buses;
            let mut found: Vec<I2cBusRow> = buses
                .iter()
                .enumerate()
                .filter(|(_, bus)| on.selects_net(bus.scl) || on.selects_net(bus.sda))
                .map(|(i, bus)| on.i2c_bus(i, bus))
                .collect();
            found.sort_by(|a, b| natural_cmp(&a.name, &b.name));
            rows.append(&mut found);
        }
        rows
    }
}

impl On<'_> {
    fn i2c_bus(&self, index: BusIdx, bus: &I2cBus) -> I2cBusRow {
        let i2c = &self.circuit.analyses.i2c;
        let others = |segments: &[BTreeSet<BusIdx>]| -> Vec<String> {
            let own = segments.iter().filter(|s| s.contains(&index)).flatten();
            let others: BTreeSet<BusIdx> = own.copied().filter(|i| *i != index).collect();
            others.iter().map(|i| i2c.buses[*i].name.clone()).collect()
        };
        let value = |part: PartId| {
            let value = self.circuit.view().value_text(part);
            value.and_then(stated)
        };
        I2cBusRow {
            project: self.selected.snapshot.project.clone(),
            name: bus.name.clone(),
            scl: self.net(bus.scl),
            sda: self.net(bus.sda),
            pull_up: bus.pull_up.map(|p| I2cPullUp {
                scl: self.part(p.scl),
                sda: self.part(p.sda),
                scl_value: value(p.scl),
                sda_value: value(p.sda),
                rail: self.net(p.rail),
                volts: self.circuit.analyses.power_tree.volts(p.rail),
                supply: self.supply(p.rail),
            }),
            redundant_pull_ups: bus
                .redundant_pull_ups
                .iter()
                .map(|p| self.part(*p))
                .collect(),
            nodes: bus.nodes.iter().map(|n| self.i2c_node(bus, *n)).collect(),
            joined: others(&i2c.direct_segments),
            reached: others(&i2c.same_bus_segments),
        }
    }

    fn i2c_node(&self, bus: &I2cBus, node: Node) -> I2cNode {
        let analyses = &self.circuit.analyses;
        let (kind, parts, other_side) = match node {
            Node::Device(p) => (I2cNodeKind::Device, vec![p], None),
            Node::Connector(p) => (I2cNodeKind::Connector, vec![p], None),
            Node::TestPoint(p) => (I2cNodeKind::TestPoint, vec![p], None),
            Node::Unknown(p) => (I2cNodeKind::Unknown, vec![p], None),
            Node::Translator { part, other_side } => {
                (I2cNodeKind::Translator, vec![part], Some(other_side))
            }
            Node::DiscreteTranslator {
                scl_fet,
                sda_fet,
                other_side,
                ..
            } => (
                I2cNodeKind::DiscreteTranslator,
                vec![scl_fet, sda_fet],
                Some(other_side),
            ),
            Node::Tie {
                scl_tie,
                sda_tie,
                other_side,
            } => (I2cNodeKind::Tie, vec![scl_tie, sda_tie], Some(other_side)),
        };
        let here = |d: &&I2cDevice| d.scl == bus.scl && d.sda == bus.sda && parts.contains(&d.part);
        I2cNode {
            kind,
            device: analyses
                .i2c_devices
                .iter()
                .find(here)
                .map(|d| I2cDeviceRow {
                    address: d.address(),
                    possible: d.possible.iter().copied().collect(),
                    count: d.count,
                    shared: d.shared.clone(),
                    doc: d.doc.clone(),
                }),
            parts: parts.into_iter().map(|p| self.part(p)).collect(),
            other_side: other_side.map(|i| analyses.i2c.buses[i].name.clone()),
        }
    }
}
