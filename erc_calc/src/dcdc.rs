//! DC-DC converters (RPT-3, RPT-4): the inductor current against the saturation of the inductor, the ripple at the
//! input and output capacitors, and the losses of the MOSFETs outside the converter.
//!
//! `erc_analysis::power_tree` finds the converters, `erc_analysis::calc::ripple` has the currents of a power stage.
//! Here is what those two leave out: the voltage ripple and the losses on plain numbers, the inductors and transistors
//! around a switching node, and the controllers that have no pin on it.
//!
//! Not a converter of this kind: an inductor that filters a supply (no switching node), a stage with a second winding
//! or a coupling capacitor (SEPIC, Ćuk, flyback), an inductor to the ground (a negative output), a buck-boost stage
//! with two switching nodes, a module with its inductor inside, and the half-bridge of a motor.

use crate::circuit::Circuit;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Input, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::calc::bias::fraction_left;
use erc_analysis::calc::ripple::{Stage, Topology, Wave};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::part_data::Figure as PartFigure;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// The largest current-sense resistor in the path of the output or input current, Ω
const SENSE_OHMS_MAX: f64 = 0.1;
/// The largest resistor between a controller and the gate it drives, Ω
const GATE_OHMS_MAX: f64 = 100.0;
/// The least capacitance that counts where a larger capacitor is there too, F
const FARADS_MIN: f64 = 1e-6;
/// The ripple of the inductor current as a share of its mean where the part data recommend none (TI SLVA477C and
/// SLVA372D: 20 % to 40 %)
const RIPPLE_RATIO_ASSUMED: f64 = 0.3;
/// How much a MOSFET's on-resistance rises from 25 °C to a hot junction where no input states it
const HOT_FACTOR_ASSUMED: f64 = 1.5;
/// The forward voltage of a MOSFET's body diode where no source states it, V
const BODY_DIODE_ASSUMED: f64 = 1.0;
/// How far the curves go past the values on the board
const CURVE_PAST: f64 = 1.25;
const CURVE_POINTS: usize = 100;
/// The names of a pin whose resistor sets the switching frequency
const FREQUENCY_PINS: [&str; 6] = ["RT", "FSW", "FREQ", "FSET", "RFREQ", "ROSC"];

/// The capacitors, inductor current and MOSFET losses of each DC-DC converter.
pub static CALC: Calculation = Calculation {
    name: "dcdc",
    title: "DC-DC converters",
    summary: "The capacitors, inductor current and MOSFET losses of each DC-DC converter.",
    features: &["RPT-3", "RPT-4"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "converter",
        title: "Converter",
        help: "Only the outputs of this part. Without it every converter counts, and the other inputs hold for all.",
        kind: InputKind::Part,
    },
    number(
        "input",
        "Input voltage",
        "The voltage that the converter runs from. Without it, the voltage of its input net counts.",
        Unit::Volt,
        1e4,
    ),
    number(
        "output",
        "Output voltage",
        "The voltage that the converter makes. Without it, the voltage of its output net counts.",
        Unit::Volt,
        1e4,
    ),
    number(
        "current",
        "Output current",
        "The current that the converter gives. Without it, the largest current that the project states for the output counts, else the largest the part is rated for.",
        Unit::Ampere,
        1e4,
    ),
    number(
        "frequency",
        "Switching frequency",
        "How often the converter switches. Without it, the part data and the resistor at the timing pin count.",
        Unit::Hertz,
        1e9,
    ),
    number(
        "gate",
        "Gate drive voltage",
        "The gate-source voltage that turns the external MOSFETs on. Without it, the part data of the controller count.",
        Unit::Volt,
        100.0,
    ),
    number(
        "edge",
        "Switching time",
        "How long the voltage and the current of a MOSFET overlap at each turn-on and each turn-off, in seconds (20e-9). No part data state it.",
        Unit::Second,
        1e-3,
    ),
    number(
        "dead",
        "Dead time",
        "How long both MOSFETs are off at each change between them, in seconds (30e-9). No part data state it.",
        Unit::Second,
        1e-3,
    ),
    InputSpec {
        key: "hot",
        title: "On-resistance when hot",
        help: "How many times its value at 25 °C the on-resistance of a warm MOSFET has. Without it, 1.5 is assumed.",
        kind: InputKind::Number {
            unit: Unit::One,
            default: None,
            min: 1.0,
            max: 4.0,
        },
    },
];

/// An input that takes a positive number and has no default
const fn number(
    key: &'static str,
    title: &'static str,
    help: &'static str,
    unit: Unit,
    max: f64,
) -> InputSpec {
    InputSpec {
        key,
        title,
        help,
        kind: InputKind::Number {
            unit,
            default: None,
            min: 1e-12,
            max,
        },
    }
}

/// The working point of one phase of a converter
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub stage: Stage,
    /// The switching frequency, Hz
    pub hertz: f64,
    /// The ripple of the inductor current from peak to peak, A
    pub ripple: f64,
}

impl Point {
    /// `None` where the converter cannot work: an output on the wrong side of the input, a value that is not positive
    pub fn of(
        topology: Topology,
        volts: [f64; 2],
        load: f64,
        hertz: f64,
        henries: f64,
    ) -> Option<Point> {
        let stage = Stage::of(topology, volts[0], volts[1], load)?;
        Some(Point {
            stage,
            hertz,
            ripple: stage.inductor_ripple(hertz, henries)?,
        })
    }

    /// The highest inductor current: half the ripple above the mean, A
    pub fn inductor_peak(&self) -> f64 {
        self.stage.inductor_mean() + self.ripple / 2.0
    }

    /// The RMS current of the inductor, a triangle on its mean: `sqrt(I² + ΔI² / 12)`, A
    pub fn inductor_rms(&self) -> f64 {
        mean_square(self.stage.inductor_mean(), self.ripple).sqrt()
    }

    /// The ripple of the voltage at capacitors of `farads` without a resistance, from peak to peak, V
    pub fn output_ripple(&self, farads: f64) -> f64 {
        self.ripple_at(self.stage.output_wave(), farads)
    }

    /// The same at the input, when the capacitors there carry the whole ripple current, V
    pub fn input_ripple(&self, farads: f64) -> f64 {
        self.ripple_at(self.stage.input_wave(), farads)
    }

    /// A triangle of current moves the charge `ΔI / (8 · f)` in and out: `ΔI / (8 · f · C)` (TI SLVA477C has it for the
    /// output capacitor). Pulses take the charge out of the capacitor for one part of the period. At the output of a
    /// step-up converter it gives `Iout` while the switch is on: `Iout · D / (f · C)` (TI SLVA372D). At the input of a
    /// step-down one it gives `Iout` less the mean input current while the switch is on: `Iout · D · (1 - D) / (f · C)`.
    fn ripple_at(&self, wave: Wave, farads: f64) -> f64 {
        let duty = self.stage.duty();
        let coulombs = match (wave, self.stage.topology) {
            (Wave::Triangle, _) => self.ripple / 8.0,
            (Wave::Pulses, Topology::Boost) => self.stage.load * duty,
            (Wave::Pulses, Topology::Buck) => self.stage.load * duty * (1.0 - duty),
        };
        coulombs / (self.hertz * farads)
    }

    /// The step of the current in the output capacitors, which their series resistance turns into a voltage: the
    /// ripple of the inductor in a step-down converter, its peak current in a step-up one (TI SLVA477C, SLVA372D), A
    pub fn output_step(&self) -> f64 {
        match self.stage.output_wave() {
            Wave::Triangle => self.ripple,
            Wave::Pulses => self.inductor_peak(),
        }
    }
}

/// The mean of the square of a current that rises and falls by `ripple` around `amps`, A²
fn mean_square(amps: f64, ripple: f64) -> f64 {
    amps * amps + ripple * ripple / 12.0
}

/// The core loss of an inductor by the Steinmetz equation: a power of the frequency and of the flux swing, W
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Core {
    /// The loss at 1 MHz and 0.1 T from peak to peak, W
    pub watts: f64,
    pub hertz_exponent: f64,
    pub flux_exponent: f64,
    /// The flux swing for each ampere of ripple, T/A
    pub flux_per_amp: f64,
}

impl Core {
    pub fn loss(&self, hertz: f64, ripple: f64) -> f64 {
        self.watts
            * (hertz / 1e6).powf(self.hertz_exponent)
            * (self.flux_per_amp * ripple / 0.1).powf(self.flux_exponent)
    }
}

/// What one MOSFET of a converter carries. The losses are those of the power switch in TI SLVA057 and SLVA061: the
/// on-resistance, the overlap of voltage and current, and the gate charge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switched {
    /// The voltage across it while it is off, V
    pub volts: f64,
    /// The mean current while it is on, A
    pub amps: f64,
    /// The ripple of that current from peak to peak, A
    pub ripple: f64,
    /// The share of the period that it is on
    pub share: f64,
    pub hertz: f64,
}

impl Switched {
    /// The loss in the on-resistance: `(I² + ΔI² / 12) · D · RDS(on)`, W
    pub fn conduction(&self, ohms: f64) -> f64 {
        mean_square(self.amps, self.ripple) * self.share * ohms
    }

    /// The loss while voltage and current overlap: `½ · V · I · (tr + tf) · f` with both times equal to `seconds`, W.
    /// The turn-on is at the lowest current and the turn-off at the highest, so that the ripple cancels.
    pub fn overlap(&self, seconds: f64) -> f64 {
        self.volts * self.amps * seconds * self.hertz
    }

    /// The loss of charging the gate once a period: `Qg · Vgs · f`, W
    pub fn gate(&self, coulombs: f64, volts: f64) -> f64 {
        coulombs * volts * self.hertz
    }

    /// The loss in the body diode, which carries the current for `seconds` twice a period: `2 · Vf · I · t · f`, W
    pub fn dead_time(&self, drop: f64, seconds: f64) -> f64 {
        2.0 * drop * self.amps * seconds * self.hertz
    }
}

