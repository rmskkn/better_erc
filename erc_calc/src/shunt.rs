//! Current shunts (RPT-11): the voltage and power of each shunt, and the current range that its amplifier or ADC reads.
//!
//! What counts as a shunt: a resistor below 1 Ω that a current-sense amplifier, an op-amp stage or an
//! ADC reads, or one that the passive roles call a shunt. A resistor in series with nothing but capacitors is damping
//! and no shunt. The formulas are [`Network`] and the functions after it, on plain numbers.

use crate::circuit::Circuit;
use crate::divider::Chain;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::analog::{AmpPin, AmpUnit, amp_pin, amp_supplies, amp_units, sense_pin};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::divider::Divider;
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::part_data;
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

/// A resistor from this value on is no shunt, ohms
const SHUNT_OHMS_MAX: f64 = 1.0;
/// The most resistance of a filter between a shunt and what reads it, or in a supply, ohms
const FILTER_OHMS_MAX: f64 = 1e3;
/// The most resistance between an amplifier's output and the ADC input that reads it, ohms
const ADC_SERIES_OHMS_MAX: f64 = 10e3;
/// The most resistors in series between an op-amp's input and what drives it
const ARM_RESISTORS_MAX: usize = 3;
/// An amplifier measures one direction when the other has less than this share of the range
const ONE_WAY_SHARE: f64 = 0.1;
/// The pins an MCU's ADC takes its reference from, the first that the part has
const MCU_REFERENCES: [&str; 3] = ["VREF+", "ADC_AVDD", "VDDA"];
/// KiCad's symbols of a resistor with four terminals, without the library
const FOUR_TERMINAL_SYMBOLS: [&str; 2] = ["R_Shunt", "R_Shunt_US"];
/// The current and the sense pins of those symbols, each sense pin beside its current pin
const FOUR_TERMINALS: [(&str, &str); 2] = [("1", "2"), ("4", "3")];
/// The points of a line of the curve
const CURVE_POINTS: usize = 101;

/// The voltage, power and measured current range of each shunt, with its amplifier.
pub static CALC: Calculation = Calculation {
    name: "shunt",
    title: "Current shunts",
    summary: "The voltage, power and measured current range of each shunt, with its amplifier.",
    features: &["RPT-11"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "current",
        title: "Current",
        help: "The current through each shunt. Without it, the stated current of the net at the shunt counts.",
        kind: InputKind::Number {
            unit: Unit::Ampere,
            default: None,
            min: 0.0,
            max: 100e3,
        },
    },
    InputSpec {
        key: "gain",
        title: "Gain",
        help: "The gain of the amplifiers. Without it, the part data or the resistors around the op-amp give it.",
        kind: InputKind::Number {
            unit: Unit::One,
            default: None,
            min: 1e-3,
            max: 1e6,
        },
    },
    InputSpec {
        key: "full_scale",
        title: "Full scale",
        help: "The highest output voltage that is read, or the highest shunt voltage of a monitor without an output. Without it, the supply of the amplifier and the reference of the ADC give it.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 1e-6,
            max: 1e3,
        },
    },
    InputSpec {
        key: "bits",
        title: "ADC bits",
        help: "The bits of the ADC that reads the output, with the sign bit of a monitor without an output. Without it, the current of one ADC step is unknown.",
        kind: InputKind::Number {
            unit: Unit::One,
            default: None,
            min: 1.0,
            max: 32.0,
        },
    },
];

/// What drives an arm of an op-amp's resistor network
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    /// An end of the shunt, 0 or 1
    Shunt(usize),
    /// A net with a voltage of its own: a ground, a rail, a reference
    Level(NetId),
    /// The op-amp's output
    Output,
}

/// The resistors at the inputs of an op-amp, by what is at their far end. The formulas take the resistances of `plus`
/// and then of `minus`; an input that is on its node directly has one arm of any resistance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    /// The arms of the non-inverting input
    pub plus: Vec<Node>,
    /// The arms of the inverting input, with the feedback
    pub minus: Vec<Node>,
}

impl Network {
    /// How much the output moves for 1 V on a node: superposition with both inputs at the same voltage and no current
    /// into them (Horowitz and Hill, The Art of Electronics, 3rd ed., chapter 4)
    pub fn weight(&self, node: Node, ohms: &[f64]) -> f64 {
        let (plus, minus) = ohms.split_at(self.plus.len());
        let siemens = |nodes: &[Node], ohms: &[f64], wanted: Option<Node>| -> f64 {
            let arms = nodes.iter().zip(ohms);
            arms.filter(|(n, _)| wanted.is_none_or(|w| w == **n))
                .map(|(_, r)| 1.0 / r)
                .sum()
        };
        let share = siemens(&self.plus, plus, Some(node)) / siemens(&self.plus, plus, None);
        let feedback = siemens(&self.minus, minus, Some(Node::Output));
        let noise_gain = siemens(&self.minus, minus, None) / feedback;
        share * noise_gain - siemens(&self.minus, minus, Some(node)) / feedback
    }

    fn has(&self, node: Node) -> bool {
        self.plus.contains(&node) || self.minus.contains(&node)
    }
}

/// Resistors in parallel, none of them 0 Ω, ohms
pub fn parallel(ohms: &[f64]) -> f64 {
    1.0 / ohms.iter().map(|r| 1.0 / r).sum::<f64>()
}

/// The current through all parallel resistors that brings the one at place `at` to its rated power, A:
/// P = I² R of that one, and the current divides by the conductances
pub fn amps_at_power(watts: f64, ohms: &[f64], at: usize) -> f64 {
    (watts * ohms[at]).sqrt() / parallel(ohms)
}

/// The shunt current at which the output has a voltage, A. The output is `zero` + I R gain; TI, INA181 datasheet
/// SBOS793H, section 8.1.2 "RSENSE and Device Gain Selection", has it as the limits of I R gain.
pub fn amps_at_output(output: f64, zero: f64, ohms: f64, gain: f64) -> f64 {
    (output - zero) / (ohms * gain)
}

type Formula = Rc<dyn Fn(&[f64]) -> f64>;

/// A value as the formula of what it rests on. Values made of others keep each source once, so that a supply that
/// sets both the zero and the end of a range has one voltage at a time.
#[derive(Clone)]
struct Amount {
    from: Vec<Known>,
    formula: Formula,
}

type Amounted = Result<Amount, Missing>;

impl Amount {
    fn of(known: Known) -> Amount {
        Amount {
            from: vec![known],
            formula: Rc::new(|v| v[0]),
        }
    }

    /// A number that follows from the circuit alone
    fn exact(value: f64) -> Amount {
        Amount {
            from: Vec::new(),
            formula: Rc::new(move |_| value),
        }
    }

    fn reading(&self, unit: Unit) -> Reading {
        let from: Vec<Reading> = self.from.iter().cloned().map(Ok).collect();
        let from: Vec<&Reading> = from.iter().collect();
        compute(unit, &from, |v| (self.formula)(v))
    }

    fn nominal(&self) -> f64 {
        let at: Vec<f64> = self.from.iter().map(|k| k.spread.nominal).collect();
        (self.formula)(&at)
    }
}

fn amount(reading: Reading) -> Amounted {
    reading.map(Amount::of)
}

fn reading(amount: &Amounted, unit: Unit) -> Reading {
    amount.as_ref().map_err(Clone::clone)?.reading(unit)
}

