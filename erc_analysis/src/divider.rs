//! Voltage dividers (RPT-6): the resistors from a tap to a ground and up to the net the tap divides, read from the
//! fitted parts. Each side is a [`Leg`] of resistors in series, any of them several in parallel, so a high-voltage
//! divider of four resistors is one divider with the voltage across each part ([`Divider::drops`]).
//!
//! A leg ends where its current is no longer known from resistors alone: on a rail or a ground, on a net a pin drives
//! or a connector reaches, or where the network branches. What the divider says holds between its tap, its ground and
//! that end. A net with a thermistor, a resistor array or a resistor without a value on it has no divider: its ratio
//! is not known.

use crate::class::PartClasses;
use crate::graph::net_pins;
use crate::power::Power;
use crate::value::Values;
use erc_model::{EcadPinType, NetId, NetKind, PartClass, PartId, View};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One resistor of a divider with its value
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resistor {
    pub part: PartId,
    pub ohms: f64,
}

/// The resistors between two neighbouring nets of a leg: one, or several in parallel
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub resistors: Vec<Resistor>,
}

impl Element {
    /// The resistance of the parallel resistors, ohms; 0 with a 0 Ω link among them
    pub fn ohms(&self) -> f64 {
        if self.resistors.iter().any(|r| r.ohms == 0.0) {
            return 0.0;
        }
        1.0 / self.resistors.iter().map(|r| 1.0 / r.ohms).sum::<f64>()
    }
}

/// The resistors in series from a tap to another net
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    /// From the tap outwards
    pub elements: Vec<Element>,
    pub end: NetId,
}

impl Leg {
    /// The resistance from the tap to the end, ohms
    pub fn ohms(&self) -> f64 {
        self.elements.iter().map(Element::ohms).sum()
    }

    /// The resistors, from the tap outwards
    pub fn resistors(&self) -> impl Iterator<Item = &Resistor> {
        self.elements.iter().flat_map(|e| &e.resistors)
    }
}

/// The load of one resistor of a divider
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Load {
    pub part: PartId,
    /// The voltage across it, volts
    pub volts: f64,
    /// The power in it, watts
    pub watts: f64,
}

/// A voltage divider: the tap at `bottom / (top + bottom)` of the voltage on the top leg's end
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Divider {
    pub tap: NetId,
    /// From the tap up to the net it divides: a rail, or a net from elsewhere (a high-voltage input)
    pub top: Leg,
    /// From the tap down to a ground
    pub bottom: Leg,
    /// Other resistors on the tap that end on no rail and no ground: a series resistor to an ADC pin, or a trim
    /// from a DAC, which moves the tap
    pub branches: Vec<Leg>,
}

impl Divider {
    /// The divider with its tap on `net`: exactly one leg to a ground, and above it the one leg to a rail, or
    /// without one the only other leg. `None` for any other network, and when a side has no resistance.
    pub fn at(
        view: View,
        classes: &PartClasses,
        values: &Values,
        power: &Power,
        net: NetId,
    ) -> Option<Divider> {
        let (mut downs, mut ups, mut branches) = (Vec::new(), Vec::new(), Vec::new());
        for (far, first) in elements_at(view, classes, values, net)? {
            let leg = follow(view, classes, values, power, net, first, far);
            if power.is_ground(leg.end) {
                downs.push(leg);
            } else if power.is_rail(leg.end) {
                ups.push(leg);
            } else {
                branches.push(leg);
            }
        }
        if ups.is_empty() && branches.len() == 1 {
            ups.append(&mut branches);
        }
        let (Some(bottom), Some(top)) = (downs.pop(), ups.pop()) else {
            return None;
        };
        let clear = downs.is_empty() && ups.is_empty() && top.ohms() > 0.0 && bottom.ohms() > 0.0;
        clear.then_some(Divider {
            tap: net,
            top,
            bottom,
            branches,
        })
    }

    /// The share of the top voltage the tap sees
    pub fn ratio(&self) -> f64 {
        self.bottom.ohms() / (self.top.ohms() + self.bottom.ohms())
    }

    /// The factor from the tap voltage back to the top voltage: what firmware multiplies a reading by, and what a
    /// regulator multiplies its reference by
    pub fn coefficient(&self) -> f64 {
        1.0 / self.ratio()
    }