/// The share of a sine current that the first of parallel capacitors carries, each with its capacitance (F) and its
/// series resistance (Ω): its admittance over that of all of them
pub fn share_of_first(capacitors: &[(f64, f64)], hertz: f64) -> f64 {
    // 1 / (R - jX) = (R + jX) / (R² + X²)
    let admittance = |(farads, ohms): (f64, f64)| {
        let reactance = 1.0 / (TAU * hertz * farads);
        let square = ohms * ohms + reactance * reactance;
        (ohms / square, reactance / square)
    };
    let each: Vec<(f64, f64)> = capacitors.iter().copied().map(admittance).collect();
    let all = each
        .iter()
        .fold((0.0, 0.0), |sum, y| (sum.0 + y.0, sum.1 + y.1));
    each.first()
        .map_or(f64::NAN, |y| y.0.hypot(y.1) / all.0.hypot(all.1))
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let only = inputs.part("converter");
    let mut answer = Answer::default();
    for converter in &cx.tree.converters {
        if only.is_some_and(|part| part != converter.part) {
            continue;
        }
        match Layout::of(cx, converter) {
            Ok(layout) => answer.entries.push(Found::of(cx, layout, inputs).entry()),
            Err(Some(why)) if !answer.notes.contains(&why) => answer.notes.push(why),
            Err(_) => {}
        }
    }
    if answer.entries.is_empty() && answer.notes.is_empty() {
        answer.notes.push(match only {
            Some(part) => format!(
                "{} is no step-down or step-up converter with an inductor on its switching node.",
                cx.part_name(part)
            ),
            None => "The board has no step-down or step-up converter with an inductor on its switching node.".to_owned(),
        });
    }
    answer
}

/// An inductor at a switching node
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Coil {
    part: PartId,
    node: NetId,
    /// The net on its other side
    far: NetId,
}

/// The inductors from a net to nets other than the ground
fn coils(cx: &Circuit, node: NetId) -> Vec<Coil> {
    let edges = cx.conduction.edges_at(node);
    let coil = |e: &Edge| Coil {
        part: e.part,
        node,
        far: e.far(node),
    };
    edges
        .filter(|e| e.element == Element::Inductor)
        .map(coil)
        .filter(|c| c.far != node && !cx.power.is_ground(c.far))
        .collect()
}

/// Whether a net is the ground, or reaches it through a current-sense resistor
fn is_grounded(cx: &Circuit, net: NetId) -> bool {
    let to_ground = |e: &Edge| is_sense(e) && cx.power.is_ground(e.far(net));
    cx.power.is_ground(net) || cx.conduction.edges_at(net).any(to_ground)
}

/// Whether an edge is a link or a resistor that senses a current
fn is_sense(edge: &Edge) -> bool {
    matches!(edge.element, Element::Resistor(Some(ohms)) if ohms <= SENSE_OHMS_MAX)
}

/// Whether an edge passes a supply on: a bead, a fuse, a filter inductor, a current-sense resistor
fn passes(edge: &Edge) -> bool {
    is_sense(edge)
        || matches!(
            edge.element,
            Element::Ferrite | Element::Short | Element::Fuse | Element::Inductor
        )
}

/// A net with those that carry the same supply: behind beads, fuses, filter inductors and current-sense resistors
fn rail(cx: &Circuit, net: NetId) -> BTreeSet<NetId> {
    let switches = |n: NetId| {
        let of_converter = |c: &Converter| c.switch_node == Some(n);
        cx.power.switching_nodes.contains(&n) || cx.tree.converters.iter().any(of_converter)
    };
    let mut found = BTreeSet::from([net]);
    let mut open = vec![net];
    while let Some(at) = open.pop() {
        for edge in cx.conduction.edges_at(at) {
            let next = edge.far(at);
            if passes(edge) && !cx.power.is_ground(next) && !switches(next) && found.insert(next) {
                open.push(next);
            }
        }
    }
    found
}

/// The net that stands for the rail of `net`: `named` when it is on it, else the first with a known voltage
fn supply_net(cx: &Circuit, net: NetId, named: Option<NetId>) -> NetId {
    let rail = rail(cx, net);
    if let Some(named) = named.filter(|n| rail.contains(n)) {
        return named;
    }
    let is_known = |n: &NetId| cx.tree.voltage(*n).is_some();
    let mut nets = std::iter::once(net).chain(rail);
    nets.find(is_known).unwrap_or(net)
}

/// Whether a part is a MOSFET, or a transistor whose kind no source states
fn is_fet(cx: &Circuit, part: PartId) -> bool {
    matches!(
        cx.classes.get(part),
        PartClass::Mosfet { .. } | PartClass::Transistor
    )
}

/// A transistor outside the converter at one of its switching nodes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Switch {
    part: PartId,
    node: NetId,
    /// The net on its other side
    far: NetId,
    /// The one that charges the inductor; the other one carries the current for the rest of the period
    is_main: bool,
}

/// The parts and nets of a converter
#[derive(Clone, Debug)]
struct Layout {
    part: PartId,
    topology: Topology,
    /// `None` for a part with several supplies that no source tells apart
    input: Option<NetId>,
    output: NetId,
    /// One for each phase
    nodes: Vec<NetId>,
    coils: Vec<Coil>,
    switches: Vec<Switch>,
    /// The diodes that carry the inductor current while the main switch is off
    diodes: Vec<PartId>,
}

/// A power stage before its parts are read
struct PowerStage {
    topology: Topology,
    nodes: Vec<NetId>,
    input: Option<NetId>,
    output: NetId,
}

impl Layout {
    /// # Errors
    ///
    /// The converter is none that this calculation knows: why, for one that a reader would look for.
    fn of(cx: &Circuit, converter: &Converter) -> Result<Layout, Option<String>> {
        let name = cx.part_name(converter.part);
        let topology = match converter.kind {
            ConverterKind::Linear | ConverterKind::LoadSwitch | ConverterKind::Charger => {
                return Err(None);
            }
            ConverterKind::BuckBoost => {
                return Err(Some(format!(
                    "{name} is left out: it steps the voltage both up and down, and these formulas are for one direction."
                )));
            }
            ConverterKind::Buck => Some(Topology::Buck),
            ConverterKind::Boost => Some(Topology::Boost),
            ConverterKind::Switching => None,
        };
        let stage = match converter.switch_node {
            None => outside(cx, converter.part),
            Some(node) => topology
                .zip(converter.output)
                .map(|(topology, output)| PowerStage {
                    topology,
                    nodes: phases(cx, converter, node),
                    input: converter.power_input,
                    output,
                }),
        };
        let stage = stage.ok_or_else(|| {
            Some(match converter.switch_node {
                None => format!(
                    "{name} is left out: no inductor is on a switching node of it. In a module it is inside."
                ),
                Some(_) => format!(
                    "{name} is left out: its inductor is not wired as that of a step-down or step-up converter."
                ),
            })
        })?;
        Layout::read(cx, converter.part, stage)
    }

    fn read(cx: &Circuit, part: PartId, stage: PowerStage) -> Result<Layout, Option<String>> {
        let name = cx.part_name(part);
        let coils: Vec<Coil> = stage.nodes.iter().flat_map(|n| coils(cx, *n)).collect();
        let Some(first) = coils.first() else {
            return Err(Some(format!(
                "{name} is left out: no inductor goes from its switching node to its output or input."
            )));
        };
        if stage.nodes.iter().any(|n| is_coupled(cx, *n)) {
            return Err(Some(format!(
                "{name} is left out: a capacitor couples its switching node to a second inductor (SEPIC or Ćuk)."
            )));
        }
        let outputs = rail(cx, stage.output);
        let switches: Vec<Switch> = stage
            .nodes
            .iter()
            .flat_map(|n| switches(cx, part, stage.topology, *n, &outputs))
            .collect();
        let input = match stage.topology {
            Topology::Boost => Some(supply_net(cx, first.far, stage.input)),
            // A controller can run from another supply than its transistors
            Topology::Buck => match switches.iter().find(|s| s.is_main) {
                Some(main) => Some(supply_net(cx, main.far, stage.input)),
                None => stage.input,
            },
        };
        let (topology, ends) = (stage.topology, &outputs);
        let diodes = stage.nodes.iter().flat_map(|node| {
            cx.conduction.edges_at(*node).filter(move |e| {
                e.element == Element::Diode
                    && match topology {
                        Topology::Buck => e.b == *node && is_grounded(cx, e.a),
                        Topology::Boost => e.a == *node && ends.contains(&e.b),
                    }
            })
        });
        let mut diodes: Vec<PartId> = diodes.map(|e| e.part).collect();
        diodes.sort_unstable();
        diodes.dedup();
        Ok(Layout {
            part,
            topology: stage.topology,
            input,
            output: stage.output,
            nodes: stage.nodes,
            coils,
            switches,
            diodes,
        })
    }
}

/// Whether a capacitor couples a switching node to another inductor. A bootstrap capacitor and a snubber have none
/// behind them.
fn is_coupled(cx: &Circuit, node: NetId) -> bool {
    let is_coil = |e: &Edge| matches!(e.element, Element::Inductor | Element::Coupled);
    cx.conduction
        .edges_at(node)
        .filter(|e| matches!(e.element, Element::Capacitor(_)))
        .map(|e| e.far(node))
        .filter(|far| *far != node && !cx.power.is_ground(*far) && !cx.power.is_rail(*far))
        .any(|far| cx.conduction.edges_at(far).any(is_coil))
}