/// A value computed from others; the first that is missing makes it missing
fn combine(parts: &[&Amounted], formula: impl Fn(&[f64]) -> f64 + 'static) -> Amounted {
    let mut from: Vec<Known> = Vec::new();
    let mut inner: Vec<(Formula, Vec<usize>)> = Vec::new();
    for part in parts {
        let part = (*part).as_ref().map_err(Clone::clone)?;
        let mut places = Vec::new();
        for known in &part.from {
            let place = from.iter().position(|k| k == known).unwrap_or_else(|| {
                from.push(known.clone());
                from.len() - 1
            });
            places.push(place);
        }
        inner.push((Rc::clone(&part.formula), places));
    }
    let formula = move |v: &[f64]| {
        let values = inner.iter().map(|(formula, places)| {
            let own: Vec<f64> = places.iter().map(|at| v[*at]).collect();
            formula(&own)
        });
        formula(&values.collect::<Vec<f64>>())
    };
    Ok(Amount {
        from,
        formula: Rc::new(formula),
    })
}

/// A shunt: one resistor, or several between the same two nets
struct Shunt {
    parts: Vec<PartId>,
    ends: [NetId; 2],
    /// The nets at each end's voltage: the end, its sense terminals, and what a 0 Ω link joins to them
    taps: [BTreeSet<NetId>; 2],
    /// Has terminals of its own for the measurement
    is_four_terminal: bool,
}

impl Shunt {
    /// The end that is not on a ground, when the other one is
    fn above_ground(&self, cx: &Circuit) -> Option<usize> {
        self.ends
            .iter()
            .any(|n| cx.power.is_ground(*n))
            .then(|| usize::from(cx.power.is_ground(self.ends[0])))
    }

    fn names(&self, cx: &Circuit) -> String {
        let names: Vec<&str> = self.parts.iter().map(|p| cx.part_name(*p)).collect();
        names.join(", ")
    }

    fn ohms(&self, cx: &Circuit) -> Vec<Amounted> {
        let ohms = self.parts.iter().map(|p| amount(cx.main_value(*p)));
        ohms.collect()
    }

    /// Whether one end has nothing but capacitors behind it: a damping resistor or a snubber
    fn is_damping(&self, cx: &Circuit) -> bool {
        self.ends.iter().any(|net| {
            let mut others = net_pins(cx.board(), *net)
                .map(|pin| cx.board().pin(pin).part)
                .filter(|part| cx.view.fitted(*part) && !self.parts.contains(part))
                .map(|part| cx.classes.get(part).is_capacitor())
                .peekable();
            // A rail that only the shunt is drawn on has no capacitor to damp
            others.peek().is_some() && others.all(|is_capacitor| is_capacitor)
        })
    }
}

/// The value of a resistor that is small enough for a shunt
fn is_small(ohms: Option<f64>) -> bool {
    ohms.is_some_and(|r| r > 0.0 && r < SHUNT_OHMS_MAX)
}

/// Every small resistor between two nets, parallel ones as one, by the first part
fn shunts(cx: &Circuit) -> Vec<Shunt> {
    let mut found: BTreeMap<(NetId, NetId), Shunt> = BTreeMap::new();
    let mut add = |part: PartId, ends: [NetId; 2], taps: [NetId; 2], is_four_terminal: bool| {
        let grounds = ends.iter().filter(|n| cx.power.is_ground(**n)).count();
        if ends[0] == ends[1] || grounds == 2 {
            return;
        }
        let is_swapped = ends[1] < ends[0];
        let order = if is_swapped { [1, 0] } else { [0, 1] };
        let ends = order.map(|i| ends[i]);
        let shunt = found.entry((ends[0], ends[1])).or_insert_with(|| Shunt {
            parts: Vec::new(),
            ends,
            taps: ends.map(|net| BTreeSet::from([net])),
            is_four_terminal,
        });
        shunt.parts.push(part);
        shunt.is_four_terminal |= is_four_terminal;
        for (end, i) in order.into_iter().enumerate() {
            shunt.taps[end].insert(taps[i]);
        }
    };
    for edge in &cx.conduction.edges {
        if let Element::Resistor(ohms) = edge.element
            && is_small(ohms)
            && !cx.classes.get(edge.part).is_thermistor()
        {
            add(edge.part, [edge.a, edge.b], [edge.a, edge.b], false);
        }
    }
    for part in cx.view.fitted_components() {
        if let Some((ends, taps)) = four_terminals(cx, part) {
            add(part, ends, taps, true);
        }
    }
    let mut shunts: Vec<Shunt> = found.into_values().collect();
    for shunt in &mut shunts {
        for taps in &mut shunt.taps {
            let joined = taps
                .iter()
                .flat_map(|net| near(cx, *net, 0.0, &|e, _| series_ohms(e)).into_keys());
            *taps = joined.collect();
        }
    }
    // A link across it takes the current
    shunts.retain(|s| s.taps[0].is_disjoint(&s.taps[1]));
    shunts.sort_by_key(|s| s.parts[0]);
    shunts
}

/// The current and the sense nets of a small resistor with four terminals, which the conduction graph has no edge for
fn four_terminals(cx: &Circuit, part: PartId) -> Option<([NetId; 2], [NetId; 2])> {
    let inst = cx.board().part(part);
    let is_symbol = |name: &&str| inst.lib_id.ends_with(*name);
    let is_shunt = cx.classes.get(part).is_resistor()
        && FOUR_TERMINAL_SYMBOLS.iter().any(is_symbol)
        && is_small(cx.values.get(part).value);
    if !is_shunt {
        return None;
    }
    let net = |number: &str| {
        let mut pins = inst.pins.iter().map(|p| cx.board().pin(*p));
        pins.find(|p| p.number == number)?.net
    };
    let [first, second] = FOUR_TERMINALS;
    let ends = [net(first.0)?, net(second.0)?];
    // An open sense terminal leaves the end itself
    let taps = [
        net(first.1).unwrap_or(ends[0]),
        net(second.1).unwrap_or(ends[1]),
    ];
    Some((ends, taps))
}

/// The resistance of a part that only filters: a resistor that is no shunt, a bead, a net tie
fn series_ohms(edge: &Edge) -> Option<f64> {
    match edge.element {
        Element::Resistor(ohms) if !is_small(ohms) => ohms,
        Element::Ferrite | Element::Short => Some(0.0),
        _ => None,
    }
}

/// The nets that `start` reaches over at most `ohms_max`, itself included, each with the least resistance on the way.
/// `ohms` gives the resistance of a part towards a net and `None` where it is not passed. A rail and a ground end the
/// way.
fn near(
    cx: &Circuit,
    start: NetId,
    ohms_max: f64,
    ohms: &dyn Fn(&Edge, NetId) -> Option<f64>,
) -> BTreeMap<NetId, f64> {
    let mut found = BTreeMap::from([(start, 0.0)]);
    let mut queue = VecDeque::from([start]);
    while let Some(net) = queue.pop_front() {
        if cx.power.is_power_net(net) {
            continue;
        }
        let so_far = found[&net];
        for edge in cx.conduction.edges_at(net) {
            let far = edge.far(net);
            let Some(total) = ohms(edge, far)
                .map(|r| so_far + r)
                .filter(|t| *t <= ohms_max)
            else {
                continue;
            };
            if found.get(&far).is_none_or(|known| total < *known) {
                found.insert(far, total);
                queue.push_back(far);
            }
        }
    }
    found
}

/// The net of a pin that something else is on too
fn connected(cx: &Circuit, pin: PinId) -> Option<NetId> {
    let inst = cx.board().pin(pin);
    inst.net
        .filter(|net| !inst.no_connect && net_degree(cx.board(), *net) > 1)
}