    /// The impedance the tap drives its load with, ohms: both legs in parallel
    pub fn source_ohms(&self) -> f64 {
        let (top, bottom) = (self.top.ohms(), self.bottom.ohms());
        top * bottom / (top + bottom)
    }

    /// The tap's voltage without load, with `top` volts on the top leg's end
    pub fn tap_volts(&self, top: f64) -> f64 {
        top * self.ratio()
    }

    /// The voltage on the top leg's end that puts the tap at `tap` volts
    pub fn top_volts(&self, tap: f64) -> f64 {
        tap * self.coefficient()
    }

    /// The voltage across each resistor and the power in it with `top` volts on the top leg's end, from there down
    /// to the ground
    pub fn drops(&self, top: f64) -> Vec<Load> {
        let amps = top / (self.top.ohms() + self.bottom.ohms());
        self.top
            .elements
            .iter()
            .rev()
            .chain(&self.bottom.elements)
            .flat_map(|e| {
                let volts = amps * e.ohms();
                e.resistors.iter().map(move |r| Load {
                    part: r.part,
                    volts,
                    watts: if r.ohms > 0.0 {
                        volts * volts / r.ohms
                    } else {
                        0.0
                    },
                })
            })
            .collect()
    }

    /// The resistors of both legs, from the top down to the ground
    pub fn parts(&self) -> Vec<PartId> {
        self.top
            .elements
            .iter()
            .rev()
            .chain(&self.bottom.elements)
            .flat_map(|e| e.resistors.iter().map(|r| r.part))
            .collect()
    }
}

/// The dividers of a board that something reads: a fitted IC's pin on the tap, or behind a series resistor from it.
/// A tap on a rail or a ground is left out ([`Divider::at`] reads a rail that a divider makes).
pub fn dividers(view: View, classes: &PartClasses, values: &Values, power: &Power) -> Vec<Divider> {
    let b = view.board;
    let read = |net: NetId| {
        net_pins(b, net).any(|p| {
            let part = b.pin(p).part;
            view.fitted(part) && classes.get(part).is_ic()
        })
    };
    (0..b.nets.len())
        .map(NetId::from_index)
        .filter(|n| !power.is_power_net(*n))
        .filter_map(|n| Divider::at(view, classes, values, power, n))
        .filter(|d| read(d.tap) || d.branches.iter().any(|l| read(l.end)))
        .collect()
}

/// A regulator pin that takes the divided output voltage: `FB`, `VFB`, `ADJ`, `FB2`, `VOUT/FB`
pub fn is_feedback_pin(name: &str) -> bool {
    name.to_uppercase().split(['/', '_', ' ']).any(|w| {
        matches!(
            w.trim_end_matches(|c: char| c.is_ascii_digit()),
            "FB" | "VFB" | "ADJ" | "FEEDBACK"
        )
    })
}

/// The fitted resistors on `net` by the net at their other end; `None` when one of them has no single known value (a
/// thermistor, an array, a value that does not read)
fn elements_at(
    view: View,
    classes: &PartClasses,
    values: &Values,
    net: NetId,
) -> Option<BTreeMap<NetId, Element>> {
    let b = view.board;
    let mut out: BTreeMap<NetId, Element> = BTreeMap::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        let class = classes.get(part);
        if !view.fitted(part) || !(class.is_resistor() || class.is_thermistor()) {
            continue;
        }
        let pins = &b.part(part).pins;
        if class.is_thermistor() || pins.len() != 2 {
            return None;
        }
        let far = pins
            .iter()
            .filter(|p| **p != pin)
            .find_map(|p| b.pin(*p).net)
            .filter(|n| *n != net && b.net(*n).kind != NetKind::Unconnected);
        let Some(far) = far else { continue };
        let ohms = values
            .get(part)
            .value
            .filter(|v| v.is_finite() && *v >= 0.0)?;
        out.entry(far)
            .or_insert_with(|| Element {
                resistors: Vec::new(),
            })
            .resistors
            .push(Resistor { part, ohms });
    }
    Some(out)
}