/// The switching nodes of a converter: its own, and those of its other phases, whose inductors lead to the same rail
fn phases(cx: &Circuit, converter: &Converter, node: NetId) -> Vec<NetId> {
    let ends: BTreeSet<NetId> = coils(cx, node)
        .into_iter()
        .flat_map(|c| rail(cx, c.far))
        .collect();
    let mut nodes = vec![node];
    let is_switch = |u: PinUse| u == PinUse::SwitchNode;
    for pin in cx.pins.of_part(cx.view, converter.part, is_switch) {
        let Some(net) = cx.board().pin(pin).net else {
            continue;
        };
        let of_other = cx
            .tree
            .converters
            .iter()
            .any(|c| c != converter && c.part == converter.part && c.switch_node == Some(net));
        if !of_other
            && !nodes.contains(&net)
            && coils(cx, net).iter().any(|c| ends.contains(&c.far))
        {
            nodes.push(net);
        }
    }
    nodes
}

/// The transistors at a switching node that switch it to the input, the ground or the output
fn switches(
    cx: &Circuit,
    converter: PartId,
    topology: Topology,
    node: NetId,
    outputs: &BTreeSet<NetId>,
) -> Vec<Switch> {
    let channel = |e: &&Edge| {
        matches!(e.element, Element::Transistor { .. })
            && e.part != converter
            && is_fet(cx, e.part)
            && e.far(node) != node
    };
    let role = |e: &Edge| {
        let far = e.far(node);
        let is_main = match (topology, is_grounded(cx, far), outputs.contains(&far)) {
            (Topology::Buck, true, _) => false,
            (Topology::Buck, false, false) => true,
            (Topology::Boost, true, _) => true,
            (Topology::Boost, false, true) => false,
            _ => return None,
        };
        Some(Switch {
            part: e.part,
            node,
            far,
            is_main,
        })
    };
    let edges = cx.conduction.edges_at(node);
    edges.filter(channel).filter_map(role).collect()
}

/// The power stage of a controller without a pin on the switching node, found from the gate that it drives: a step-up
/// stage when the transistor switches to the ground, a step-down one when it switches to the input and something
/// carries the current from the ground meanwhile
fn outside(cx: &Circuit, converter: PartId) -> Option<PowerStage> {
    let gates = gates_of(cx, converter);
    let driven = cx.conduction.edges.iter().filter(|e| {
        matches!(e.element, Element::Transistor { control: Some(gate) } if gates.contains(&gate))
            && e.part != converter
            && is_fet(cx, e.part)
    });
    let ends = driven.flat_map(|e| [(e.a, e.b), (e.b, e.a)]);
    let mut stages = ends
        .filter(|(node, _)| !cx.power.is_ground(*node) && !cx.power.is_rail(*node))
        .filter_map(|(node, other)| {
            let far = coils(cx, node).first()?.far;
            let is_boost = is_grounded(cx, other);
            let rectified = |e: &Edge| match (e.element, is_boost) {
                (Element::Diode, true) => {
                    (e.a == node && e.b != far && !cx.power.is_ground(e.b)).then_some(e.b)
                }
                (Element::Diode, false) => (e.b == node && is_grounded(cx, e.a)).then_some(far),
                (Element::Transistor { .. }, false) => is_grounded(cx, e.far(node)).then_some(far),
                _ => None,
            };
            let output = cx.conduction.edges_at(node).find_map(rectified)?;
            Some(PowerStage {
                topology: match is_boost {
                    true => Topology::Boost,
                    false => Topology::Buck,
                },
                nodes: vec![node],
                input: None,
                output: supply_net(cx, output, None),
            })
        });
    let mut found = stages.next()?;
    // Its other phases have the same output
    for other in stages {
        if other.topology == found.topology
            && other.output == found.output
            && !found.nodes.contains(&other.nodes[0])
        {
            found.nodes.extend(other.nodes);
        }
    }
    Some(found)
}

/// The nets of a part's pins, and those behind a small resistor from them, where a gate can be driven
fn gates_of(cx: &Circuit, part: PartId) -> BTreeSet<NetId> {
    let pins = cx.board().part(part).pins.iter();
    let own: BTreeSet<NetId> = pins
        .filter_map(|p| cx.board().pin(*p).net)
        .filter(|n| !cx.power.is_ground(*n) && !cx.power.is_rail(*n))
        .collect();
    let small = |e: &&Edge| matches!(e.element, Element::Resistor(Some(r)) if r <= GATE_OHMS_MAX);
    let behind = own.iter().flat_map(|net| {
        let edges = cx.conduction.edges_at(*net).filter(small);
        edges.map(move |e| e.far(*net))
    });
    let behind: Vec<NetId> = behind
        .filter(|n| !cx.power.is_ground(*n) && !cx.power.is_rail(*n))
        .collect();
    own.into_iter().chain(behind).collect()
}

/// Where the output current comes from
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadSource {
    Stated,
    /// The most that the part is rated for
    Rating,
}

/// The capacitors between a side of the converter and the ground
struct Bank {
    is_output: bool,
    parts: Vec<PartId>,
    /// What each has left at the voltage across it
    farads: Vec<Reading>,
    ohms: Vec<Reading>,
    /// Those for which no source states how much the voltage takes away
    unsure: Vec<PartId>,
}

impl Bank {
    /// The capacitors at any of `nets`: those on the converter's sheet where it has any, small ones beside larger
    /// ones left out
    fn of(
        cx: &Circuit,
        is_output: bool,
        converter: PartId,
        nets: &BTreeSet<NetId>,
        volts: &Reading,
    ) -> Bank {
        let mut found: Vec<(PartId, Option<f64>)> = Vec::new();
        for net in nets {
            for edge in cx.conduction.edges_at(*net) {
                if let Element::Capacitor(farads) = edge.element
                    && cx.power.is_ground(edge.far(*net))
                    && !found.iter().any(|(part, _)| *part == edge.part)
                {
                    found.push((edge.part, farads));
                }
            }
        }
        let sheet = |part: PartId| cx.board().part(part).sheet;
        let near = |(part, _): &(PartId, Option<f64>)| sheet(*part) == sheet(converter);
        if found.iter().any(near) {
            found.retain(near);
        }
        let largest = found.iter().filter_map(|(_, f)| *f).fold(0.0, f64::max);
        // A value read from text can be a rounding below the limit. One without a value may be the largest.
        found.retain(|(_, f)| f.is_none_or(|f| f >= FARADS_MIN.min(largest) * 0.999));
        found.sort_unstable_by_key(|(part, _)| *part);
        let parts: Vec<PartId> = found.into_iter().map(|(part, _)| part).collect();
        let left: Vec<(Reading, bool)> = parts.iter().map(|p| left(cx, *p, volts)).collect();
        let farads = parts.iter().zip(&left).map(|(part, (left, _))| {
            compute(Unit::Farad, &[&cx.main_value(*part), left], |v| v[0] * v[1])
        });
        let ohms = |p: &PartId| cx.param(*p, PassiveParam::Esr, Unit::Ohm, f64::max);
        Bank {
            is_output,
            farads: farads.collect(),
            ohms: parts.iter().map(ohms).collect(),
            unsure: parts
                .iter()
                .zip(&left)
                .filter(|(part, (_, is_sure))| !is_sure && cx.values.get(**part).value.is_some())
                .map(|(part, _)| *part)
                .collect(),
            parts,
        }
    }

    fn total(&self) -> Reading {
        if self.parts.is_empty() {
            return Err(self.none());
        }
        let each: Vec<&Reading> = self.farads.iter().collect();
        compute(Unit::Farad, &each, |f| f.iter().sum())
    }

    /// The series resistance of all of them in parallel
    fn resistance(&self) -> Reading {
        if self.parts.is_empty() {
            return Err(self.none());
        }
        let each: Vec<&Reading> = self.ohms.iter().collect();
        compute(Unit::Ohm, &each, |r| {
            1.0 / r.iter().map(|r| 1.0 / r).sum::<f64>()
        })
    }

    fn none(&self) -> Missing {
        Missing::new(format!(
            "No capacitor with a value is between the {} and the ground.",
            self.side()
        ))
    }

    fn side(&self) -> &'static str {
        match self.is_output {
            true => "output",
            false => "input",
        }
    }

    /// Whether the capacitors are alike, so that each carries the same part of the current: one value, one technology
    /// and one series resistance, or none stated
    fn is_even(&self, cx: &Circuit) -> bool {
        let kind = |at: usize| {
            let part = self.parts[at];
            let technology = cx.tech.get(part).and_then(|p| p.technology());
            let ohms = self.ohms[at].as_ref().ok().map(|r| r.spread);
            (cx.values.get(part).value, technology, ohms)
        };
        (1..self.parts.len()).all(|at| kind(at) == kind(0))
    }
}

/// A number that needs no source: a count, a share by symmetry
fn plain(value: f64) -> Known {
    Known {
        spread: Spread::exact(value),
        unit: Unit::One,
        inputs: Vec::new(),
    }
}

/// The part of its capacitance that a capacitor keeps with a voltage across it, and whether that is known. A ceramic
/// of class 2 or 3 loses some, by its maker's curve; without one the whole counts, as an assumption.
fn left(cx: &Circuit, part: PartId, volts: &Reading) -> (Reading, bool) {
    let name = cx.part_name(part);
    let entry = cx.data.entries.get(&part);
    if let Some((entry, curve)) = entry.and_then(|e| Some((e, e.data.bias.as_ref()?))) {
        let left = compute(Unit::One, &[volts], |v| {
            fraction_left(curve, v[0]).unwrap_or(f64::NAN)
        });
        let left = left.map(|mut known| {
            known.inputs.push(Input::new(
                format!("{name} DC bias curve"),
                Value::text(curve.doc.clone()),
                Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: format!("{} bias", entry.entry),
                },
            ));
            known
        });
        return (left, true);
    }
    let passive = cx.tech.get(part);
    let keeps = match passive.and_then(|p| p.technology()) {
        Some(Technology::Mlcc | Technology::CeramicDisc) => passive
            .and_then(|p| p.dielectric_class())
            .is_some_and(|class| !class.is_ferroelectric()),
        Some(_) => true,
        None => false,
    };
    if keeps {
        return (Ok(plain(1.0)), true);
    }
    let assumed = Known::assumed(
        format!("{name} left under its DC voltage"),
        Spread::exact(1.0),
        Unit::One,
        "all of it, no source states its DC bias curve",
    );
    (Ok(assumed), false)
}

