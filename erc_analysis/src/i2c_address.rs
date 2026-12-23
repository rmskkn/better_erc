//! The addresses of the parts on the I2C buses (NET-11): each part's from the part database and what its strap pins
//! are connected to, and which buses are one to every address.
//!
//! A strap pin is read from its net: a rail, a ground, the part's own SDA or SCL, one resistor to any of these, or
//! nothing. A pin that anything else could set (a controller, a jumper, two resistors) is not read, and the part then
//! has a set of possible addresses.

use crate::access::is_series;
use crate::class::{PartClass, PartClasses};
use crate::graph::net_pins;
use crate::i2c::{BusIdx, I2cBuses, Node, UnionFind};
use crate::pins::{Drive, PinUse, Pins, named_pins};
use crate::power::Power;
use crate::value::{Values, format_si};
use erc_model::part_data::{AddressStrap, PartEntry, PullSide};
use erc_model::{NetId, PartId, PinId, Provenance, Unit, View};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// How far a strap's resistor may be from the datasheet's value, as a fraction of it: the nearest E24 value of an E96
/// one passes, the next entry of a table does not
const RESISTOR_TOLERANCE: f64 = 0.05;

/// What a strap pin is connected to
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Connection {
    Low,
    High,
    Open,
    /// The part's own SDA
    Sda,
    /// The part's own SCL
    Scl,
    /// A resistor to ground, in ohms
    Resistor(f64),
}

impl fmt::Display for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Connection::Low => f.write_str("low"),
            Connection::High => f.write_str("high"),
            Connection::Open => f.write_str("open"),
            Connection::Sda => f.write_str("on SDA"),
            Connection::Scl => f.write_str("on SCL"),
            Connection::Resistor(ohms) => {
                write!(f, "{} to ground", format_si(*ohms, Unit::Ohm))
            }
        }
    }
}

/// A strap pin and its connection; `None` where the design does not settle it, or the datasheet lists no address for
/// the connection
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrapPin {
    pub pin: PinId,
    pub connection: Option<Connection>,
}

/// A part that answers on an I2C bus
#[derive(Clone, Debug, PartialEq)]
pub struct I2cDevice {
    pub part: PartId,
    pub scl: NetId,
    pub sda: NetId,
    /// The addresses its straps leave possible, one when all are read
    pub possible: BTreeSet<u8>,
    /// How many addresses in a row it answers to, from its own address on
    pub count: u8,
    /// Addresses it shares with every part of its type
    pub shared: Vec<u8>,
    pub straps: Vec<StrapPin>,
    pub source: Provenance,
    /// Document, table and page of the address
    pub doc: String,
}

impl I2cDevice {
    /// Its address, when the straps settle it
    pub fn address(&self) -> Option<u8> {
        match self.possible.len() {
            1 => self.possible.first().copied(),
            _ => None,
        }
    }

    /// Whether `address` is certainly one of its own
    pub fn owns(&self, address: u8) -> bool {
        self.address()
            .is_some_and(|first| (first..first.saturating_add(self.count)).contains(&address))
    }

    /// Whether it certainly answers at `address`, its own or a shared one
    pub fn answers(&self, address: u8) -> bool {
        self.owns(address) || self.shared.contains(&address)
    }
}

/// What the addresses are read from
#[derive(Clone, Copy)]
pub struct AddressInputs<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    pub power: &'a Power,
    pub pins: &'a Pins,
    pub data: &'a BTreeMap<PartId, PartEntry>,
    pub i2c: &'a I2cBuses,
}