/// The voltage of a net, or of the nearest rail that feeds it through a filter
fn volts_near(cx: &Circuit, net: NetId) -> Reading {
    let mut rails: Vec<(f64, Known)> = near(cx, net, FILTER_OHMS_MAX, &|e, _| series_ohms(e))
        .into_iter()
        .filter(|(n, _)| *n == net || cx.power.is_rail(*n))
        .filter_map(|(n, ohms)| Some((ohms, cx.volts(n).ok()?)))
        .collect();
    rails.sort_by(|a, b| a.0.total_cmp(&b.0));
    match rails.into_iter().next() {
        Some((_, volts)) => Ok(volts),
        None => cx.volts(net),
    }
}

/// What a person states for all shunts
struct Stated {
    current: Option<Known>,
    gain: Option<Known>,
    full_scale: Option<Known>,
    bits: Option<Known>,
}

/// What reads a shunt, and how
struct Reader {
    /// `U1`, `U1 channel B`, `U8.11`
    label: String,
    /// The parts and nets it is about beside the shunt
    parts: Vec<PartId>,
    nets: Vec<NetId>,
    /// The end of the shunt where the current that raises the output comes in
    hot: usize,
    /// Above 0
    gain: Amounted,
    /// The output without a current, V
    zero: Amounted,
    /// The lowest and the highest output that is read, V
    floor: Amounted,
    ceiling: Amounted,
    /// The voltage that all bits of the ADC stand for, V
    adc_volts: Amounted,
    notes: Vec<String>,
}

/// An ADC input that reads a signal
struct AdcInput {
    pin: PinId,
    /// What it measures against; missing too when a resistor to a rail or a ground scales the signal on the way
    volts: Reading,
}

/// The reference pin's net of a pin that an ADC reads: an MCU's by the vendor's pin data, another IC's by its use
/// beside one reference
fn adc_reference(cx: &Circuit, pin: PinId) -> Option<NetId> {
    let part = cx.board().pin(pin).part;
    if !cx.view.fitted(part) {
        return None;
    }
    match cx.classes.get(part) {
        PartClass::Mcu | PartClass::Soc => {
            let signals = &cx.mcu.pins.get(&pin)?.signals;
            signals
                .iter()
                .find(|s| s.peripheral.starts_with("ADC") && s.signal.starts_with("IN"))?;
            let reference = MCU_REFERENCES.iter().find_map(|name| {
                let pins = named_pins(cx.view, part, &[(*name).to_owned()]);
                pins.first().copied()
            })?;
            connected(cx, reference)
        }
        PartClass::Ic if cx.pins.what(pin) == Some(PinUse::AnalogInput) => {
            // The low side of a differential reference is on ground
            let nets: BTreeSet<NetId> = cx
                .pins
                .of_part(cx.view, part, |what| what == PinUse::Reference)
                .filter_map(|p| connected(cx, p))
                .filter(|net| !cx.power.is_ground(*net))
                .collect();
            let mut nets = nets.into_iter();
            nets.next().filter(|_| nets.next().is_none())
        }
        _ => None,
    }
}

/// Whether a pin of a fitted part on a net has a use
fn has_pin(cx: &Circuit, net: NetId, is_it: impl Fn(PartClass, PinUse) -> bool) -> bool {
    net_pins(cx.board(), net).any(|pin| {
        let part = cx.board().pin(pin).part;
        let what = cx.pins.what(pin);
        cx.view.fitted(part) && what.is_some_and(|what| is_it(cx.classes.get(part), what))
    })
}

/// The ADC inputs behind a net, over at most `ohms_max`. The ways through another amplifier's resistors are none.
fn adc_inputs(cx: &Circuit, from: NetId, ohms_max: f64, own: &[PartId]) -> Vec<AdcInput> {
    let pass = |edge: &Edge, far: NetId| {
        let is_amplifier = has_pin(cx, far, |class, what| match what {
            PinUse::Sense | PinUse::AnalogOutput => true,
            PinUse::AnalogInput => class == PartClass::Opamp,
            _ => false,
        });
        match edge.element {
            _ if is_amplifier || cx.power.is_power_net(far) => None,
            Element::PassGate => Some(0.0),
            _ => series_ohms(edge),
        }
    };
    let mut found = Vec::new();
    for (net, ohms) in near(cx, from, ohms_max, &pass) {
        let to_power = cx.conduction.edges_at(net).find(|e| {
            matches!(e.element, Element::Resistor(_))
                && cx.power.is_power_net(e.far(net))
                && !own.contains(&e.part)
        });
        for pin in net_pins(cx.board(), net) {
            let Some(reference) = adc_reference(cx, pin) else {
                continue;
            };
            // A load on the output itself takes nothing away
            let volts = match to_power.filter(|_| ohms > 0.0) {
                Some(edge) => Err(Missing::new(format!(
                    "{} changes the voltage on its way to {}: the input `full_scale` can state the highest output that is read.",
                    cx.part_name(edge.part),
                    cx.pin_name(pin)
                ))),
                None => volts_near(cx, reference),
            };
            found.push(AdcInput { pin, volts });
        }
    }
    found
}

/// A channel of a current-sense amplifier or monitor
struct SenseChannel {
    unit: AmpUnit,
    pos: PinId,
    neg: PinId,
    /// The pins that set the output without a current
    references: Vec<PinId>,
}

/// The channels of a part with a pair of sense inputs. Regulators, chargers and load switches have a class of their
/// own and give none.
fn sense_channels(cx: &Circuit, part: PartId) -> Vec<SenseChannel> {
    let board = cx.board();
    let mut units: BTreeMap<(u32, String), AmpUnit> = BTreeMap::new();
    for pin in &board.part(part).pins {
        let inst = board.pin(*pin);
        let etype = inst.etype.get().copied();
        let role = |is_positive: bool| match is_positive {
            true => AmpPin::InP,
            false => AmpPin::InN,
        };
        let named = sense_pin(&inst.name, etype)
            .map(|(is_positive, channel)| (role(is_positive), channel))
            .or_else(|| amp_pin(&inst.name, etype));
        let Some((role, channel)) = named else {
            continue;
        };
        if role != AmpPin::Out && cx.pins.what(*pin) != Some(PinUse::Sense) {
            continue;
        }
        let unit = units
            .entry((inst.unit, channel.clone()))
            .or_insert_with(|| AmpUnit {
                part,
                unit: inst.unit,
                channel,
                inp: None,
                inn: None,
                out: None,
            });
        let slot = match role {
            AmpPin::InP => &mut unit.inp,
            AmpPin::InN => &mut unit.inn,
            AmpPin::Out => &mut unit.out,
        };
        slot.get_or_insert(*pin);
    }
    let references: Vec<PinId> = cx
        .pins
        .of_part(cx.view, part, |what| what == PinUse::Reference)
        .collect();
    let channels = units.into_values().filter_map(|unit| {
        // `REF1` of channel 1; on a part of one channel every reference counts
        let is_own = |p: &PinId| {
            !unit.channel.is_empty() && board.pin(*p).name.ends_with(unit.channel.as_str())
        };
        let own: Vec<PinId> = references.iter().copied().filter(is_own).collect();
        Some(SenseChannel {
            pos: unit.inp?,
            neg: unit.inn?,
            references: match own.is_empty() {
                true => references.clone(),
                false => own,
            },
            unit,
        })
    });
    channels.collect()
}