/// The lowest, usual and highest value of a figure of the part data
fn spread_of(figure: &PartFigure) -> Option<Spread> {
    let middle = figure.min.zip(figure.max).map(|(a, b)| f64::midpoint(a, b));
    let nominal = figure.typ.or(middle).or(figure.max).or(figure.min)?;
    let (low, high) = (figure.min.unwrap_or(nominal), figure.max.unwrap_or(nominal));
    Some(Spread::new(low, nominal, high))
}

fn part_figure<'a>(cx: &Circuit<'a>, part: PartId, key: &str) -> Option<&'a PartFigure> {
    cx.data.entries.get(&part)?.data.figures.get(key)
}

/// A figure of the part data, called `what` for the reader; `or` says what else would give it
fn stated(cx: &Circuit, part: PartId, key: &str, what: &str, unit: Unit, or: &str) -> Reading {
    let name = cx.part_name(part);
    let found = part_figure(cx, part, key).and_then(|f| Some((f, spread_of(f)?)));
    let Some((figure, spread)) = found else {
        return Err(Missing::new(format!(
            "No source states the {what} of {name}: a part file for its MPN{or} would."
        )));
    };
    let doc = figure.doc.clone();
    let source = Provenance::Datasheet { doc };
    Ok(Known::input(format!("{name} {what}"), spread, unit, source))
}

/// The switching frequency: of the part data, else by the resistor at the timing pin
fn frequency(cx: &Circuit, part: PartId) -> Reading {
    const OR: &str = " or the input `frequency`";
    let fixed = stated(
        cx,
        part,
        "frequency",
        "switching frequency",
        Unit::Hertz,
        OR,
    );
    if fixed.is_ok() || part_figure(cx, part, "frequency_resistor").is_none() {
        return fixed;
    }
    let factor = stated(
        cx,
        part,
        "frequency_resistor",
        "switching frequency times timing resistor in Hz·Ω",
        Unit::One,
        OR,
    );
    let board = cx.board();
    let sets = |name: &str| name.split('/').any(|n| FREQUENCY_PINS.contains(&n));
    let pins = board.part(part).pins.iter().map(|p| board.pin(*p));
    let resistor = pins
        .filter(|p| sets(&p.name))
        .filter_map(|p| p.net)
        .filter(|net| !cx.power.is_ground(*net))
        .find_map(|net| {
            let is_timing = |e: &&Edge| {
                matches!(e.element, Element::Resistor(_)) && cx.power.is_ground(e.far(net))
            };
            cx.conduction.edges_at(net).find(is_timing)
        });
    let Some(resistor) = resistor else {
        return Err(Missing::new(format!(
            "A resistor from its timing pin to the ground sets the switching frequency of {}, and none is there: the input `frequency` gives it.",
            cx.part_name(part)
        )));
    };
    let ohms = cx.main_value(resistor.part);
    compute(Unit::Hertz, &[&factor, &ohms], |v| v[0] / v[1])
}

/// The nets that carry the whole output current: the output, and those before and behind it with one way on and nothing
/// else that draws a current
fn undivided(cx: &Circuit, layout: &Layout) -> BTreeSet<NetId> {
    let own = |part: PartId| {
        part == layout.part
            || layout.coils.iter().any(|c| c.part == part)
            || layout.switches.iter().any(|s| s.part == part)
            || layout.diodes.contains(&part)
    };
    let mut found = BTreeSet::from([layout.output]);
    if layout.topology == Topology::Buck {
        found.extend(layout.coils.iter().map(|c| c.far));
    }
    let mut open: Vec<NetId> = found.iter().copied().collect();
    while let Some(at) = open.pop() {
        let ways: Vec<&Edge> = cx
            .conduction
            .edges_at(at)
            .filter(|e| passes(e) && !own(e.part) && !found.contains(&e.far(at)))
            .collect();
        let [way] = ways.as_slice() else {
            continue;
        };
        let draws = net_pins(cx.board(), at)
            .map(|pin| cx.board().pin(pin).part)
            .filter(|part| cx.view.fitted(*part) && *part != way.part && !own(*part))
            .any(|part| {
                let class = cx.classes.get(part);
                let is_quiet =
                    class.is_capacitor() || class.is_resistor() || class == PartClass::TestPoint;
                // One that leads here from a net before it draws nothing either
                let leads_here = cx
                    .conduction
                    .edges_at(at)
                    .any(|e| e.part == part && passes(e) && found.contains(&e.far(at)));
                !is_quiet && !leads_here
            });
        let next = way.far(at);
        if !draws && !cx.power.is_ground(next) {
            found.insert(next);
            open.push(next);
        }
    }
    found
}

/// The output current: the largest that the project states for the output's rail, else the most the part is rated for
fn output_current(cx: &Circuit, layout: &Layout) -> (Reading, LoadSource) {
    let rail = rail(cx, layout.output);
    let name = cx.net_name(layout.output);
    let other =
        cx.tree.converters.iter().find(|c| {
            c.part != layout.part && c.output.is_some_and(|output| rail.contains(&output))
        });
    if let Some(other) = other {
        let missing = Missing::new(format!(
            "{} feeds {name} too, and no source states how they share the current: the input `current` gives that of one.",
            cx.part_name(other.part)
        ));
        return (Err(missing), LoadSource::Stated);
    }
    // The current of a branch alone, behind a bead of the rail, is only a part of the output current
    let whole = undivided(cx, layout);
    let is_stated = whole
        .iter()
        .any(|net| cx.project.currents.contains_key(net));
    let currents = rail
        .iter()
        .filter(|_| is_stated)
        .filter_map(|net| Some((net, cx.project.currents.get(net)?)));
    if let Some((net, fact)) = currents.max_by(|a, b| a.1.value.total_cmp(&b.1.value)) {
        let name = format!("{} current", cx.net_name(*net));
        let spread = Spread::exact(fact.value);
        let known = Known::input(name, spread, Unit::Ampere, fact.source.clone());
        return (Ok(known), LoadSource::Stated);
    }
    // The rating of a step-up converter is that of its switch: its output current depends on the voltages
    let rated = match layout.topology {
        Topology::Buck => rated_current(cx, layout.part).ok(),
        Topology::Boost => None,
    };
    let rated = rated.ok_or_else(|| {
        Missing::new(format!(
            "No source states the current of {name}: the project file can state it as `current` of the net, or the input `current` gives it."
        ))
    });
    (rated, LoadSource::Rating)
}

/// The most output current that the part data of a converter allow
fn rated_current(cx: &Circuit, part: PartId) -> Reading {
    stated(
        cx,
        part,
        "iout_max",
        "largest output current",
        Unit::Ampere,
        "",
    )
}

/// The resistance of a MOSFET that is on at a gate voltage, at 25 °C: the one that its data state for the highest gate
/// voltage not above it
fn on_ohms(cx: &Circuit, part: PartId, drive: &Reading) -> Reading {
    let name = cx.part_name(part);
    // The on-resistance is stated for the lowest gate voltage that the figure gives
    let lowest = part_figure(cx, part, "rds_on_vgs").and_then(|f| f.min.or(f.typ).or(f.max));
    let stages = [
        ("rds_on_10v", Some(10.0)),
        ("rds_on_4v5", Some(4.5)),
        ("rds_on", lowest),
    ];
    let mut known: Vec<(f64, &str)> = stages
        .into_iter()
        .filter(|(key, _)| part_figure(cx, part, key).is_some())
        .filter_map(|(key, volts)| Some((volts?, key)))
        .collect();
    known.sort_by(|a, b| b.0.total_cmp(&a.0));
    let Some((least, _)) = known.last().copied() else {
        return Err(Missing::new(format!(
            "No source states the on-resistance of {name}: a part file for its MPN would."
        )));
    };
    let drive = drive.as_ref().map_err(Clone::clone)?;
    let volts = drive.spread.low * 1.001;
    let Some((_, key)) = known.into_iter().find(|(at, _)| *at <= volts) else {
        return Err(Missing::new(format!(
            "The gate drive of {} is below {}, the lowest gate voltage for which the data of {name} state an on-resistance.",
            Unit::Volt.show(drive.spread.low),
            Unit::Volt.show(least)
        )));
    };
    let mut ohms = stated(cx, part, key, "on-resistance at 25 °C", Unit::Ohm, "")?;
    ohms.inputs.extend(drive.inputs.clone());
    Ok(ohms)
}

/// A converter of the board with what is known of it
struct Found<'a> {
    cx: &'a Circuit<'a>,
    layout: Layout,
    input: Reading,
    output: Reading,
    /// Of all phases together
    load: Reading,
    load_source: LoadSource,
    hertz: Reading,
    /// Of the inductor of one phase
    henries: Reading,
    drive: Reading,
    edge: Reading,
    dead: Reading,
    hot: Known,
    inputs_bank: Bank,
    outputs_bank: Bank,
}

/// The losses of one MOSFET
struct Losses {
    switch: Switch,
    ohms: Reading,
    conduction: Reading,
    /// `None` for one that switches without a voltage across it
    overlap: Option<Reading>,
    gate: Reading,
    /// `None` for one whose body diode never carries the current
    dead_time: Option<Reading>,
    total: Reading,
    junction: Reading,
}