impl AddressInputs<'_> {
    /// The fitted parts whose address the part database gives, with SCL and SDA connected
    pub fn devices(&self) -> Vec<I2cDevice> {
        self.view
            .fitted_components()
            .filter_map(|part| self.device(part))
            .collect()
    }

    fn device(&self, part: PartId) -> Option<I2cDevice> {
        let entry = self.data.get(&part)?;
        let data = entry.data.i2c.as_ref()?;
        let scl = self.net_of(part, "SCL")?;
        let sda = self.net_of(part, "SDA")?;
        let mut possible = BTreeSet::from([data.address]);
        let mut straps = Vec::new();
        for strap in &data.straps {
            let pins = named_pins(self.view, part, std::slice::from_ref(&strap.pin));
            let connection = self.common_connection(&pins, scl, sda);
            let share = connection.and_then(|c| self.share(strap, c, &pins));
            straps.extend(pins.iter().map(|pin| StrapPin {
                pin: *pin,
                connection: connection.filter(|_| share.is_some()),
            }));
            let shares: Vec<u8> = match share {
                Some(share) => vec![share],
                None => strap.shares().collect(),
            };
            possible = possible
                .iter()
                .flat_map(|base| shares.iter().map(move |share| base.saturating_add(*share)))
                .collect();
        }
        Some(I2cDevice {
            part,
            scl,
            sda,
            possible,
            count: data.count,
            shared: data.shared.clone(),
            straps,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
            doc: data.doc.clone(),
        })
    }

    /// The one net of the pins a datasheet calls `name`
    pub fn net_of(&self, part: PartId, name: &str) -> Option<NetId> {
        let nets: BTreeSet<NetId> = named_pins(self.view, part, &[name.to_owned()])
            .into_iter()
            .filter_map(|pin| self.view.board.pin(pin).net)
            .collect();
        match nets.len() {
            1 => nets.first().copied(),
            _ => None,
        }
    }

    /// The connection all of `pins` have
    fn common_connection(&self, pins: &[PinId], scl: NetId, sda: NetId) -> Option<Connection> {
        let mut connections = pins.iter().map(|pin| self.connection(*pin, scl, sda));
        let first = connections.next()??;
        connections.all(|c| c == Some(first)).then_some(first)
    }

    /// What `pin` of a part with these bus lines is connected to; `None` when something else may set its level
    fn connection(&self, pin: PinId, scl: NetId, sda: NetId) -> Option<Connection> {
        let b = self.view.board;
        let Some(net) = b.pin(pin).net else {
            return Some(Connection::Open);
        };
        if let Some(direct) = self.fixed(net, scl, sda) {
            return Some(direct);
        }
        let mut found = None;
        for other in net_pins(b, net).filter(|p| *p != pin) {
            let part = b.pin(other).part;
            let class = self.classes.get(part);
            if !self.view.fitted(part)
                || class == PartClass::TestPoint
                || class.is_capacitor()
                || self.sets_no_level(other, b.pin(pin).part)
            {
                continue;
            }
            // A jumper may be open or closed
            if !is_series(self.view, self.classes, part) || class == PartClass::Jumper {
                return None;
            }
            let far = b
                .part(part)
                .pins
                .iter()
                .filter(|p| **p != other)
                .find_map(|p| b.pin(*p).net);
            let Some(far) = far.filter(|far| *far != net) else {
                continue;
            };
            let mut connection = self.fixed(far, scl, sda)?;
            if connection == Connection::Low && class.is_resistor() {
                let ohms = self.values.get(part).value?;
                if ohms > 0.0 {
                    connection = Connection::Resistor(ohms);
                }
            }
            if found.replace(connection).is_some() {
                return None;
            }
        }
        Some(found.unwrap_or(Connection::Open))
    }

    /// The connection a net is by itself
    fn fixed(&self, net: NetId, scl: NetId, sda: NetId) -> Option<Connection> {
        if self.power.is_ground(net) {
            Some(Connection::Low)
        } else if self.power.is_rail(net) {
            Some(Connection::High)
        } else if net == sda {
            Some(Connection::Sda)
        } else if net == scl {
            Some(Connection::Scl)
        } else {
            None
        }
    }

    /// Whether `pin` only reads its net, or is a pin of `own` that neither drives nor feeds it (the reference pin a
    /// pass-FET translator's enable is tied to)
    fn sets_no_level(&self, pin: PinId, own: PartId) -> bool {
        let Some(facts) = self.pins.get(pin) else {
            return false;
        };
        if facts.pull.is_some() {
            return false;
        }
        let what = facts.what.as_ref().map(|f| f.value);
        match facts.drive.as_ref().map(|f| f.value) {
            Some(Drive::Input) => true,
            Some(_) => false,
            None => {
                self.view.board.pin(pin).part == own
                    && !matches!(what, Some(PinUse::PowerOutput | PinUse::InternalSupply))
            }
        }
    }

    /// What a strap adds to the address with this connection of its `pins`
    fn share(&self, strap: &AddressStrap, connection: Connection, pins: &[PinId]) -> Option<u8> {
        match connection {
            Connection::Low => strap.low,
            Connection::High => strap.high,
            Connection::Sda => strap.sda,
            Connection::Scl => strap.scl,
            Connection::Open => strap.open.or_else(|| {
                let pull = self.pins.get(*pins.first()?)?.pull.as_ref()?;
                match pull.value.side {
                    PullSide::Up => strap.high,
                    PullSide::Down => strap.low,
                }
            }),
            Connection::Resistor(_) if strap.resistors.is_empty() => strap.low,
            Connection::Resistor(ohms) => strap
                .resistors
                .iter()
                .find(|r| (r.ohms - ohms).abs() <= RESISTOR_TOLERANCE * r.ohms)
                .map(|r| r.adds),
        }
    }

    /// The sets of buses that are one bus to every address: joined by ties, or by translators, buffers and isolators
    /// that are always on. What firmware can switch off, or a multiplexer selects, joins nothing.
    pub fn joined_buses(&self) -> Vec<BTreeSet<BusIdx>> {
        let mut joined = UnionFind::new(self.i2c.buses.len());
        for segment in &self.i2c.direct_segments {
            for pair in segment.iter().zip(segment.iter().skip(1)) {
                joined.join(*pair.0, *pair.1);
            }
        }
        for (i, bus) in self.i2c.buses.iter().enumerate() {
            for node in &bus.nodes {
                match *node {
                    Node::Translator { part, other_side }
                        if self.is_always_on(part, bus.scl, bus.sda) =>
                    {
                        joined.join(i, other_side);
                    }
                    Node::DiscreteTranslator {
                        other_side,
                        scl_gate: Some(scl_gate),
                        sda_gate: Some(sda_gate),
                        ..
                    } if self.power.is_rail(scl_gate) && self.power.is_rail(sda_gate) => {
                        joined.join(i, other_side);
                    }
                    _ => {}
                }
            }
        }
        joined.sets()
    }

    /// Whether a translator has no enable input, or each is held at the level that turns it on
    fn is_always_on(&self, part: PartId, scl: NetId, sda: NetId) -> bool {
        let is_mux = self
            .data
            .get(&part)
            .and_then(|entry| entry.data.i2c.as_ref())
            .is_some_and(|i2c| i2c.channels.is_some());
        let mut switches = self.pins.of_part(self.view, part, |what| {
            matches!(
                what,
                PinUse::Enable { .. }
                    | PinUse::OutputEnable { .. }
                    | PinUse::Standby { .. }
                    | PinUse::ChipSelect { .. }
            )
        });
        !is_mux
            && switches.all(|pin| {
                let high = match self.connection(pin, scl, sda) {
                    Some(Connection::High) => Some(true),
                    Some(Connection::Low | Connection::Resistor(_)) => Some(false),
                    _ => None,
                };
                high.is_some() && high == self.pins.what(pin).and_then(PinUse::runs_high)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::Board;
    use erc_model::part_data::{AddressResistor, I2cData, McuPins, PartData};
    use std::fmt::Write as _;

    /// A part of a test board: designator, library id, value and pins (name, type, net)
    type Row<'a> = (&'a str, &'a str, &'a str, &'a [(&'a str, &'a str, &'a str)]);

    /// A board from a netlist of `parts`, each with a library symbol of its own but the resistors
    fn board(parts: &[Row]) -> Board {
        let (mut comps, mut libs) = (String::new(), String::new());
        let mut nets: BTreeMap<&str, String> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (designator, lib_id, value, pins) in parts {
            let (lib, name) = lib_id.split_once(':').unwrap();
            write!(
                comps,
                r#"(comp (ref "{designator}") (value "{value}")
                  (libsource (lib "{lib}") (part "{name}") (description ""))
                  (sheetpath (names "/") (tstamps "/")) (tstamps "{designator}"))"#
            )
            .unwrap();
            let mut rows = String::new();
            for (i, (pin, etype, net)) in pins.iter().enumerate() {
                let number = i + 1;
                write!(
                    rows,
                    r#"(pin (num "{number}") (name "{pin}") (type "{etype}"))"#
                )
                .unwrap();
                write!(
                    nets.entry(*net).or_default(),
                    r#"(node (ref "{designator}") (pin "{number}") (pintype "{etype}"))"#
                )
                .unwrap();
            }
            if seen.insert(*lib_id) {
                write!(
                    libs,
                    r#"(libpart (lib "{lib}") (part "{name}") (description "") (pins {rows}))"#
                )
                .unwrap();
            }
        }
        let nets: String = nets
            .iter()
            .enumerate()
            .map(|(i, (name, nodes))| {
                format!(r#"(net (code "{}") (name "{name}") {nodes})"#, i + 1)
            })
            .collect();
        let text = format!(
            r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
            (components {comps}) (libparts {libs}) (nets {nets}))"#
        );
        erc_kicad::netlist::read(&text, "t.net").unwrap().0
    }

    fn strap(pin: &str) -> AddressStrap {
        AddressStrap {
            pin: pin.to_owned(),
            ..AddressStrap::default()
        }
    }

    /// The devices of `board` whose `U` parts all have `i2c` in the part database
    fn devices(b: &Board, i2c: &I2cData) -> Vec<I2cDevice> {
        let view = b.view(None);
        let data: BTreeMap<PartId, PartEntry> = view
            .fitted_components()
            .filter(|p| b.part(*p).designator.starts_with('U'))
            .map(|p| {
                let entry = PartEntry {
                    file: "parts.toml".to_owned(),
                    entry: "TEST".to_owned(),
                    data: PartData {
                        i2c: Some(i2c.clone()),
                        ..PartData::default()
                    },
                };
                (p, entry)
            })
            .collect();
        let classes = PartClasses::of(b);
        let values = Values::of(view, &classes);
        let power = Power::of(view, &classes, &values);
        let pins = Pins::of(view, &classes, &power, &data, &McuPins::default());
        AddressInputs {
            view,
            classes: &classes,
            values: &values,
            power: &power,
            pins: &pins,
            data: &data,
            i2c: &I2cBuses::on(view, &classes),
        }
        .devices()
    }

    #[test]
    fn straps_add_up() {
        let data = I2cData {
            address: 0x40,
            count: 1,
            shared: Vec::new(),
            straps: vec![
                AddressStrap {
                    low: Some(0),
                    high: Some(1),
                    sda: Some(2),
                    scl: Some(3),
                    ..strap("A0")
                },
                AddressStrap {
                    low: Some(0),
                    high: Some(4),
                    ..strap("A1")
                },
            ],
            channels: None,
            stretches: None,
            doc: "table 1".to_owned(),
        };
        let chip = |a0, a1| {
            [
                ("SCL", "input", "/SCL"),
                ("SDA", "bidirectional", "/SDA"),
                ("A0", "input", a0),
                ("A1", "input", a1),
                ("VS", "power_in", "+3V3"),
                ("GND", "power_in", "GND"),
            ]
        };
        let b = board(&[
            ("U1", "Fixture:Chip", "CHIP", &chip("GND", "+3V3")),
            ("U2", "Fixture:Chip", "CHIP", &chip("/SDA", "/PULLED")),
            ("U3", "Fixture:Chip", "CHIP", &chip("/OPEN", "GND")),
            ("U4", "Fixture:Chip", "CHIP", &chip("GND", "/SCL")),
            ("U5", "Fixture:Chip", "CHIP", &chip("/DIVIDED", "GND")),
            (
                "R1",
                "Device:R",
                "10k",
                &[("~", "passive", "/PULLED"), ("~", "passive", "+3V3")],
            ),
            (
                "R2",
                "Device:R",
                "10k",
                &[("~", "passive", "/DIVIDED"), ("~", "passive", "+3V3")],
            ),
            (
                "R3",
                "Device:R",
                "10k",
                &[("~", "passive", "/DIVIDED"), ("~", "passive", "GND")],
            ),
        ]);
        let possible: Vec<Vec<u8>> = devices(&b, &data)
            .iter()
            .map(|d| d.possible.iter().copied().collect())
            .collect();
        assert_eq!(
            possible,
            [
                vec![0x44],
                vec![0x46],
                vec![0x40, 0x41, 0x42, 0x43],
                vec![0x40, 0x44],
                vec![0x40, 0x41, 0x42, 0x43],
            ]
        );
    }

    #[test]
    fn a_strap_read_by_its_resistor() {
        let data = I2cData {
            address: 0x74,
            count: 1,
            shared: Vec::new(),
            straps: vec![AddressStrap {
                low: Some(0),
                open: Some(1),
                resistors: vec![
                    AddressResistor {
                        ohms: 6190.0,
                        adds: 0,
                    },
                    AddressResistor {
                        ohms: 14300.0,
                        adds: 1,
                    },
                ],
                ..strap("MODE")
            }],
            channels: None,
            stretches: None,
            doc: "table 1".to_owned(),
        };
        let address = |ohms: &str| {
            let b = board(&[
                (
                    "U1",
                    "Fixture:Chip",
                    "CHIP",
                    &[
                        ("SCL", "input", "/SCL"),
                        ("SDA", "bidirectional", "/SDA"),
                        ("MODE", "input", "/MODE"),
                        ("GND", "power_in", "GND"),
                    ],
                ),
                (
                    "R1",
                    "Device:R",
                    ohms,
                    &[("~", "passive", "/MODE"), ("~", "passive", "GND")],
                ),
            ]);
            devices(&b, &data)[0].address()
        };
        assert_eq!(address("0"), Some(0x74));
        assert_eq!(address("6.2k"), Some(0x74));
        assert_eq!(address("14.3k"), Some(0x75));
        assert_eq!(address("10k"), None);
    }

    #[test]
    fn the_addresses_a_part_answers_at() {
        let device = I2cDevice {
            part: PartId::from_index(0),
            scl: NetId::from_index(0),
            sda: NetId::from_index(1),
            possible: BTreeSet::from([0x50]),
            count: 8,
            shared: vec![0x70],
            straps: Vec::new(),
            source: Provenance::PartDb {
                file: "parts.toml".to_owned(),
                entry: "TEST".to_owned(),
            },
            doc: "table 1".to_owned(),
        };
        assert!(device.owns(0x57) && !device.owns(0x58));
        assert!(device.answers(0x70) && !device.owns(0x70));
        let unread = I2cDevice {
            possible: BTreeSet::from([0x50, 0x51]),
            ..device
        };
        assert!(!unread.answers(0x50) && unread.answers(0x70));
    }
}
