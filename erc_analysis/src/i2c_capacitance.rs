//! The capacitance of an I2C bus segment's lines, estimated: what the bus speed check (`I2C-8`) and the capacitance
//! limit check (`I2C-21`) both judge.
//!
//! Counted on each line of a direct segment (the nets joined by ties, [`I2cBuses::direct_segments`]): the pins of the
//! fitted ICs and transistors at an assumed capacitance each, the fitted capacitors from the line to a ground at their
//! value, the routed length of the line when the board file was read, and an assumed cable when the segment reaches a
//! connector. Boards and modules behind a connector, protection diodes and vias are not counted, so the estimate tends
//! low.

use crate::class::PartClasses;
use crate::graph::{net_pins, part_nets};
use crate::i2c::{BusIdx, I2cBus, I2cBuses, Node};
use crate::power::Power;
use crate::value::Values;
use erc_model::layout::{Pt, Track};
use erc_model::{Board, NetId, PartId, Unit, View};
use std::collections::BTreeSet;

/// The capacitances the design does not state
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AssumedCapacitance {
    /// Farads per pin of an IC or a transistor
    pub pin: f64,
    /// Farads per metre of trace
    pub trace: f64,
    /// Farads of the cable behind a segment's connectors
    pub cable: f64,
}

/// The estimated capacitance of one line of a segment
#[derive(Clone, Debug, PartialEq)]
pub struct LineCapacitance {
    /// The pins of fitted ICs and transistors on the line
    pub pin_count: usize,
    /// Farads of those pins
    pub pins: f64,
    /// The fitted capacitors from the line to a ground whose value reads
    pub capacitors: BTreeSet<PartId>,
    /// Farads of those capacitors
    pub lumped: f64,
    /// The routed length in metres, `None` without a board file
    pub trace_length: Option<f64>,
    /// Farads of that length
    pub trace: f64,
    /// Farads of the cable, zero when the segment has no connector
    pub cable: f64,
}

impl LineCapacitance {
    /// The capacitance of the line in farads
    pub fn total(&self) -> f64 {
        self.pins + self.lumped + self.trace + self.cable
    }
}

/// The estimated capacitance of both lines of a direct segment
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentCapacitance {
    pub scl: LineCapacitance,
    pub sda: LineCapacitance,
}

/// What the estimate reads of a board
#[derive(Clone, Copy)]
pub struct CapacitanceInputs<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    pub power: &'a Power,
    pub i2c: &'a I2cBuses,
}

impl CapacitanceInputs<'_> {
    /// The capacitance of the direct segment made of the buses `segment`
    pub fn segment(
        &self,
        segment: &BTreeSet<BusIdx>,
        assumed: AssumedCapacitance,
    ) -> SegmentCapacitance {
        let buses: Vec<&I2cBus> = segment.iter().map(|i| &self.i2c.buses[*i]).collect();
        let has_connector = buses
            .iter()
            .flat_map(|b| &b.nodes)
            .any(|n| matches!(n, Node::Connector(_)));
        let assumed = AssumedCapacitance {
            cable: if has_connector { assumed.cable } else { 0.0 },
            ..assumed
        };
        SegmentCapacitance {
            scl: self.line(&buses.iter().map(|b| b.scl).collect(), assumed),
            sda: self.line(&buses.iter().map(|b| b.sda).collect(), assumed),
        }
    }

    fn line(&self, nets: &BTreeSet<NetId>, assumed: AssumedCapacitance) -> LineCapacitance {
        let board = self.view.board;
        let mut pin_count = 0;
        let mut capacitors = BTreeSet::new();
        for pin in nets.iter().flat_map(|n| net_pins(board, *n)) {
            let part = board.pin(pin).part;
            if !self.view.fitted(part) {
                continue;
            }
            let class = self.classes.get(part);
            if class.is_ic() || class.is_transistor() {
                pin_count += 1;
            } else if class.is_capacitor()
                && self.farads(part).is_some()
                && part_nets(board, part)
                    .iter()
                    .any(|n| self.power.is_ground(*n))
            {
                capacitors.insert(part);
            }
        }
        let lumped: f64 = capacitors.iter().filter_map(|c| self.farads(*c)).sum();
        let trace_length = routed_length(board, nets);
        LineCapacitance {
            pin_count,
            pins: pin_count as f64 * assumed.pin,
            capacitors,
            lumped,
            trace_length,
            trace: trace_length.unwrap_or(0.0) * assumed.trace,
            cable: assumed.cable,
        }
    }

    fn farads(&self, part: PartId) -> Option<f64> {
        let v = self.values.get(part);
        v.value.filter(|_| v.unit == Some(Unit::Farad))
    }
}