impl<'a> Found<'a> {
    fn of(cx: &'a Circuit<'a>, layout: Layout, inputs: &Inputs) -> Found<'a> {
        let part = layout.part;
        let name = cx.part_name(part);
        let given = |key: &str, name: &str| -> Option<Reading> { inputs.known(key, name).map(Ok) };
        let input = given("input", "Input voltage").unwrap_or_else(|| match layout.input {
            Some(net) => cx.volts(net),
            None => Err(Missing::new(format!(
                "{name} has several supplies, and no source tells which one it converts: the input `input` gives the voltage."
            ))),
        });
        let output = given("output", "Output voltage").unwrap_or_else(|| cx.volts(layout.output));
        let (load, load_source) = match given("current", "Output current") {
            Some(load) => (load, LoadSource::Stated),
            None => output_current(cx, &layout),
        };
        let time = |key: &str, title: &str| {
            given(key, title).unwrap_or_else(|| {
                Err(Missing::new(format!(
                    "No source states the {} at {name}: the input `{key}` gives it.",
                    title.to_lowercase()
                )))
            })
        };
        let hot = inputs
            .known("hot", "On-resistance when hot")
            .unwrap_or_else(|| {
                Known::assumed(
                    "On-resistance when hot",
                    Spread::exact(HOT_FACTOR_ASSUMED),
                    Unit::One,
                    "1.5 times that at 25 °C, as silicon MOSFETs have near 125 °C",
                )
            });
        // The nets beside the converter itself: behind a current-sense resistor or before the inductor's bead
        let ends = |is_main: bool| {
            let switches = layout.switches.iter().filter(move |s| s.is_main == is_main);
            switches
                .map(|s| s.far)
                .filter(move |n| !is_grounded(cx, *n))
        };
        let coil_ends = layout.coils.iter().map(|c| c.far);
        let mut in_nets: BTreeSet<NetId> = layout.input.into_iter().collect();
        let mut out_nets = BTreeSet::from([layout.output]);
        match layout.topology {
            Topology::Buck => {
                in_nets.extend(ends(true));
                out_nets.extend(coil_ends);
            }
            Topology::Boost => {
                in_nets.extend(coil_ends);
                out_nets.extend(ends(false));
            }
        }
        Found {
            hertz: given("frequency", "Switching frequency").unwrap_or_else(|| frequency(cx, part)),
            henries: inductance(cx, &layout),
            drive: given("gate", "Gate drive voltage").unwrap_or_else(|| {
                stated(
                    cx,
                    part,
                    "gate_drive",
                    "gate drive voltage",
                    Unit::Volt,
                    " or the input `gate`",
                )
            }),
            edge: time("edge", "Switching time"),
            dead: time("dead", "Dead time"),
            hot,
            inputs_bank: Bank::of(cx, false, part, &in_nets, &input),
            outputs_bank: Bank::of(cx, true, part, &out_nets, &output),
            cx,
            layout,
            input,
            output,
            load,
            load_source,
        }
    }

    fn phases(&self) -> f64 {
        self.layout.nodes.len() as f64
    }

    /// Why the converter cannot work between its two voltages, when it cannot at an end of their tolerances
    fn reaches(&self) -> Result<(), Missing> {
        let (Ok(input), Ok(output)) = (&self.input, &self.output) else {
            return Ok(());
        };
        let volts = |v: f64| Unit::Volt.show(v);
        let (input, output) = (input.spread, output.spread);
        if input.low <= 0.0 || output.low <= 0.0 {
            return Err(Missing::new(
                "The input and the output of this converter have to be above 0 V.",
            ));
        }
        match self.layout.topology {
            Topology::Buck if input.low <= output.high => Err(Missing::new(format!(
                "The input can be at {}, which is not above the output of up to {}: a step-down converter does not regulate there. The input `input` gives another voltage.",
                volts(input.low),
                volts(output.high)
            ))),
            Topology::Boost if input.high >= output.low => Err(Missing::new(format!(
                "The input can be at {}, which is not below the output of down to {}: a step-up converter does not regulate there. The input `input` gives another voltage.",
                volts(input.high),
                volts(output.low)
            ))),
            _ => Ok(()),
        }
    }

    /// A value computed from the two voltages, the frequency, the inductance, the load and more. Some of the formulas
    /// have a peak between the ends of the input voltage, which counts too.
    fn at_load(
        &self,
        unit: Unit,
        load: &Reading,
        more: &[&Reading],
        formula: impl Fn(&Point, &[f64]) -> f64,
    ) -> Reading {
        let mut from = vec![&self.input, &self.output, &self.hertz, &self.henries, load];
        from.extend(more);
        for reading in &from {
            reading.as_ref().map_err(Clone::clone)?;
        }
        self.reaches()?;
        let (topology, phases) = (self.layout.topology, self.phases());
        let at = |v: &[f64]| {
            let point = Point::of(topology, [v[0], v[1]], v[4] / phases, v[2], v[3]);
            point.map_or(f64::NAN, |p| formula(&p, &v[5..]))
        };
        over_input(unit, topology, &from, at)
    }

    /// The same at the output current of the board
    fn at(
        &self,
        unit: Unit,
        more: &[&Reading],
        formula: impl Fn(&Point, &[f64]) -> f64,
    ) -> Reading {
        self.at_load(unit, &self.load, more, formula)
    }

    /// The ripple of the inductor current, which does not depend on the load
    fn ripple(&self) -> Reading {
        self.at_load(Unit::Ampere, &Ok(plain(1.0)), &[], |p, _| p.ripple)
    }

    /// The share of the period that the main switch is on
    fn duty(&self) -> Reading {
        let volts = [&self.input, &self.output];
        for reading in volts {
            reading.as_ref().map_err(Clone::clone)?;
        }
        self.reaches()?;
        compute(Unit::One, &volts, |v| {
            let stage = Stage::of(self.layout.topology, v[0], v[1], 1.0);
            stage.map_or(f64::NAN, |s| s.duty())
        })
    }

    /// The inductance that gives the ripple that the part data recommend
    fn usual_inductance(&self) -> Reading {
        let part = self.layout.part;
        self.duty()?;
        let stage = [&self.input, &self.output, &self.hertz];
        // The ripple falls with the inductance: that at 1 H over the ripple wanted
        let at = |v: &[f64], load: f64, wanted: &dyn Fn(&Point) -> f64| {
            let point = Point::of(self.layout.topology, [v[0], v[1]], load, v[2], 1.0);
            point.map_or(f64::NAN, |p| p.ripple / wanted(&p))
        };
        let usual = stated(
            self.cx,
            part,
            "ripple_ratio",
            "recommended ripple",
            Unit::One,
            "",
        );
        // The part data give the ripple as a share of the current that the part is made for
        if let (Ok(usual), Ok(rated)) = (usual, rated_current(self.cx, part)) {
            let (usual, rated) = (Ok(usual), Ok(rated));
            let from = [&stage[..], &[&usual, &rated]].concat();
            return over_input(Unit::Henry, self.layout.topology, &from, |v| {
                at(v, 1.0, &|_| v[3] * v[4] / self.phases())
            });
        }
        let usual = Ok(Known::assumed(
            "Usual ripple",
            Spread::exact(RIPPLE_RATIO_ASSUMED),
            Unit::One,
            "30 % of the inductor current, between the usual 20 % and 40 %",
        ));
        let from = [&stage[..], &[&usual, &self.load]].concat();
        over_input(Unit::Henry, self.layout.topology, &from, |v| {
            at(v, v[4] / self.phases(), &|p| v[3] * p.stage.inductor_mean())
        })
    }

    /// A value at the capacitors, which one phase alone gives
    fn at_capacitors(
        &self,
        unit: Unit,
        more: &[&Reading],
        formula: impl Fn(&Point, &[f64]) -> f64,
    ) -> Reading {
        if self.layout.nodes.len() > 1 {
            return Err(Missing::new(format!(
                "{} has {} phases, whose ripples cancel in part: this calculation has no formula for that.",
                self.cx.part_name(self.layout.part),
                self.layout.nodes.len()
            )));
        }
        self.at(unit, more, formula)
    }

    fn entry(&self) -> Entry {
        let cx = self.cx;
        let layout = &self.layout;
        let from = layout
            .input
            .map_or_else(String::new, |net| format!(" from {}", cx.net_name(net)));
        let title = format!(
            "{}{from} by {}",
            cx.net_name(layout.output),
            cx.part_name(layout.part)
        );
        let mut entry = Entry::new(title)
            .about([layout.output])
            .about(layout.input)
            .about([layout.part])
            .about(layout.nodes.iter().copied())
            .about(layout.coils.iter().map(|c| c.part))
            .about(layout.switches.iter().map(|s| s.part))
            .about(layout.diodes.iter().copied())
            .about(self.outputs_bank.parts.iter().copied())
            .about(self.inputs_bank.parts.iter().copied());
        let losses: Vec<Losses> = layout.switches.iter().map(|s| self.losses(*s)).collect();
        entry.figures = self.stage_figures();
        entry.figures.extend(self.inductor_figures());
        entry.figures.extend(self.capacitor_figures());
        entry.figures.extend(self.loss_figures(&losses));
        entry.tables.push(self.capacitors());
        if !losses.is_empty() {
            entry.tables.push(self.transistors(&losses));
        }
        entry.curves.extend(self.current_curve());
        entry.curves.extend(self.ripple_curve());
        entry.notes = self.notes(&losses);
        entry
    }

    fn stage_figures(&self) -> Vec<Figure> {
        vec![
            Figure::new(
                "Output voltage",
                "The voltage that the converter makes.",
                &self.output,
            ),
            Figure::new(
                "Input voltage",
                "The voltage that the converter runs from.",
                &self.input,
            ),
            Figure::new(
                "Output current",
                "The current that the converter gives, for which the figures hold.",
                &self.load,
            ),
            Figure::new(
                "Switching frequency",
                "How many times a second the converter turns its switch on.",
                &self.hertz,
            ),
            Figure::new(
                "Duty cycle",
                "The share of each period that the main switch is on, in a converter without losses.",
                &self.duty(),
            ),
        ]
    }

    /// A rating of the inductor, the least of its order codes
    fn rating(&self, param: PassiveParam) -> Reading {
        let coil = self.layout.coils[0].part;
        self.cx.param(coil, param, Unit::Ampere, f64::min)
    }

    fn inductor_figures(&self) -> Vec<Figure> {
        let share = self.at(Unit::Percent, &[], |p, _| {
            100.0 * p.ripple / p.stage.inductor_mean()
        });
        let saturation = self.rating(PassiveParam::Isat);
        let margin = self.at(Unit::Percent, &[&saturation], |p, v| {
            100.0 * (v[0] / p.inductor_peak() - 1.0)
        });
        let coil = self.layout.coils[0].part;
        let copper = self.cx.param(coil, PassiveParam::Dcr, Unit::Ohm, f64::max);
        vec![
            Figure::new(
                "Inductance",
                "The value of the inductor, which smooths the current of the converter.",
                &self.henries,
            ),
            Figure::new(
                "Inductance for the usual ripple",
                "The inductance at which the ripple current is the recommended share of the inductor current.",
                &self.usual_inductance(),
            ),
            Figure::new(
                "Ripple current",
                "How far the current in the inductor rises and falls in each period, from its lowest to its highest value.",
                &self.ripple(),
            ),
            Figure::new(
                "Ripple share",
                "The ripple current as a share of the mean current in the inductor.",
                &share,
            ),
            Figure::new(
                "Peak inductor current",
                "The highest current in the inductor and in the switch at this output current.",
                &self.peak(),
            ),
            Figure::new(
                "Saturation current",
                "The current at which the inductor has lost the part of its inductance that its maker states.",
                &saturation,
            ),
            Figure::new(
                "Saturation margin",
                "How far the saturation current is above the peak current of the inductor; below zero the inductor saturates.",
                &margin,
            ),
            Figure::new(
                "Current limit",
                "The current at which the converter turns its own switch off, and which the inductor sees in an overload.",
                &self.current_limit(),
            ),
            Figure::new(
                "Inductor RMS current",
                "The steady current that would heat the winding of the inductor as much.",
                &self.at(Unit::Ampere, &[], |p, _| p.inductor_rms()),
            ),
            Figure::new(
                "Inductor rated current",
                "The steady current that heats the inductor by the rise its maker states.",
                &self.rating(PassiveParam::Irms),
            ),
            Figure::new(
                "Inductor copper loss",
                "The heat in the winding of the inductor from its DC resistance.",
                &self.at(Unit::Watt, &[&copper], |p, v| {
                    p.inductor_rms().powi(2) * v[0]
                }),
            ),
            Figure::new(
                "Inductor core loss",
                "The heat in the core of the inductor from its ripple current.",
                &self.core_loss(coil),
            ),
        ]
    }

    fn peak(&self) -> Reading {
        self.at(Unit::Ampere, &[], |p, _| p.inductor_peak())
    }

    /// The limit of the switches inside the converter; with switches outside, a sense resistor sets it
    fn current_limit(&self) -> Reading {
        let part = self.layout.part;
        if !self.layout.switches.iter().any(|s| s.is_main) {
            return stated(
                self.cx,
                part,
                "switch_limit",
                "current limit",
                Unit::Ampere,
                "",
            );
        }
        Err(Missing::new(format!(
            "{} switches transistors outside it, so its current-sense circuit sets the limit: this calculation does not read that.",
            self.cx.part_name(part)
        )))
    }

    fn core_loss(&self, coil: PartId) -> Reading {
        let [watts, hertz, flux, swing] = [
            ("core_loss", "core loss at 1 MHz and 0.1 T", Unit::Watt),
            (
                "core_loss_f_exp",
                "core loss exponent of the frequency",
                Unit::One,
            ),
            (
                "core_loss_b_exp",
                "core loss exponent of the flux",
                Unit::One,
            ),
            (
                "core_flux_per_amp",
                "flux swing in T for 1 A of ripple",
                Unit::One,
            ),
        ]
        .map(|(key, what, unit)| stated(self.cx, coil, key, what, unit, ""));
        self.at_load(
            Unit::Watt,
            &Ok(plain(1.0)),
            &[&watts, &hertz, &flux, &swing],
            |p, v| {
                let core = Core {
                    watts: v[0],
                    hertz_exponent: v[1],
                    flux_exponent: v[2],
                    flux_per_amp: v[3],
                };
                core.loss(p.hertz, p.ripple)
            },
        )
    }

    fn capacitor_figures(&self) -> Vec<Figure> {
        let (output, input) = (self.outputs_bank.total(), self.inputs_bank.total());
        let esr = self.outputs_bank.resistance();
        vec![
            Figure::new(
                "Output capacitance",
                "The capacitance of the output capacitors together at the output voltage.",
                &output,
            ),
            Figure::new(
                "Output ripple",
                "How far the output voltage rises and falls in each period from the capacitance alone.",
                &self.at_capacitors(Unit::Volt, &[&output], |p, v| p.output_ripple(v[0])),
            ),
            Figure::new(
                "Output ripple by resistance",
                "What the series resistance (ESR) of the output capacitors adds to the output ripple at most.",
                &self.at_capacitors(Unit::Volt, &[&esr], |p, v| p.output_step() * v[0]),
            ),
            Figure::new(
                "Output capacitor current",
                "The RMS ripple current in all output capacitors together, which heats them.",
                &self.output_rms(),
            ),
            Figure::new(
                "Input capacitance",
                "The capacitance of the input capacitors together at the input voltage.",
                &input,
            ),
            Figure::new(
                "Input ripple",
                "How far the input voltage rises and falls in each period when the input capacitors carry the whole ripple current.",
                &self.at_capacitors(Unit::Volt, &[&input], |p, v| p.input_ripple(v[0])),
            ),
            Figure::new(
                "Input capacitor current",
                "The RMS ripple current in all input capacitors together, which heats them.",
                &self.input_rms(),
            ),
        ]
    }

    fn output_rms(&self) -> Reading {
        self.at_capacitors(Unit::Ampere, &[], |p, _| p.stage.output_rms(p.ripple))
    }

    fn input_rms(&self) -> Reading {
        self.at_capacitors(Unit::Ampere, &[], |p, _| p.stage.input_rms(p.ripple))
    }

    fn capacitors(&self) -> Table {
        let cx = self.cx;
        let mut table = Table::new(
            "Capacitors",
            &[
                ("Part", "The capacitor"),
                ("Side", "The side of the converter that it is on"),
                ("Value", "The nominal capacitance"),
                (
                    "Under voltage",
                    "The capacitance that is left with the DC voltage across it",
                ),
                (
                    "Rated voltage",
                    "The highest DC voltage that it is made for",
                ),
                ("Resistance", "Its equivalent series resistance (ESR)"),
                (
                    "Ripple current",
                    "The RMS current that it carries. Unlike capacitors share it by their impedance.",
                ),
                (
                    "Rated ripple current",
                    "The RMS current that it is made for",
                ),
            ],
        );
        for (bank, total) in [
            (&self.outputs_bank, self.output_rms()),
            (&self.inputs_bank, self.input_rms()),
        ] {
            for (at, part) in bank.parts.iter().enumerate() {
                let amps = match bank.is_even(cx) {
                    true => {
                        let count = bank.parts.len() as f64;
                        compute(Unit::Ampere, &[&total], |v| v[0] / count)
                    }
                    false => self.uneven_current(bank, at),
                };
                table.row(vec![
                    Cell::item(*part),
                    Cell::text(bank.side()),
                    cx.main_value(*part).into(),
                    bank.farads[at].clone().into(),
                    cx.param(*part, PassiveParam::RatedVoltage, Unit::Volt, f64::min)
                        .into(),
                    bank.ohms[at].clone().into(),
                    amps.into(),
                    cx.param(*part, PassiveParam::RippleCurrent, Unit::Ampere, f64::min)
                        .into(),
                ]);
            }
        }
        table
    }

    /// The RMS current of one of several unlike capacitors: at each harmonic of the switching frequency they share
    /// the current by their impedance
    fn uneven_current(&self, bank: &Bank, at: usize) -> Reading {
        let count = bank.parts.len();
        // The one asked for comes first
        let others = (0..count).filter(|i| *i != at);
        let order: Vec<usize> = std::iter::once(at).chain(others).collect();
        let farads = order.iter().map(|i| &bank.farads[*i]);
        let ohms = order.iter().map(|i| &bank.ohms[*i]);
        let from: Vec<&Reading> = farads.chain(ohms).collect();
        self.at_capacitors(Unit::Ampere, &from, |p, v| {
            let each: Vec<(f64, f64)> = (0..count).map(|i| (v[i], v[count + i])).collect();
            let (amps, wave) = match bank.is_output {
                true => (p.stage.output_rms(p.ripple), p.stage.output_wave()),
                false => (p.stage.input_rms(p.ripple), p.stage.input_wave()),
            };
            amps * wave.share(p.stage.duty(), |n| share_of_first(&each, n * p.hertz))
        })
    }

    /// The losses of one MOSFET. Those in parallel with it carry equal parts of the current.
    fn losses(&self, switch: Switch) -> Losses {
        let cx = self.cx;
        let part = switch.part;
        let is_beside = |s: &&Switch| s.node == switch.node && s.is_main == switch.is_main;
        let count = self.layout.switches.iter().filter(is_beside).count() as f64;
        let carried = |p: &Point| {
            let duty = p.stage.duty();
            Switched {
                volts: p.stage.input.max(p.stage.output),
                amps: p.stage.inductor_mean() / count,
                ripple: p.ripple / count,
                share: match switch.is_main {
                    true => duty,
                    false => 1.0 - duty,
                },
                hertz: p.hertz,
            }
        };
        let ohms = on_ohms(cx, part, &self.drive);
        let hot: Reading = Ok(self.hot.clone());
        let charge = stated(cx, part, "gate_charge", "gate charge", Unit::Coulomb, "");
        let drop = stated(
            cx,
            part,
            "forward_voltage",
            "body diode voltage",
            Unit::Volt,
            "",
        );
        let drop: Reading = Ok(drop.unwrap_or_else(|_| {
            Known::assumed(
                format!("{} body diode voltage", cx.part_name(part)),
                Spread::exact(BODY_DIODE_ASSUMED),
                Unit::Volt,
                "1 V, the body diode of a silicon MOSFET at a high current",
            )
        }));
        let conduction = self.at(Unit::Watt, &[&ohms, &hot], |p, v| {
            carried(p).conduction(v[0] * v[1])
        });
        let gate = self.at_load(
            Unit::Watt,
            &Ok(plain(1.0)),
            &[&charge, &self.drive],
            |p, v| carried(p).gate(v[0], v[1]),
        );
        let common = [&ohms, &hot, &charge, &self.drive];
        let (overlap, dead_time, total) = match switch.is_main {
            true => {
                let overlap = self.at(Unit::Watt, &[&self.edge], |p, v| carried(p).overlap(v[0]));
                let from = [&common[..], &[&self.edge]].concat();
                let total = self.at(Unit::Watt, &from, |p, v| {
                    let on = carried(p);
                    on.conduction(v[0] * v[1]) + on.gate(v[2], v[3]) + on.overlap(v[4])
                });
                (Some(overlap), None, total)
            }
            false => {
                let dead = self.at(Unit::Watt, &[&drop, &self.dead], |p, v| {
                    carried(p).dead_time(v[0], v[1])
                });
                let from = [&common[..], &[&drop, &self.dead]].concat();
                let total = self.at(Unit::Watt, &from, |p, v| {
                    let on = carried(p);
                    on.conduction(v[0] * v[1]) + on.gate(v[2], v[3]) + on.dead_time(v[4], v[5])
                });
                (None, Some(dead), total)
            }
        };
        Losses {
            junction: self.junction(part, &total),
            switch,
            ohms,
            conduction,
            overlap,
            gate,
            dead_time,
            total,
        }
    }

    /// The temperature of the chip: the ambient and what the loss adds over the thermal resistance
    fn junction(&self, part: PartId, watts: &Reading) -> Reading {
        let cx = self.cx;
        let in_package = self
            .layout
            .switches
            .iter()
            .filter(|s| s.part == part)
            .count();
        if in_package > 1 {
            return Err(Missing::new(format!(
                "{} has several transistors in one package, which heat each other.",
                cx.part_name(part)
            )));
        }
        let ambient: Reading = Ok(cx.ambient());
        let thermal = stated(
            cx,
            part,
            "theta_ja",
            "thermal resistance to the ambient in °C/W",
            Unit::One,
            "",
        );
        compute(Unit::Celsius, &[&ambient, watts, &thermal], |v| {
            v[0] + v[1] * v[2]
        })
    }

    fn loss_figures(&self, losses: &[Losses]) -> Vec<Figure> {
        let mut figures = Vec::new();
        if !losses.is_empty() {
            let totals: Vec<&Reading> = losses.iter().map(|l| &l.total).collect();
            figures.push(Figure::new(
                "MOSFET losses",
                "The heat in all MOSFETs outside the converter together.",
                &compute(Unit::Watt, &totals, |w| w.iter().sum()),
            ));
        }
        let has_rectifier = losses.iter().any(|l| !l.switch.is_main);
        if let Some(diode) = self.layout.diodes.first()
            && !has_rectifier
        {
            let drop = stated(
                self.cx,
                *diode,
                "forward_voltage",
                "forward voltage",
                Unit::Volt,
                "",
            );
            let watts = self.at(Unit::Watt, &[&drop], |p, v| {
                // Each phase has a diode, and the phases share the current
                v[0] * p.stage.inductor_mean() * (1.0 - p.stage.duty()) * self.phases()
            });
            figures.push(Figure::new(
                "Diode loss",
                "The heat in the diode that carries the inductor current while the switch is off.",
                &watts,
            ));
        }
        figures
    }

    fn transistors(&self, losses: &[Losses]) -> Table {
        let mut table = Table::new(
            "MOSFETs",
            &[
                ("Part", "The transistor"),
                (
                    "Role",
                    "The main switch charges the inductor; the rectifier carries its current for the rest of the period",
                ),
                (
                    "On-resistance",
                    "The resistance while it is on, at 25 °C and this gate drive",
                ),
                (
                    "Conduction",
                    "The heat in the on-resistance, which is higher when hot",
                ),
                (
                    "Switching",
                    "The heat while voltage and current overlap at each turn-on and turn-off",
                ),
                (
                    "Gate",
                    "The power that charges its gate, partly lost in the gate driver and its resistor",
                ),
                (
                    "Dead time",
                    "The heat in its body diode while both transistors are off",
                ),
                ("Total", "The sum of its losses"),
                (
                    "Junction",
                    "The temperature of its chip at the ambient temperature",
                ),
            ],
        );
        let or_none = |reading: &Option<Reading>| match reading {
            Some(reading) => Cell::from(reading.clone()),
            None => Cell::text("none"),
        };
        for l in losses {
            table.row(vec![
                Cell::item(l.switch.part),
                Cell::text(match l.switch.is_main {
                    true => "main switch",
                    false => "rectifier",
                }),
                l.ohms.clone().into(),
                l.conduction.clone().into(),
                or_none(&l.overlap),
                l.gate.clone().into(),
                or_none(&l.dead_time),
                l.total.clone().into(),
                l.junction.clone().into(),
            ]);
        }
        table
    }

    /// The nominal values: input and output voltage, frequency and inductance
    fn nominal(&self) -> Option<[f64; 4]> {
        self.reaches().ok()?;
        let of = |r: &Reading| r.as_ref().ok().map(|k| k.spread.nominal);
        Some([
            of(&self.input)?,
            of(&self.output)?,
            of(&self.hertz)?,
            of(&self.henries)?,
        ])
    }

    /// One phase at the nominal values with a load of the whole converter
    fn point(&self, input: f64, load: f64) -> Option<Point> {
        let [_, output, hertz, henries] = self.nominal()?;
        Point::of(
            self.layout.topology,
            [input, output],
            load / self.phases(),
            hertz,
            henries,
        )
    }

    /// The current in the inductor over the output current, with the saturation current
    fn current_curve(&self) -> Option<Curve> {
        let [input, ..] = self.nominal()?;
        let load = self.load.as_ref().ok()?.spread.nominal;
        let over = (load / CURVE_POINTS as f64, load * CURVE_PAST, CURVE_POINTS);
        let peak = |amps: f64| {
            self.point(input, amps)
                .map_or(f64::NAN, |p| p.inductor_peak())
        };
        let mean = |amps: f64| {
            let point = self.point(input, amps);
            point.map_or(f64::NAN, |p| p.stage.inductor_mean())
        };
        let x = Axis::linear("Output current", Unit::Ampere);
        let mut curve = Curve::new(
            "Inductor current",
            x,
            Axis::linear("Inductor current", Unit::Ampere),
        )
        .line("Peak", over, peak)
        .line("Mean", over, mean);
        if let Ok(saturation) = self.rating(PassiveParam::Isat) {
            curve = curve.line("Saturation current", over, |_| saturation.spread.nominal);
        }
        Some(curve.mark("On this board", load, peak(load)))
    }

    /// The ripple current over the input voltage
    fn ripple_curve(&self) -> Option<Curve> {
        let [input, output, ..] = self.nominal()?;
        let high = self.input.as_ref().ok()?.spread.high;
        let (from, to) = match self.layout.topology {
            Topology::Buck => (output * 1.02, high * CURVE_PAST),
            Topology::Boost => (output * 0.1, output * 0.98),
        };
        let ripple = |volts: f64| self.point(volts, 1.0).map_or(f64::NAN, |p| p.ripple);
        let x = Axis::linear("Input voltage", Unit::Volt);
        let curve = Curve::new(
            "Ripple current",
            x,
            Axis::linear("Ripple current", Unit::Ampere),
        )
        .line("Ripple", (from, to, CURVE_POINTS), ripple)
        .mark("On this board", input, ripple(input));
        Some(curve)
    }

    fn notes(&self, losses: &[Losses]) -> Vec<String> {
        let mut notes = self.current_notes();
        notes.extend(self.capacitor_notes());
        notes.extend(self.loss_notes(losses));
        notes
    }

    fn current_notes(&self) -> Vec<String> {
        let cx = self.cx;
        let name = cx.part_name(self.layout.part);
        let coil = cx.part_name(self.layout.coils[0].part);
        let mut notes = Vec::new();
        if self.load.is_ok() && self.load_source == LoadSource::Rating {
            notes.push(format!(
                "The project states no current of {}. The figures are for the largest output current of {name}.",
                cx.net_name(self.layout.output)
            ));
        }
        let peak = self.peak().ok().map(|p| p.spread.high);
        let limits = [
            (
                self.rating(PassiveParam::Isat),
                format!("The peak inductor current can be above the saturation current of {coil}."),
            ),
            (
                self.current_limit(),
                format!(
                    "The peak inductor current can be above the current limit of {name}: it may not give this output current."
                ),
            ),
        ];
        for (limit, note) in limits {
            if let (Some(peak), Ok(limit)) = (peak, limit)
                && peak > limit.spread.low
            {
                notes.push(note);
            }
        }
        let load = self.load.as_ref().ok().map(|l| l.spread.nominal);
        let point = self
            .nominal()
            .zip(load)
            .and_then(|([input, ..], load)| self.point(input, load));
        if point.is_some_and(|p| !p.stage.is_continuous(p.ripple)) {
            notes.push(
                "The ripple is more than twice the mean inductor current. The figures hold only for a converter that lets the current reverse; another one stops it in each period, and its currents differ."
                    .to_owned(),
            );
        }
        if self.layout.topology == Topology::Boost {
            notes.push(
                "The inductor current is that of a converter without losses. The real one is higher by the inverse of the efficiency."
                    .to_owned(),
            );
        }
        let phases = self.layout.nodes.len();
        if phases > 1 {
            notes.push(format!(
                "The converter has {phases} phases. The inductor figures are for the one with {coil}, and each phase carries an equal part of the output current."
            ));
        }
        notes
    }

    fn capacitor_notes(&self) -> Vec<String> {
        let cx = self.cx;
        let layout = &self.layout;
        let mut notes = Vec::new();
        let unsure = self
            .outputs_bank
            .unsure
            .iter()
            .chain(&self.inputs_bank.unsure);
        let mut unsure: Vec<&str> = unsure.map(|p| cx.part_name(*p)).collect();
        unsure.dedup();
        if !unsure.is_empty() {
            notes.push(format!(
                "No source states how much capacitance the DC voltage takes from {}. The nominal value counts, so the voltage ripple can be higher.",
                unsure.join(", ")
            ));
        }
        let sheet = |part: PartId| cx.board().part(part).sheet;
        let shares = |c: &&Converter| {
            c.part != layout.part
                && layout.input.is_some_and(|net| c.inputs.contains(&net))
                && sheet(c.part) == sheet(layout.part)
        };
        let mut others: Vec<&str> = cx
            .tree
            .converters
            .iter()
            .filter(shares)
            .map(|c| cx.part_name(c.part))
            .collect();
        others.dedup();
        if !others.is_empty() && !self.inputs_bank.parts.is_empty() {
            notes.push(format!(
                "The input capacitors serve {} too. The figures leave its ripple current out.",
                others.join(", ")
            ));
        }
        notes
    }

    fn loss_notes(&self, losses: &[Losses]) -> Vec<String> {
        let cx = self.cx;
        if losses.is_empty() {
            return vec![format!(
                "No MOSFET outside {} is on its switching node, so there are no MOSFET losses: its datasheet has those of the switches inside.",
                cx.part_name(self.layout.part)
            )];
        }
        let mut notes = vec![
            "The MOSFET losses leave out the reverse recovery of the body diode and the charge of the output capacitance."
                .to_owned(),
        ];
        if losses.iter().any(|l| l.gate.is_ok()) {
            notes.push(
                "The gate charge is that at the lowest gate voltage of the datasheet. It grows with the gate drive, so the gate loss is higher when the drive is above that voltage."
                    .to_owned(),
            );
        }
        for l in losses {
            let name = cx.part_name(l.switch.part);
            let limit = stated(
                cx,
                l.switch.part,
                "junction_max",
                "junction",
                Unit::Celsius,
                "",
            );
            if let (Ok(junction), Ok(limit)) = (&l.junction, limit)
                && junction.spread.high > limit.spread.high
            {
                notes.push(format!(
                    "The chip of {name} can get hotter than the {} that it is made for.",
                    Unit::Celsius.show(limit.spread.high)
                ));
            }
            let is_beside = |o: &&Losses| {
                o.switch.node == l.switch.node && o.switch.is_main == l.switch.is_main
            };
            if losses.iter().filter(is_beside).count() > 1 {
                notes.push(format!(
                    "{name} has another transistor in parallel. Each is taken to carry an equal part of the current."
                ));
            }
        }
        notes
    }
}