/// The leg from `tap` that starts with `first` to `far`, followed while the same current flows on
fn follow(
    view: View,
    classes: &PartClasses,
    values: &Values,
    power: &Power,
    tap: NetId,
    first: Element,
    far: NetId,
) -> Leg {
    let mut seen = BTreeSet::from([tap, far]);
    let mut leg = Leg {
        elements: vec![first],
        end: far,
    };
    let mut from = tap;
    while !power.is_power_net(leg.end) && carries_on(view, classes, leg.end) {
        let Some(next) = elements_at(view, classes, values, leg.end) else {
            break;
        };
        let mut onward = next.into_iter().filter(move |(n, _)| *n != from);
        let (Some((net, element)), None) = (onward.next(), onward.next()) else {
            break;
        };
        if !seen.insert(net) {
            break;
        }
        from = leg.end;
        leg.end = net;
        leg.elements.push(element);
    }
    leg
}

/// Whether only the resistors on `net` carry its direct current: every other fitted pin is a capacitor's, a test
/// point's or an input
fn carries_on(view: View, classes: &PartClasses, net: NetId) -> bool {
    let b = view.board;
    net_pins(b, net).all(|p| {
        let pin = b.pin(p);
        let class = classes.get(pin.part);
        !view.fitted(pin.part)
            || class.is_resistor()
            || class.is_capacitor()
            || class == PartClass::TestPoint
            || (class.is_ic() && pin.etype.get() == Some(&EcadPinType::Input))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::{
        Board, Fact, Facts, Field, Net, Part, PartFlags, PinId, PinInst, Provenance, SheetId, Value,
    };

    /// A pin of a test part: its name, type and net
    type PinRow = (&'static str, EcadPinType, &'static str);

    fn sch() -> Provenance {
        Provenance::Schematic {
            file: "a.kicad_sch".into(),
        }
    }

    fn add(b: &mut Board, designator: &str, lib: &str, value: &str, pins: &[PinRow]) {
        let part = PartId::from_index(b.parts.len());
        let mut ids = Vec::new();
        for (i, (name, etype, net)) in pins.iter().enumerate() {
            let id = PinId::from_index(b.pins.len());
            let net = b.net_by_name(net).unwrap_or_else(|| {
                b.nets.push(Net {
                    name: (*net).to_owned(),
                    kind: NetKind::Named,
                    class: Facts::default(),
                    pins: Vec::new(),
                    labels: Vec::new(),
                });
                NetId::from_index(b.nets.len() - 1)
            });
            b.nets[net.index()].pins.push(id);
            b.pins.push(PinInst {
                part,
                number: (i + 1).to_string(),
                name: (*name).to_owned(),
                unit: 1,
                etype: Facts::one(Fact::new(*etype, sch())),
                hidden: false,
                net: Some(net),
                no_connect: false,
                alt: None,
            });
            ids.push(id);
        }
        b.parts.push(Part {
            designator: designator.into(),
            blank_fields: Vec::new(),
            symbol: None,
            lib_id: lib.into(),
            sheet: SheetId(0),
            units: Vec::new(),
            fields: vec![Field::new("Value", Fact::new(value.into(), sch()))],
            value: Facts::one(Fact::new(Value::parse(value).0, sch())),
            flags: PartFlags::default(),
            variants: Vec::new(),
            pins: ids,
            ties: Vec::new(),
        });
    }

    /// A board of resistors (designator, value, net, net) and an MCU with an ADC input on `/ADC`
    fn board(resistors: &[(&str, &str, &'static str, &'static str)]) -> Board {
        let mut b = Board::default();
        for (d, value, x, y) in resistors {
            let pins = [
                ("~", EcadPinType::Passive, *x),
                ("~", EcadPinType::Passive, *y),
            ];
            add(&mut b, d, "Device:R", value, &pins);
        }
        let pins = [("PA0", EcadPinType::Bidirectional, "/ADC")];
        add(&mut b, "U1", "MCU_ST_STM32G0:STM32G071KBTx", "MCU", &pins);
        b
    }

    fn at(b: &Board, net: &str) -> Option<Divider> {
        let view = b.view(None);
        let classes = PartClasses::of(b);
        let values = Values::of(view, &classes);
        let power = Power::of(view, &classes, &values);
        Divider::at(view, &classes, &values, &power, b.net_by_name(net).unwrap())
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    #[test]
    fn ratio_and_source_impedance() {
        let b = board(&[("R1", "30k", "+12V", "/ADC"), ("R2", "10k", "/ADC", "GND")]);
        let d = at(&b, "/ADC").unwrap();
        close(d.ratio(), 0.25);
        close(d.coefficient(), 4.0);
        close(d.source_ohms(), 7500.0);
        close(d.tap_volts(12.0), 3.0);
        close(d.top_volts(3.0), 12.0);
        assert_eq!(b.net(d.top.end).name, "+12V");
        assert!(d.branches.is_empty());
    }

    #[test]
    fn each_resistor_of_a_high_voltage_divider() {
        // 400 V from a net that is no rail, three resistors on top, the bottom one two in parallel
        let b = board(&[
            ("R1", "1M", "/HV_MEAS", "/A"),
            ("R2", "1M", "/A", "/B"),
            ("R3", "1.99M", "/B", "/ADC"),
            ("R4", "20k", "/ADC", "GND"),
            ("R5", "20k", "/ADC", "GND"),
        ]);
        let d = at(&b, "/ADC").unwrap();
        assert_eq!(b.net(d.top.end).name, "/HV_MEAS");
        close(d.ratio(), 0.0025);
        let drops: Vec<(&str, f64, f64)> = d
            .drops(400.0)
            .iter()
            .map(|x| (b.part(x.part).designator.as_str(), x.volts, x.watts))
            .collect();
        let want = [
            ("R1", 100.0, 0.01),
            ("R2", 100.0, 0.01),
            ("R3", 199.0, 0.0199),
            ("R4", 1.0, 5e-5),
            ("R5", 1.0, 5e-5),
        ];
        assert_eq!(drops.len(), want.len(), "{drops:?}");
        for (got, want) in drops.iter().zip(want) {
            assert_eq!(got.0, want.0);
            close(got.1, want.1);
            close(got.2, want.2);
        }
        close(d.drops(400.0).iter().take(4).map(|x| x.volts).sum(), 400.0);
    }

    #[test]
    fn two_resistors_in_series_below_the_tap() {
        let b = board(&[
            ("R1", "30k", "+12V", "/ADC"),
            ("R2", "9k1", "/ADC", "/LOW"),
            ("R3", "900", "/LOW", "GND"),
        ]);
        let d = at(&b, "/ADC").unwrap();
        close(d.ratio(), 0.25);
        assert!(d.branches.is_empty());
    }

    #[test]
    fn a_series_resistor_is_a_branch() {
        let b = board(&[
            ("R1", "10k", "+5V", "/MID"),
            ("R2", "10k", "/MID", "GND"),
            ("R3", "1k", "/MID", "/ADC"),
        ]);
        let d = at(&b, "/MID").unwrap();
        close(d.tap_volts(5.0), 2.5);
        assert_eq!(d.branches.len(), 1);
        assert_eq!(b.net(d.branches[0].end).name, "/ADC");
        let view = b.view(None);
        let classes = PartClasses::of(&b);
        let values = Values::of(view, &classes);
        let power = Power::of(view, &classes, &values);
        assert_eq!(dividers(view, &classes, &values, &power), [d]);
    }

    #[test]
    fn no_divider() {
        let two_tops = board(&[
            ("R1", "10k", "+5V", "/ADC"),
            ("R2", "10k", "+3V3", "/ADC"),
            ("R3", "10k", "/ADC", "GND"),
        ]);
        assert_eq!(at(&two_tops, "/ADC"), None, "two rails above the tap");
        let pull = board(&[("R1", "10k", "+5V", "/ADC")]);
        assert_eq!(at(&pull, "/ADC"), None, "a pull-up alone");
        let unread = board(&[("R1", "TBD", "+5V", "/ADC"), ("R2", "10k", "/ADC", "GND")]);
        assert_eq!(at(&unread, "/ADC"), None, "a value that does not read");
        let tied = board(&[("R1", "0", "+5V", "/ADC"), ("R2", "10k", "/ADC", "GND")]);
        assert_eq!(at(&tied, "/ADC"), None, "tied to the rail");
    }

    #[test]
    fn feedback_pins() {
        for n in ["FB", "VFB", "ADJ", "FB2", "VOUT/FB", "GND/ADJ"] {
            assert!(is_feedback_pin(n), "{n}");
        }
        for n in ["VOUT", "SW", "FBGA", "EN", "COMP"] {
            assert!(!is_feedback_pin(n), "{n}");
        }
    }
}