/// The shunt that a sense channel measures: its place among all, the end at the positive input, and the resistance of
/// the filter between them. Two shunts at the same distance are no clear case.
fn measured(cx: &Circuit, channel: &SenseChannel, all: &[Shunt]) -> Option<(usize, usize, f64)> {
    let side = |pin: PinId| {
        let net = connected(cx, pin)?;
        Some(near(cx, net, FILTER_OHMS_MAX, &|e, _| series_ohms(e)))
    };
    let (pos, neg) = (side(channel.pos)?, side(channel.neg)?);
    let least = |side: &BTreeMap<NetId, f64>, taps: &BTreeSet<NetId>| {
        let ohms = taps.iter().filter_map(|net| side.get(net).copied());
        ohms.min_by(f64::total_cmp)
    };
    let mut found: Vec<(usize, usize, f64)> = Vec::new();
    for (at, shunt) in all.iter().enumerate() {
        for hot in [0, 1] {
            let [first, second] = [&shunt.taps[hot], &shunt.taps[1 - hot]];
            if let (Some(a), Some(b)) = (least(&pos, first), least(&neg, second)) {
                found.push((at, hot, a + b));
            }
        }
    }
    found.sort_by(|a, b| a.2.total_cmp(&b.2));
    match found.as_slice() {
        [one] => Some(*one),
        [one, next, ..] if one.2 < next.2 => Some(*one),
        _ => None,
    }
}

/// A figure of the part data as a known value
fn stated(
    cx: &Circuit,
    part: PartId,
    key: &str,
    unit: Unit,
    spread: impl Fn(&part_data::Figure) -> Option<Spread>,
) -> Option<Known> {
    let figure = cx.data.entries.get(&part)?.data.figures.get(key)?;
    let source = Provenance::Datasheet {
        doc: figure.doc.clone(),
    };
    let name = format!("{} {}", cx.part_name(part), key.replace('_', " "));
    Some(Known::input(name, spread(figure)?, unit, source))
}

/// The distance to a supply that an output keeps in the worst case
fn worst_margin(figure: &part_data::Figure) -> Option<Spread> {
    figure.max.or(figure.typ).map(Spread::exact)
}

/// The lowest voltage that the output of an amplifier gets to
fn output_floor(cx: &Circuit, part: PartId) -> Amounted {
    let (_, negative) = amp_supplies(cx.board(), part);
    let below = negative.into_iter().find(|net| !cx.power.is_ground(*net));
    let supply = below.map_or_else(|| Ok(Amount::exact(0.0)), |net| amount(volts_near(cx, net)));
    let footroom =
        stated(cx, part, "out_footroom", Unit::Volt, worst_margin).unwrap_or_else(|| {
            Known::assumed(
                format!("{} out footroom", cx.part_name(part)),
                Spread::exact(0.0),
                Unit::Volt,
                "0 V, no source states how near the output gets to its negative supply",
            )
        });
    combine(&[&supply, &Ok(Amount::of(footroom))], |v| v[0] + v[1])
}

/// The highest voltage that the output of an amplifier gets to
fn output_top(cx: &Circuit, part: PartId, out: PinId) -> Amounted {
    let name = cx.part_name(part);
    let supply = cx.pins.get(out).and_then(|pin| pin.supply.as_ref());
    let supply = supply.map(|net| net.value).or_else(|| {
        let (positive, _) = amp_supplies(cx.board(), part);
        let mut nets = positive.into_iter();
        nets.next().filter(|_| nets.next().is_none())
    });
    let supply = supply.ok_or_else(|| {
        Missing::new(format!(
            "The supply of {name} is not clear: the input `full_scale` can state the highest output that is read."
        ))
    })?;
    let headroom = stated(cx, part, "out_headroom", Unit::Volt, worst_margin).ok_or_else(|| {
        Missing::new(format!(
            "No source states how near the output of {name} gets to its supply: `out_headroom` in a part file or the input `full_scale` would."
        ))
    })?;
    let supply = amount(volts_near(cx, supply));
    combine(&[&supply, &Ok(Amount::of(headroom))], |v| v[0] - v[1])
}

/// The part of a reader that follows from its output: what of it is read, and by which ADC
struct Output {
    floor: Amounted,
    ceiling: Amounted,
    adc_volts: Amounted,
    adc: Option<PinId>,
}

fn output(cx: &Circuit, part: PartId, out: PinId, given: &Stated) -> Output {
    let adcs = connected(cx, out).map_or_else(Vec::new, |net| {
        adc_inputs(cx, net, ADC_SERIES_OHMS_MAX, &[])
    });
    let known = adcs.into_iter().map(|adc| Ok((adc.pin, adc.volts?)));
    let lowest = known
        .collect::<Result<Vec<(PinId, Known)>, Missing>>()
        .map(|adcs| {
            let nominal = |volts: &Known| volts.spread.nominal;
            adcs.into_iter()
                .min_by(|a, b| nominal(&a.1).total_cmp(&nominal(&b.1)))
        });
    let full_scale = given.full_scale.clone().map(Amount::of);
    let adc = lowest.as_ref().ok().and_then(Option::as_ref);
    let pin = adc.map(|(pin, _)| *pin);
    let adc_volts = match &lowest {
        Ok(Some((_, volts))) => Ok(Amount::of(volts.clone())),
        Ok(None) => full_scale.clone().ok_or_else(|| {
            Missing::new(format!(
                "No ADC input with a known reference reads the output of {}: the input `full_scale` can state its full scale.",
                cx.part_name(part)
            ))
        }),
        Err(missing) => full_scale.clone().ok_or_else(|| missing.clone()),
    };
    let ceiling = match (full_scale, &lowest) {
        (Some(full_scale), _) => Ok(full_scale),
        (None, Ok(None)) => output_top(cx, part, out),
        (None, _) => combine(&[&output_top(cx, part, out), &adc_volts], |v| {
            v[0].min(v[1])
        }),
    };
    let floor = output_floor(cx, part);
    Output {
        // An ADC reads no negative voltage
        floor: match pin {
            Some(_) => combine(&[&floor], |v| v[0].max(0.0)),
            None => floor,
        },
        ceiling,
        adc_volts,
        adc: pin,
    }
}

/// The voltage of a reference pin's net: a supply, or the tap of a divider that nothing loads
fn reference_volts(cx: &Circuit, net: NetId) -> Amounted {
    let divider = match cx.power.is_power_net(net) {
        true => None,
        false => Divider::at(cx.view, cx.classes, cx.values, cx.power, net),
    };
    let Some(divider) = divider else {
        return amount(volts_near(cx, net));
    };
    let top = amount(volts_near(cx, divider.top.end));
    let ohms: Vec<Amounted> = divider
        .parts()
        .into_iter()
        .map(|part| amount(cx.main_value(part)))
        .collect();
    let chain = Chain {
        top: divider
            .top
            .elements
            .iter()
            .rev()
            .map(|e| e.resistors.len())
            .collect(),
        bottom: divider
            .bottom
            .elements
            .iter()
            .map(|e| e.resistors.len())
            .collect(),
    };
    let from: Vec<&Amounted> = std::iter::once(&top).chain(&ohms).collect();
    combine(&from, move |v| v[0] * chain.ratio(&v[1..]))
}

/// The output of a current-sense amplifier without a current: 0 V without a reference pin, else the mean of the
/// reference pins (TI, INA240 datasheet SBOS662C, the section on the reference pins)
fn zero_of(cx: &Circuit, references: &[PinId]) -> Amounted {
    if references.is_empty() {
        return Ok(Amount::exact(0.0));
    }
    let volts = |pin: &PinId| {
        let net = connected(cx, *pin).ok_or_else(|| {
            Missing::new(format!(
                "{} sets the output without a current and is on no net.",
                cx.pin_name(*pin)
            ))
        })?;
        reference_volts(cx, net)
    };
    let volts: Vec<Amounted> = references.iter().map(volts).collect();
    let from: Vec<&Amounted> = volts.iter().collect();
    combine(&from, |v| v.iter().sum::<f64>() / v.len() as f64)
}