/// A value computed from the input voltage, the output voltage and others, in this order. The ripple of a step-up
/// converter goes with `Vin · (1 - Vin / Vout)`, highest at half the output voltage, and its share of the inductor
/// current with `Vin² · (1 - Vin / Vout)`, highest at two thirds. The input current of a step-down one is highest at
/// twice the output voltage. Such a point between the ends of the input voltage counts beside them.
fn over_input(
    unit: Unit,
    topology: Topology,
    from: &[&Reading],
    formula: impl Fn(&[f64]) -> f64,
) -> Reading {
    let mut found = compute(unit, from, &formula)?;
    let [Ok(input), Ok(output), ..] = from else {
        return Ok(found);
    };
    let turns: &[f64] = match topology {
        Topology::Buck => &[2.0],
        Topology::Boost => &[0.5, 2.0 / 3.0],
    };
    for turn in turns {
        let volts = output.spread.nominal * turn;
        if volts <= input.spread.low || volts >= input.spread.high {
            continue;
        }
        let at_turn: Reading = Ok(Known {
            spread: Spread::exact(volts),
            ..input.clone()
        });
        let mut from = from.to_vec();
        from[0] = &at_turn;
        let there = compute(unit, &from, &formula)?.spread;
        found.spread.low = found.spread.low.min(there.low);
        found.spread.high = found.spread.high.max(there.high);
    }
    Ok(found)
}