/// The length of the tracks on `nets` in metres; `None` when the board file was not read
fn routed_length(board: &Board, nets: &BTreeSet<NetId>) -> Option<f64> {
    let layout = board.layout.as_ref()?;
    let names: BTreeSet<&str> = nets.iter().map(|n| board.net(*n).name.as_str()).collect();
    Some(
        layout
            .tracks
            .iter()
            .filter(|t| t.net_name.as_deref().is_some_and(|n| names.contains(n)))
            .map(track_length)
            .sum(),
    )
}

/// The length of a track in metres, an arc's by the two chords through its middle point
fn track_length(track: &Track) -> f64 {
    let chord = |a: Pt, b: Pt| {
        let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
        (dx * dx + dy * dy).sqrt() * 1e-9
    };
    match track.mid {
        Some(mid) => chord(track.start, mid) + chord(mid, track.end),
        None => chord(track.start, track.end),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::{
        Fact, Facts, Field, Layout, Net, NetKind, Part, PartFlags, PinId, PinInst, Provenance,
        SheetId, Value, pt_mm,
    };

    const ASSUMED: AssumedCapacitance = AssumedCapacitance {
        pin: 10e-12,
        trace: 150e-12,
        cable: 200e-12,
    };

    /// A board of `(designator, library id, value, nets of its pins)`
    fn board(parts: &[(&str, &str, &str, &[&str])]) -> Board {
        let sch = Provenance::Schematic {
            file: "a.kicad_sch".into(),
        };
        let mut board = Board::default();
        for (designator, lib_id, value, nets) in parts {
            let part = PartId::from_index(board.parts.len());
            let mut pins = Vec::new();
            for (i, name) in nets.iter().enumerate() {
                let pin = PinId::from_index(board.pins.len());
                let net = board.net_by_name(name).unwrap_or_else(|| {
                    board.nets.push(Net {
                        name: (*name).into(),
                        kind: NetKind::Named,
                        class: Facts::default(),
                        pins: Vec::new(),
                        labels: Vec::new(),
                    });
                    NetId::from_index(board.nets.len() - 1)
                });
                board.nets[net.index()].pins.push(pin);
                board.pins.push(PinInst {
                    part,
                    number: (i + 1).to_string(),
                    name: "~".into(),
                    unit: 1,
                    etype: Facts::default(),
                    hidden: false,
                    net: Some(net),
                    no_connect: false,
                    alt: None,
                });
                pins.push(pin);
            }
            board.parts.push(Part {
                designator: (*designator).into(),
                blank_fields: Vec::new(),
                symbol: None,
                lib_id: (*lib_id).into(),
                sheet: SheetId(0),
                units: Vec::new(),
                fields: vec![Field::new("Value", Fact::new((*value).into(), sch.clone()))],
                value: Facts::one(Fact::new(Value::parse(value).0, sch.clone())),
                flags: PartFlags::default(),
                variants: Vec::new(),
                pins,
                ties: Vec::new(),
            });
        }
        board
    }

    /// The estimate of the only segment of `board`
    fn estimate(board: &Board) -> SegmentCapacitance {
        let view = board.view(None);
        let classes = PartClasses::of(board);
        let values = Values::of(view, &classes);
        let power = Power::of(view, &classes, &values);
        let i2c = I2cBuses::on(view, &classes);
        assert_eq!(i2c.direct_segments.len(), 1, "{:?}", i2c.direct_segments);
        CapacitanceInputs {
            view,
            classes: &classes,
            values: &values,
            power: &power,
            i2c: &i2c,
        }
        .segment(&i2c.direct_segments[0], ASSUMED)
    }

    fn picofarads(line: &LineCapacitance) -> f64 {
        (line.total() * 1e12).round()
    }

    #[test]
    fn pins_and_capacitors() {
        let b = board(&[
            ("U1", "Fixture:Chip", "MASTER", &["/SCL", "/SDA", "GND"]),
            ("U2", "Fixture:Chip", "SENSOR", &["/SCL", "/SDA", "GND"]),
            ("R1", "Device:R", "4k7", &["+3V3", "/SCL"]),
            ("R2", "Device:R", "4k7", &["+3V3", "/SDA"]),
            ("C1", "Device:C", "100p", &["/SCL", "GND"]),
            ("C2", "Device:C", "47p", &["/SDA", "/OTHER"]),
        ]);
        let c = estimate(&b);
        assert_eq!((c.scl.pin_count, c.sda.pin_count), (2, 2));
        assert_eq!(picofarads(&c.scl), 120.0);
        assert_eq!(picofarads(&c.sda), 20.0, "C2 is not to a ground");
        assert_eq!(c.scl.trace_length, None);
        assert_eq!(c.scl.capacitors.len(), 1);
    }

    /// SCL pulled up to the rail and SDA to an enable GPIO of the controller, which also sits on the rail: the
    /// rail and the GPIO's net are no bus behind a tie, and the rail's capacitors are not on the lines
    #[test]
    fn split_pull_ups_are_no_tie() {
        let b = board(&[
            (
                "U1",
                "Fixture:Chip",
                "MASTER",
                &["/SCL", "/SDA", "/I2C_EN", "+3V3", "GND"],
            ),
            ("U2", "Fixture:Chip", "HUB", &["/SCL", "/SDA", "GND"]),
            ("R1", "Device:R", "10k", &["/SCL", "+3V3"]),
            ("R2", "Device:R", "10k", &["/SDA", "/I2C_EN"]),
            ("C1", "Device:C", "10u", &["+3V3", "GND"]),
        ]);
        let i2c = I2cBuses::of(&b, &PartClasses::of(&b));
        assert_eq!(i2c.buses.len(), 1, "{:?}", i2c.buses);
        let c = estimate(&b);
        assert_eq!((c.scl.pin_count, c.sda.pin_count), (2, 2));
        assert_eq!((picofarads(&c.scl), picofarads(&c.sda)), (20.0, 20.0));
    }

    #[test]
    fn cable_behind_a_connector() {
        let b = board(&[
            ("U1", "Fixture:Chip", "MASTER", &["/SCL", "/SDA"]),
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "I2C",
                &["/SCL", "/SDA"],
            ),
        ]);
        let c = estimate(&b);
        assert_eq!(picofarads(&c.scl), 210.0);
        assert_eq!(picofarads(&c.sda), 210.0);
    }

    #[test]
    fn routed_lines() {
        let mut b = board(&[
            ("U1", "Fixture:Chip", "MASTER", &["/SCL", "/SDA"]),
            ("U2", "Fixture:Chip", "SENSOR", &["/SCL", "/SDA"]),
        ]);
        let track = |net: &str, mid, end| Track {
            layer: "F.Cu".into(),
            start: pt_mm(0.0, 0.0),
            mid,
            end,
            width: 200_000,
            net_name: Some(net.into()),
        };
        b.layout = Some(Layout {
            tracks: vec![
                track("/SCL", None, pt_mm(60.0, 80.0)),
                track("/SCL", Some(pt_mm(50.0, 0.0)), pt_mm(100.0, 0.0)),
                track("/OTHER", None, pt_mm(500.0, 0.0)),
            ],
            ..Layout::default()
        });
        let c = estimate(&b);
        let length = c.scl.trace_length.unwrap();
        assert!((length - 0.2).abs() < 1e-9, "{length}");
        assert_eq!(picofarads(&c.scl), 50.0);
        assert_eq!(c.sda.trace_length, Some(0.0));
        assert_eq!(picofarads(&c.sda), 20.0);
    }

    #[test]
    fn unfitted_parts_do_not_count() {
        let mut b = board(&[
            ("U1", "Fixture:Chip", "MASTER", &["/SCL", "/SDA"]),
            ("U2", "Fixture:Chip", "SENSOR", &["/SCL", "/SDA"]),
        ]);
        b.parts[1].flags.dnp = Facts::one(Fact::new(
            true,
            Provenance::Schematic {
                file: "a.kicad_sch".into(),
            },
        ));
        assert_eq!(estimate(&b).scl.pin_count, 1);
    }
}