/// The gain of the shunt voltage where nothing amplifies it
fn no_gain(rule: &str) -> Amounted {
    let source = Provenance::Derived {
        rule: rule.to_owned(),
    };
    let known = Known::input("Gain", Spread::exact(1.0), Unit::One, source);
    Ok(Amount::of(known))
}

fn sense_reader(
    cx: &Circuit,
    channel: &SenseChannel,
    (hot, filter): (usize, f64),
    given: &Stated,
) -> Reader {
    let part = channel.unit.part;
    let name = cx.part_name(part);
    let full_scale = given.full_scale.clone().map(Amount::of).ok_or_else(|| {
        Missing::new(format!(
            "No source states the full scale of {name}, which has no output pin: the input `full_scale` can state it."
        ))
    });
    // A monitor has a sign: TI, INA226 datasheet SBOS547C, the shunt voltage register, where 7FFF is the full scale
    let mut reader = Reader {
        label: channel.unit.label(cx.board()),
        parts: vec![part],
        nets: Vec::new(),
        hot,
        gain: no_gain("the monitor reads the shunt voltage itself"),
        zero: Ok(Amount::exact(0.0)),
        floor: combine(&[&full_scale], |v| 0.0 - v[0]),
        ceiling: full_scale.clone(),
        adc_volts: combine(&[&full_scale], |v| 2.0 * v[0]),
        notes: Vec::new(),
    };
    let Some(out) = channel.unit.out else {
        if full_scale.is_ok() {
            reader.notes.push(format!(
                "{name} is taken to measure both directions, with one of the ADC bits as the sign. One that measures a single direction starts at 0 A and has steps half as large."
            ));
        }
        return reader;
    };
    let of_part = || {
        stated(cx, part, "gain", Unit::One, |f| {
            let typ = f.typ?;
            Some(Spread::new(f.min.unwrap_or(typ), typ, f.max.unwrap_or(typ)))
        })
    };
    let gain = given.gain.clone().or_else(of_part).ok_or_else(|| {
        Missing::new(format!(
            "No source states the gain of {name}: `gain` in a part file for its MPN or the input `gain` would."
        ))
    });
    reader.gain = amount(gain);
    reader.zero = zero_of(cx, &channel.references);
    reader.take(cx, output(cx, part, out, given), out);
    if filter > 0.0 {
        reader.notes.push(format!(
            "The resistors between the shunt and {name} can lower its gain. The figures leave that out; the datasheet of {name} says by how much."
        ));
    }
    reader
}

impl Reader {
    fn take(&mut self, cx: &Circuit, output: Output, out: PinId) {
        self.nets.extend(cx.board().pin(out).net);
        self.parts
            .extend(output.adc.map(|pin| cx.board().pin(pin).part));
        self.floor = output.floor;
        self.ceiling = output.ceiling;
        self.adc_volts = output.adc_volts;
    }
}

/// An op-amp input's resistors with what they lead to
struct Arm {
    node: Node,
    /// In series; empty when the input is on the node directly
    resistors: Vec<PartId>,
}

/// The op-amp channel whose resistors are followed, at one shunt
struct Stage<'a> {
    cx: &'a Circuit<'a>,
    shunt: &'a Shunt,
    out: NetId,
}

impl Stage<'_> {
    /// What a net is to the network, when it has a voltage of its own
    fn node(&self, net: NetId) -> Option<Node> {
        let end = self.shunt.taps.iter().position(|taps| taps.contains(&net));
        if let Some(end) = end {
            return Some(Node::Shunt(end));
        }
        if net == self.out {
            return Some(Node::Output);
        }
        let is_driven = self.cx.power.is_power_net(net)
            || has_pin(self.cx, net, |_, what| what == PinUse::AnalogOutput);
        is_driven.then_some(Node::Level(net))
    }

    /// The arms of an input; `None` for a network that is not understood
    fn arms(&self, input: PinId) -> Option<Vec<Arm>> {
        let cx = self.cx;
        let net = connected(cx, input)?;
        let direct = near(cx, net, 0.0, &|e, _| series_ohms(e))
            .into_keys()
            .find_map(|n| self.node(n));
        if let Some(node) = direct {
            return Some(vec![Arm {
                node,
                resistors: Vec::new(),
            }]);
        }
        let mut arms = Vec::new();
        for edge in cx.conduction.edges_at(net) {
            if matches!(edge.element, Element::Resistor(_)) {
                arms.extend(self.follow(net, edge)?);
            }
        }
        Some(arms)
    }

    /// Follows a resistor from an input to a net with a voltage of its own. `None`: something else has a part in it;
    /// `Some(None)`: it leads nowhere, so no current flows.
    fn follow(&self, from: NetId, first: &Edge) -> Option<Option<Arm>> {
        let cx = self.cx;
        let (mut edge, mut net) = (first, first.far(from));
        let mut resistors = Vec::new();
        while resistors.len() < ARM_RESISTORS_MAX {
            let ohms = match edge.element {
                Element::Resistor(ohms) => ohms?,
                _ => return None,
            };
            if ohms <= 0.0 {
                return None;
            }
            resistors.push(edge.part);
            if let Some(node) = self.node(net) {
                return Some(Some(Arm { node, resistors }));
            }
            let is_quiet = net_pins(cx.board(), net)
                .map(|pin| cx.board().pin(pin).part)
                .filter(|part| cx.view.fitted(*part))
                .map(|part| cx.classes.get(part))
                .all(|class| {
                    class.is_resistor() || class.is_capacitor() || class == PartClass::TestPoint
                });
            if !is_quiet {
                return None;
            }
            let here = edge.pins;
            let mut others = cx
                .conduction
                .edges_at(net)
                .filter(move |e| e.pins != here && !matches!(e.element, Element::Capacitor(_)));
            let Some(next) = others.next() else {
                return Some(None);
            };
            if others.next().is_some() {
                return None;
            }
            (edge, net) = (next, next.far(net));
        }
        None
    }

    /// The network around the op-amp when it reads the shunt: with a feedback resistor to the inverting input only,
    /// and with an arm at the end above the ground, or at both ends
    fn network(&self, unit: &AmpUnit) -> Option<(Network, Vec<Amounted>)> {
        let (plus, minus) = (self.arms(unit.inp?)?, self.arms(unit.inn?)?);
        let is_fed_back = |arms: &[Arm]| arms.iter().any(|a| a.node == Node::Output);
        let is_direct = |arms: &[Arm]| arms.iter().any(|a| a.resistors.is_empty());
        let nodes = |arms: &[Arm]| arms.iter().map(|a| a.node).collect();
        let network = Network {
            plus: nodes(&plus),
            minus: nodes(&minus),
        };
        let reads = match self.shunt.above_ground(self.cx) {
            Some(end) => network.has(Node::Shunt(end)),
            None => network.has(Node::Shunt(0)) && network.has(Node::Shunt(1)),
        };
        // An inverting input that is held elsewhere than at the output is a comparator's
        let is_held = is_direct(&minus) && minus[0].node != Node::Output;
        if plus.is_empty() || is_fed_back(&plus) || !is_fed_back(&minus) || is_held || !reads {
            return None;
        }
        let ohms = plus.iter().chain(&minus).map(|arm| {
            if arm.resistors.is_empty() {
                return Ok(Amount::exact(1.0));
            }
            let in_series: Vec<Amounted> = arm
                .resistors
                .iter()
                .map(|p| amount(self.cx.main_value(*p)))
                .collect();
            combine(&in_series.iter().collect::<Vec<_>>(), |r| r.iter().sum())
        });
        Some((network, ohms.collect()))
    }
}