/// The inductance of one phase
fn inductance(cx: &Circuit, layout: &Layout) -> Reading {
    let first = layout.coils[0];
    let is_beside = |c: &&Coil| c.node == first.node && c.part != first.part;
    if let Some(other) = layout.coils.iter().find(is_beside) {
        return Err(Missing::new(format!(
            "{} and {} are both on the switching node: this calculation is for one inductor in each phase.",
            cx.part_name(first.part),
            cx.part_name(other.part)
        )));
    }
    cx.main_value(first.part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-6), "{a} is not {b}");
    }

    #[test]
    fn a_step_down_stage() {
        // 10 V to 5 V, 2 A, 500 kHz, 10 µH: D = 0.5, ΔI = 5 V · 0.5 / (500 kHz · 10 µH) = 0.5 A
        let p = Point::of(Topology::Buck, [10.0, 5.0], 2.0, 500e3, 10e-6).unwrap();
        close(p.ripple, 0.5);
        close(p.inductor_peak(), 2.25);
        close(p.inductor_rms(), (4.0 + 0.25 / 12.0_f64).sqrt());
        // 0.5 A / (8 · 500 kHz · 10 µF) = 12.5 mV; 2 A · 0.5 · 0.5 / (500 kHz · 10 µF) = 100 mV
        close(p.output_ripple(10e-6), 12.5e-3);
        close(p.input_ripple(10e-6), 0.1);
        close(p.output_step(), 0.5);
    }

    #[test]
    fn a_step_up_stage() {
        // 5 V to 10 V, 1 A, 500 kHz, 10 µH: D = 0.5, mean 2 A, ΔI = 5 V · 0.5 / 5 = 0.5 A
        let p = Point::of(Topology::Boost, [5.0, 10.0], 1.0, 500e3, 10e-6).unwrap();
        close(p.inductor_peak(), 2.25);
        // 1 A · 0.5 / (500 kHz · 10 µF) = 100 mV; the input has the triangle
        close(p.output_ripple(10e-6), 0.1);
        close(p.input_ripple(10e-6), 12.5e-3);
        close(p.output_step(), 2.25);
        assert_eq!(
            Point::of(Topology::Boost, [10.0, 5.0], 1.0, 500e3, 10e-6),
            None
        );
    }

    #[test]
    fn the_losses_of_a_switch() {
        let s = Switched {
            volts: 12.0,
            amps: 5.0,
            ripple: 0.0,
            share: 0.25,
            hertz: 500e3,
        };
        // 25 A² · 0.25 · 10 mΩ, 12 V · 5 A · 20 ns · 500 kHz, 10 nC · 5 V · 500 kHz, 2 · 1 V · 5 A · 20 ns · 500 kHz
        close(s.conduction(0.01), 0.0625);
        close(s.overlap(20e-9), 0.6);
        close(s.gate(10e-9, 5.0), 0.025);
        close(s.dead_time(1.0, 20e-9), 0.1);
    }

    #[test]
    fn a_peak_between_the_ends_of_the_input() {
        // Vin² · (1 - Vin / 24 V) for 9 V to 20 V: 50.6 and 66.7 at the ends, 72 at 12 V, 85.3 at 16 V
        let volts = |spread| -> Reading { Ok(Known::assumed("volts", spread, Unit::Volt, "test")) };
        let (input, output) = (
            volts(Spread::new(9.0, 12.0, 20.0)),
            volts(Spread::exact(24.0)),
        );
        let share = |v: &[f64]| v[0] * v[0] * (1.0 - v[0] / v[1]);
        let found = over_input(Unit::One, Topology::Boost, &[&input, &output], share);
        let found = found.unwrap().spread;
        close(found.low, 50.625);
        close(found.nominal, 72.0);
        close(found.high, 256.0 / 3.0);
        // Vin · (1 - Vin / 24 V) is highest at 12 V; for 9 V to 11 V only the ends count
        let ripple = |v: &[f64]| v[0] * (1.0 - v[0] / v[1]);
        let found = over_input(Unit::One, Topology::Boost, &[&input, &output], ripple);
        close(found.unwrap().spread.high, 6.0);
        let input = volts(Spread::new(9.0, 10.0, 11.0));
        let found = over_input(Unit::One, Topology::Boost, &[&input, &output], ripple);
        close(found.unwrap().spread.high, 11.0 * 13.0 / 24.0);
        // D · (1 - D) of 5 V from 6 V to 20 V is highest at 10 V
        let (input, output) = (
            volts(Spread::new(6.0, 8.0, 20.0)),
            volts(Spread::exact(5.0)),
        );
        let pulses = |v: &[f64]| v[1] / v[0] * (1.0 - v[1] / v[0]);
        let found = over_input(Unit::One, Topology::Buck, &[&input, &output], pulses);
        close(found.unwrap().spread.high, 0.25);
    }

    #[test]
    fn capacitors_share_by_their_impedance() {
        // Without resistance by capacitance; with little reactance by resistance
        close(share_of_first(&[(30e-6, 0.0), (10e-6, 0.0)], 1e5), 0.75);
        let by_ohms = share_of_first(&[(1.0, 0.01), (1.0, 0.03)], 1e6);
        assert!((by_ohms - 0.75).abs() < 1e-3, "{by_ohms}");
    }
}