/// An op-amp that amplifies the shunt voltage: non-inverting or inverting at a grounded shunt, or as a difference
/// amplifier
fn op_amp_reader(cx: &Circuit, shunt: &Shunt, unit: &AmpUnit, given: &Stated) -> Option<Reader> {
    let out = unit.out?;
    let stage = Stage {
        cx,
        shunt,
        out: connected(cx, out)?,
    };
    let (network, ohms) = stage.network(unit)?;
    let ohms: Vec<&Amounted> = ohms.iter().collect();
    let weight = |node: Node| {
        let network = network.clone();
        combine(&ohms, move |r| network.weight(node, r))
    };
    let ends = [weight(Node::Shunt(0)), weight(Node::Shunt(1))];
    let rises = |end: usize| ends[end].as_ref().is_ok_and(|w| w.nominal() > 0.0);
    let grounded = shunt.above_ground(cx);
    let hot = match grounded {
        Some(end) if rises(end) || ends[end].is_err() => end,
        Some(end) => 1 - end,
        None => usize::from(rises(1)),
    };
    let from_network = match grounded {
        Some(end) => combine(&[&ends[end]], |w| w[0].abs()),
        None => ends[hot].clone(),
    };

    let mut levels: Vec<NetId> = Vec::new();
    for node in network.plus.iter().chain(&network.minus) {
        if let Node::Level(net) = node
            && !cx.power.is_ground(*net)
            && !levels.contains(net)
        {
            levels.push(*net);
        }
    }
    let mut shares: Vec<Amounted> = levels
        .iter()
        .map(|net| {
            let volts = reference_volts(cx, *net);
            combine(&[&weight(Node::Level(*net)), &volts], |v| v[0] * v[1])
        })
        .collect();
    if grounded.is_none() {
        // What is common to both ends reaches the output as far as the resistors do not match
        let [first, second] = shunt.ends;
        let volts = amount(volts_near(cx, first).or_else(|_| volts_near(cx, second)));
        shares.push(combine(&[&ends[0], &ends[1], &volts], |v| {
            (v[0] + v[1]) * v[2]
        }));
    }
    let zero = combine(&shares.iter().collect::<Vec<_>>(), |v| {
        // An empty sum is -0.0
        0.0 + v.iter().sum::<f64>()
    });

    let mut reader = Reader {
        label: unit.label(cx.board()),
        parts: vec![unit.part],
        nets: levels,
        hot,
        gain: given
            .gain
            .clone()
            .map_or(from_network, |known| Ok(Amount::of(known))),
        zero,
        floor: Ok(Amount::exact(0.0)),
        ceiling: Ok(Amount::exact(0.0)),
        adc_volts: Ok(Amount::exact(0.0)),
        notes: Vec::new(),
    };
    reader.take(cx, output(cx, unit.part, out, given), out);
    Some(reader)
}

/// The ADC inputs that read a grounded shunt without an amplifier
fn adc_readers(cx: &Circuit, shunt: &Shunt, given: &Stated) -> Vec<Reader> {
    let Some(end) = shunt.above_ground(cx) else {
        return Vec::new();
    };
    if cx.power.is_power_net(shunt.ends[end]) {
        return Vec::new();
    }
    let mut readers: BTreeMap<PinId, Reader> = BTreeMap::new();
    for tap in &shunt.taps[end] {
        for adc in adc_inputs(cx, *tap, FILTER_OHMS_MAX, &shunt.parts) {
            let full_scale = given.full_scale.clone().map(Amount::of);
            let volts = amount(adc.volts).or_else(|missing| full_scale.clone().ok_or(missing));
            readers.entry(adc.pin).or_insert_with(|| Reader {
                label: cx.pin_name(adc.pin),
                parts: vec![cx.board().pin(adc.pin).part],
                nets: Vec::new(),
                hot: end,
                gain: no_gain("the ADC reads the shunt voltage itself"),
                zero: Ok(Amount::exact(0.0)),
                floor: Ok(Amount::exact(0.0)),
                ceiling: full_scale.map_or_else(|| volts.clone(), Ok),
                adc_volts: volts,
                notes: Vec::new(),
            });
        }
    }
    readers.into_values().collect()
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let given = Stated {
        current: inputs.known("current", "Current"),
        gain: inputs.known("gain", "Gain"),
        full_scale: inputs.known("full_scale", "Full scale"),
        bits: inputs.known("bits", "ADC bits"),
    };
    let all = shunts(cx);
    let mut readers: Vec<Vec<Reader>> = all.iter().map(|_| Vec::new()).collect();
    for part in cx.view.fitted_components() {
        match cx.classes.get(part) {
            PartClass::Ic => {
                for channel in sense_channels(cx, part) {
                    if let Some((at, hot, filter)) = measured(cx, &channel, &all) {
                        readers[at].push(sense_reader(cx, &channel, (hot, filter), &given));
                    }
                }
            }
            PartClass::Opamp => {
                for unit in amp_units(cx.board(), part) {
                    for (at, shunt) in all.iter().enumerate() {
                        readers[at].extend(op_amp_reader(cx, shunt, &unit, &given));
                    }
                }
            }
            _ => {}
        }
    }
    let mut entries = Vec::new();
    for (shunt, mut readers) in all.iter().zip(readers) {
        readers.extend(adc_readers(cx, shunt, &given));
        let current = current(cx, shunt, &all, &given);
        let found = |reader| Found {
            cx,
            shunt,
            ohms: shunt.ohms(cx),
            current: current.clone(),
            bits: given.bits.clone(),
            reader,
        };
        let is_shunt = shunt.is_four_terminal
            || shunt
                .parts
                .iter()
                .any(|p| cx.roles.has(*p, PassiveRole::Shunt));
        if !readers.is_empty() {
            entries.extend(readers.iter().map(|r| found(Some(r)).entry()));
        } else if is_shunt && !shunt.is_damping(cx) {
            entries.push(found(None).entry());
        }
    }
    Answer::of(
        entries,
        "The board has no current shunt: no resistor below 1 Ω that an amplifier or an ADC measures across, or that is in series with a load.",
    )
}

/// The current through a shunt: the input, else the lower of the currents stated for its nets, because a rail in front
/// of it may feed more. A net that another shunt leaves too says nothing about this one.
fn current(cx: &Circuit, shunt: &Shunt, all: &[Shunt], given: &Stated) -> Amounted {
    if let Some(known) = &given.current {
        return Ok(Amount::of(known.clone()));
    }
    let is_ground = |net: &NetId| cx.power.is_ground(*net);
    let nets: Vec<NetId> = shunt
        .ends
        .iter()
        .copied()
        .filter(|n| !is_ground(n))
        .collect();
    let is_shared = |net: NetId| {
        all.iter()
            .any(|other| other.ends != shunt.ends && other.ends.contains(&net))
    };
    let stated = nets
        .iter()
        .filter(|net| !is_shared(**net))
        .filter_map(|net| Some((*net, cx.project.currents.get(net)?)))
        .filter(|(_, fact)| fact.value > 0.0)
        .min_by(|a, b| a.1.value.total_cmp(&b.1.value));
    let Some((net, fact)) = stated else {
        let own: Vec<&str> = nets
            .iter()
            .filter(|net| !is_shared(**net))
            .map(|net| cx.net_name(*net))
            .collect();
        let where_to = match own.is_empty() {
            true => "the input `current` can state it".to_owned(),
            false => format!(
                "the project file can state it as `current` of {}, or the input `current`",
                own.join(" or ")
            ),
        };
        return Err(Missing::new(format!(
            "No source states the current through {}: {where_to}.",
            shunt.names(cx)
        )));
    };
    let name = format!("{} current", cx.net_name(net));
    let spread = Spread::exact(fact.value);
    let source = fact.source.clone();
    Ok(Amount::of(Known::input(name, spread, Unit::Ampere, source)))
}

/// A shunt with one of its readers, or with none
struct Found<'a> {
    cx: &'a Circuit<'a>,
    shunt: &'a Shunt,
    /// Of each parallel resistor
    ohms: Vec<Amounted>,
    current: Amounted,
    bits: Option<Known>,
    reader: Option<&'a Reader>,
}

/// The currents that a reader takes, positive in the direction it is there for
struct Range {
    /// 1 when a current in that direction raises the output, else -1
    sign: f64,
    low: Amounted,
    high: Amounted,
}

impl Range {
    /// The highest current in that direction; 0 when the output cannot follow it at all
    fn highest(&self) -> Amounted {
        combine(&[&self.high], |v| v[0].max(0.0))
    }
}

impl Found<'_> {
    /// A value computed from the resistors
    fn by_ohms(&self, formula: impl Fn(&[f64]) -> f64 + 'static) -> Amounted {
        combine(&self.ohms.iter().collect::<Vec<_>>(), formula)
    }

    /// A value computed from another one, which comes first, and the resistors
    fn by_ohms_and(
        &self,
        first: &Amounted,
        formula: impl Fn(f64, &[f64]) -> f64 + 'static,
    ) -> Amounted {
        let from: Vec<&Amounted> = std::iter::once(first).chain(&self.ohms).collect();
        combine(&from, move |v| formula(v[0], &v[1..]))
    }

    fn entry(&self) -> Entry {
        let cx = self.cx;
        let names = self.shunt.names(cx);
        let title = match self.reader {
            Some(reader) => format!("{names} with {}", reader.label),
            None => names,
        };
        let mut entry = Entry::new(title)
            .about(self.shunt.parts.iter().copied())
            .about(self.shunt.ends);
        let limits: Vec<Reading> = (0..self.ohms.len()).map(|at| self.limit(at)).collect();
        let limit = lowest(&limits);
        entry.figures = self.figures(&limit);
        entry.tables.push(self.resistors(&limits));
        if is_over(&self.current, &limit) {
            entry
                .notes
                .push("The current is higher than the rated power of the resistors allows.".into());
        }
        match self.reader {
            Some(reader) => {
                entry = entry
                    .about(reader.parts.iter().copied())
                    .about(reader.nets.iter().copied());
                self.measurement(reader, &mut entry);
            }
            None => {
                let (note, parts) = self.unread();
                entry.notes.push(note);
                entry = entry.about(parts);
            }
        }
        entry
    }

    /// The note for a shunt without a reader, and the parts that it names
    fn unread(&self) -> (String, BTreeSet<PartId>) {
        let cx = self.cx;
        let roles = self.shunt.parts.iter();
        let parts: BTreeSet<PartId> = roles
            .filter_map(|p| cx.roles.find(*p, PassiveRole::Shunt))
            .flat_map(|fact| &fact.value.serves)
            .map(|pin| cx.board().pin(*pin).part)
            .collect();
        let names: Vec<&str> = parts.iter().map(|p| cx.part_name(*p)).collect();
        let note = match names.is_empty() {
            true => "No amplifier and no ADC of the board reads this shunt.".to_owned(),
            false => format!(
                "{} is connected to this shunt, but how it measures the current is not clear.",
                names.join(", ")
            ),
        };
        (note, parts)
    }

    fn figures(&self, limit: &Reading) -> Vec<Figure> {
        let volts = self.by_ohms_and(&self.current, |i, r| i * parallel(r));
        let watts = self.by_ohms_and(&self.current, |i, r| i * i * parallel(r));
        vec![
            Figure::new(
                "Current",
                "The current through the shunt that the other figures are for.",
                &reading(&self.current, Unit::Ampere),
            ),
            Figure::new(
                "Shunt voltage",
                "The voltage across the shunt at that current.",
                &reading(&volts, Unit::Volt),
            ),
            Figure::new(
                "Power",
                "The power that the shunt turns into heat at that current, all its resistors together.",
                &reading(&watts, Unit::Watt),
            ),
            Figure::new(
                "Resistance",
                "The resistance of the shunt, with parallel resistors as one.",
                &reading(&self.by_ohms(parallel), Unit::Ohm),
            ),
            Figure::new(
                "Highest current, resistors",
                "The highest current at which no resistor is over its rated power, with the tolerances at their worst.",
                limit,
            ),
        ]
    }

    /// The highest current through the shunt that one resistor takes
    fn limit(&self, at: usize) -> Reading {
        let part = self.shunt.parts[at];
        let watts = self
            .cx
            .param(part, PassiveParam::Power, Unit::Watt, f64::min);
        let amps = self.by_ohms_and(&amount(watts), move |p, r| amps_at_power(p, r, at));
        reading(&amps, Unit::Ampere).map(|known| Known {
            spread: Spread::exact(known.spread.low),
            ..known
        })
    }

    fn resistors(&self, limits: &[Reading]) -> Table {
        let mut table = Table::new(
            "Resistors",
            &[
                ("Part", "Each resistor of the shunt"),
                ("Value", "The resistance"),
                ("Current", "Its share of the current"),
                ("Power", "The power it turns into heat"),
                (
                    "Highest current",
                    "The current through the whole shunt that brings this resistor to its rated power",
                ),
            ],
        );
        for (at, part) in self.shunt.parts.iter().enumerate() {
            let amps = self.by_ohms_and(&self.current, move |i, r| i * parallel(r) / r[at]);
            let watts =
                self.by_ohms_and(&self.current, move |i, r| (i * parallel(r)).powi(2) / r[at]);
            table.row(vec![
                Cell::item(*part),
                reading(&self.ohms[at], Unit::Ohm).into(),
                reading(&amps, Unit::Ampere).into(),
                reading(&watts, Unit::Watt).into(),
                limits[at].clone().into(),
            ]);
        }
        table
    }

    /// The current that brings the output to a voltage, positive where it raises the output
    fn amps_at(&self, output: &Amounted, reader: &Reader) -> Amounted {
        let ohms = self.by_ohms(parallel);
        combine(&[output, &reader.zero, &ohms, &reader.gain], |v| {
            amps_at_output(v[0], v[1], v[2], v[3])
        })
    }

    fn range(&self, reader: &Reader) -> Range {
        let down = self.amps_at(&reader.floor, reader);
        let up = self.amps_at(&reader.ceiling, reader);
        let is_rising = match self.shunt.above_ground(self.cx) {
            // The current of a load flows to the ground
            Some(end) => reader.hot == end,
            // Which way it flows is not drawn: the one that the amplifier measures
            None => match (&down, &up) {
                (Ok(down), Ok(up)) => up.nominal() >= -down.nominal() * ONE_WAY_SHARE,
                _ => true,
            },
        };
        let negative = |amps: &Amounted| combine(&[amps], |v| 0.0 - v[0]);
        match is_rising {
            true => Range {
                sign: 1.0,
                low: down,
                high: up,
            },
            false => Range {
                sign: -1.0,
                low: negative(&up),
                high: negative(&down),
            },
        }
    }

    /// Adds the figures, the curve and the notes of what reads the shunt
    fn measurement(&self, reader: &Reader, entry: &mut Entry) {
        let range = self.range(reader);
        let sign = range.sign;
        let highest = range.highest();
        let ohms = self.by_ohms(parallel);
        let output = combine(
            &[&reader.zero, &self.current, &ohms, &reader.gain],
            move |v| v[0] + sign * v[1] * v[2] * v[3],
        );
        let used = combine(&[&self.current, &highest], |v| 100.0 * v[0] / v[1]);
        let bits = self.bits.clone().map(Amount::of).ok_or_else(|| {
            Missing::new("The bits of the ADC are not known: the input `bits` can state them.")
        });
        let step = combine(&[&bits, &reader.adc_volts, &ohms, &reader.gain], |v| {
            v[1] / v[0].exp2() / (v[2] * v[3])
        });
        entry.figures.extend([
            Figure::new(
                "Gain",
                "How much the output moves for each volt across the shunt.",
                &reading(&reader.gain, Unit::One),
            ),
            Figure::new(
                "Output at the current",
                "The voltage that the amplifier would give at that current, also where it cannot get there.",
                &reading(&output, Unit::Volt),
            ),
            Figure::new(
                "Output without current",
                "The voltage that the amplifier gives when no current flows.",
                &reading(&reader.zero, Unit::Volt),
            ),
            measured_range(&range),
            Figure::new(
                "Highest measured current",
                "The current at which the output reaches the end of what is read.",
                &reading(&highest, Unit::Ampere),
            ),
            Figure::new(
                "Range used",
                "The current as a share of the highest measured current; much below 100 % wastes resolution.",
                &reading(&used, Unit::Percent),
            ),
            Figure::new(
                "Current per ADC step",
                "The smallest change of the current that the ADC can tell apart, without noise and errors.",
                &reading(&step, Unit::Ampere),
            ),
        ]);
        entry
            .curves
            .extend(self.curve(reader, &range, &ohms, &output));
        entry.notes.extend(self.range_note(&highest));
        entry.notes.extend(reader.notes.iter().cloned());
    }

    fn range_note(&self, highest: &Amounted) -> Option<String> {
        let amps = self.current.as_ref().ok()?.nominal();
        let highest = reading(highest, Unit::Ampere).ok()?.spread;
        if amps > highest.nominal {
            Some(format!(
                "The current is higher than what is measured: the reading stops at {}.",
                Unit::Ampere.show(highest.nominal)
            ))
        } else if amps > highest.low {
            Some(format!(
                "With the tolerances at their worst the reading stops at {}, below the current.",
                Unit::Ampere.show(highest.low)
            ))
        } else {
            None
        }
    }

    /// The output over the current, across the measured range, with the tolerances as two more lines
    fn curve(
        &self,
        reader: &Reader,
        range: &Range,
        ohms: &Amounted,
        output: &Amounted,
    ) -> Option<Curve> {
        let (low, high) = (
            range.low.as_ref().ok()?.nominal(),
            range.high.as_ref().ok()?.nominal(),
        );
        if !(low.is_finite() && high.is_finite() && low < high) {
            return None;
        }
        let sign = range.sign;
        let slope = combine(&[ohms, &reader.gain], move |v| sign * v[0] * v[1]);
        let slope = reading(&slope, Unit::One).ok()?.spread;
        let zero = reading(&reader.zero, Unit::Volt).ok()?.spread;
        let over = (low, high, CURVE_POINTS);
        let axes = (
            Axis::linear("Current", Unit::Ampere),
            Axis::linear("Output", Unit::Volt),
        );
        let mut curve =
            Curve::new("Output over current", axes.0, axes.1)
                .line("Nominal", over, |i| zero.nominal + i * slope.nominal);
        if !(slope.is_exact() && zero.is_exact()) {
            curve = curve
                .line("Lowest", over, |i| {
                    zero.low + (i * slope.low).min(i * slope.high)
                })
                .line("Highest", over, |i| {
                    zero.high + (i * slope.low).max(i * slope.high)
                });
        }
        if let (Ok(amps), Ok(volts)) = (&self.current, output) {
            curve = curve.mark("On this board", amps.nominal(), volts.nominal());
        }
        Some(curve)
    }
}

fn measured_range(range: &Range) -> Figure {
    const HELP: &str = "The currents that the output can follow, nominal. A negative current flows against the usual direction.";
    let ends = |low: &Amounted, high: &Amounted| -> Result<(Known, Known), Missing> {
        Ok((reading(low, Unit::Ampere)?, reading(high, Unit::Ampere)?))
    };
    match ends(&range.low, &range.high) {
        Ok((low, high)) if low.spread.nominal > high.spread.nominal => Figure::of(
            "Measured range",
            HELP,
            Value::unknown(
                "The lowest output that is read is above the highest one: the supply or the full scale is too low.",
            ),
            Vec::new(),
        ),
        Ok((low, high)) => {
            let value = Value::range(low.spread.nominal, high.spread.nominal, Unit::Ampere);
            let mut inputs = low.inputs;
            for input in high.inputs {
                if !inputs.contains(&input) {
                    inputs.push(input);
                }
            }
            Figure::of("Measured range", HELP, value, inputs)
        }
        Err(missing) => Figure::of(
            "Measured range",
            HELP,
            Value::unknown(missing.0),
            Vec::new(),
        ),
    }
}

/// The lowest limit of the resistors; one that is not known makes the whole unknown
fn lowest(limits: &[Reading]) -> Reading {
    let mut least: Option<&Known> = None;
    for limit in limits {
        let limit = limit.as_ref().map_err(Clone::clone)?;
        if least.is_none_or(|l| limit.spread.nominal < l.spread.nominal) {
            least = Some(limit);
        }
    }
    least
        .cloned()
        .ok_or_else(|| Missing::new("The shunt has no resistor."))
}

fn is_over(current: &Amounted, limit: &Reading) -> bool {
    match (current, limit) {
        (Ok(current), Ok(limit)) => current.nominal() > limit.spread.nominal,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    #[test]
    fn a_non_inverting_stage() {
        // 19 kΩ from the output, 1 kΩ to the ground: 1 + 19
        let ground = Node::Level(NetId::from_index(0));
        let network = Network {
            plus: vec![Node::Shunt(0)],
            minus: vec![Node::Output, ground],
        };
        let ohms = [1.0, 19e3, 1e3];
        close(network.weight(Node::Shunt(0), &ohms), 20.0);
        close(network.weight(ground, &ohms), -19.0);
    }

    #[test]
    fn a_difference_amplifier_with_an_offset() {
        // 1 kΩ and 50 kΩ on both sides: 50 times the difference, and the reference as it is
        let reference = Node::Level(NetId::from_index(0));
        let network = Network {
            plus: vec![Node::Shunt(0), reference],
            minus: vec![Node::Shunt(1), Node::Output],
        };
        let ohms = [1e3, 50e3, 1e3, 50e3];
        close(network.weight(Node::Shunt(0), &ohms), 50.0);
        close(network.weight(Node::Shunt(1), &ohms), -50.0);
        close(network.weight(reference, &ohms), 1.0);
    }

    #[test]
    fn the_current_of_parallel_resistors() {
        // 10 mΩ and 30 mΩ: 7.5 mΩ. 1 W in the first is 10 A through it, three quarters of the whole
        let ohms = [10e-3, 30e-3];
        close(parallel(&ohms), 7.5e-3);
        close(amps_at_power(1.0, &ohms, 0), 10.0 / 0.75);
        // 3.3 V with the zero at 1.65 V, 10 mΩ and a gain of 50
        close(amps_at_output(3.3, 1.65, 10e-3, 50.0), 3.3);
    }

    #[test]
    fn a_shared_source_has_one_value_at_a_time() {
        // The supply less half of itself: half the supply at both ends, not a mix of the two
        let supply = Ok(Amount::of(Known::assumed(
            "VDD",
            Spread::new(3.0, 3.3, 3.6),
            Unit::Volt,
            "test",
        )));
        let half = combine(&[&supply], |v| v[0] / 2.0);
        let room = combine(&[&supply, &half], |v| v[0] - v[1]);
        let spread = reading(&room, Unit::Volt).unwrap().spread;
        close(spread.low, 1.5);
        close(spread.high, 1.8);
    }
}
