//! Logic truth tables (RPT-14). The truth tables of gates, buffers and inverters, across several ICs where the output
//! of one drives an input of another.
//!
//! Three steps: what a gate does with levels (here), which gates the board has (`parts`), and how their nets connect
//! them (`wiring`). The entry of a circuit is here too.
//!
//! What is not a circuit of this kind: flip-flops, registers and counters (their outputs depend on the past), decoders
//! and multiplexers (no function here yet), level translators, analog switches, gate drivers of MOSFETs, and a spare
//! gate whose output goes nowhere.

use crate::circuit::Circuit;
use crate::entry::{Cell, Entry, Figure, Input, Table, Value};
use crate::input::Inputs;
use crate::reading::{Missing, Spread};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_model::{NetId, PartId, PinId, Provenance};
use parts::{Gate, gates};
use std::collections::{BTreeMap, BTreeSet};
use wiring::{Source, Wiring};

mod parts;
mod wiring;

/// The most inputs a table is made for: 64 rows
const INPUTS_MAX: usize = 6;
/// The most nets a formula names; a longer one is harder to read than the table of the gates
const TERMS_MAX: usize = 32;

/// The truth tables of logic ICs, across several ICs where they are connected.
pub static CALC: Calculation = Calculation {
    name: "logic",
    title: "Logic truth tables",
    summary: "The truth tables of logic ICs, across several ICs where they are connected.",
    features: &["RPT-14"],
    inputs: &[],
    run,
};

// Levels and functions

/// The level of a net, or what an output gives
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Low,
    High,
    /// Nothing drives it: high impedance
    Open,
    /// One output drives it low while another drives it high
    Clash,
    Unknown,
}

impl Level {
    fn of(bit: Option<bool>) -> Level {
        match bit {
            Some(true) => Level::High,
            Some(false) => Level::Low,
            None => Level::Unknown,
        }
    }

    /// What an input reads: a net that floats or clashes has no certain level
    fn bit(self) -> Option<bool> {
        match self {
            Level::High => Some(true),
            Level::Low => Some(false),
            Level::Open | Level::Clash | Level::Unknown => None,
        }
    }
}

/// How a gate joins its inputs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Join {
    And,
    Or,
    /// High with an odd number of high inputs
    Xor,
}

impl Join {
    fn word(self) -> &'static str {
        match self {
            Join::And => "and",
            Join::Or => "or",
            Join::Xor => "xor",
        }
    }

    /// The input level that changes nothing
    fn neutral(self) -> bool {
        self == Join::And
    }

    /// The result, also with unknown inputs where the known ones decide it
    fn of(self, bits: &[Option<bool>]) -> Option<bool> {
        if self == Join::Xor {
            return bits
                .iter()
                .try_fold(false, |odd, bit| bit.map(|bit| odd ^ bit));
        }
        let decides = Some(!self.neutral());
        if bits.contains(&decides) {
            decides
        } else if bits.contains(&None) {
            None
        } else {
            Some(self.neutral())
        }
    }
}

/// An input of a configurable gate as its selector takes it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pick {
    input: usize,
    inverted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    /// A buffer or an inverter
    Pass,
    Join(Join),
    /// A configurable gate: In2 selects one of the others. The inputs are In0, In1 and In2.
    Select {
        low: Pick,
        high: Pick,
    },
}

/// What the output stage makes of the level
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    PushPull,
    /// Also open collector: it pulls low only
    OpenDrain,
    /// Tri-state; the enable is the last input
    Enabled {
        active_low: bool,
    },
}

/// What one gate does
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Function {
    op: Op,
    inverted: bool,
    stage: Stage,
    /// How many inputs the type has beside an enable, where the source says so
    inputs: Option<usize>,
}

impl Function {
    fn new(op: Op, inverted: bool, inputs: Option<usize>) -> Function {
        Function {
            op,
            inverted,
            stage: Stage::PushPull,
            inputs,
        }
    }

    fn gate(join: Join, inverted: bool, inputs: usize) -> Function {
        Function::new(Op::Join(join), inverted, Some(inputs))
    }

    fn pass(inverted: bool) -> Function {
        Function::new(Op::Pass, inverted, Some(1))
    }

    /// A configurable gate: what the output is with In2 low and with In2 high
    fn select(low: Pick, high: Pick, inverted: bool) -> Function {
        Function::new(Op::Select { low, high }, inverted, Some(3))
    }

    fn staged(self, stage: Stage) -> Function {
        Function { stage, ..self }
    }

    fn open_drain(self) -> Function {
        self.staged(Stage::OpenDrain)
    }

    fn name(self) -> String {
        let name = match (self.op, self.inverted) {
            (Op::Pass, false) => "buffer",
            (Op::Pass, true) => "inverter",
            (Op::Join(Join::And), false) => "AND",
            (Op::Join(Join::And), true) => "NAND",
            (Op::Join(Join::Or), false) => "OR",
            (Op::Join(Join::Or), true) => "NOR",
            (Op::Join(Join::Xor), false) => "XOR",
            (Op::Join(Join::Xor), true) => "XNOR",
            (Op::Select { .. }, _) => "configurable gate",
        };
        let stage = match self.stage {
            Stage::PushPull => "",
            Stage::OpenDrain => ", open drain",
            Stage::Enabled { active_low: true } => ", tri-state, enabled by low",
            Stage::Enabled { active_low: false } => ", tri-state, enabled by high",
        };
        format!("{name}{stage}")
    }

    /// What the output gives; the inputs in the order of the function, an enable last
    fn output(self, levels: &[Level]) -> Level {
        let mut bits: Vec<Option<bool>> = levels.iter().map(|l| l.bit()).collect();
        let enable = match self.stage {
            Stage::Enabled { active_low } => match bits.pop().flatten() {
                Some(enable) => Some(enable != active_low),
                None => return Level::Unknown,
            },
            Stage::PushPull | Stage::OpenDrain => None,
        };
        let joined = match self.op {
            Op::Pass => bits[0],
            Op::Join(join) => join.of(&bits),
            Op::Select { low, high } => {
                let pick = |p: Pick| bits[p.input].map(|bit| bit ^ p.inverted);
                match bits[2] {
                    Some(true) => pick(high),
                    Some(false) => pick(low),
                    None => pick(low).filter(|bit| pick(high) == Some(*bit)),
                }
            }
        };
        let level = Level::of(joined.map(|bit| bit ^ self.inverted));
        match (self.stage, level) {
            (Stage::OpenDrain, Level::High) => Level::Open,
            _ if enable == Some(false) => Level::Open,
            _ => level,
        }
    }

    /// The level before the output stage as a formula; the enable is not among the inputs
    fn formula(self, inputs: &[Expr]) -> Expr {
        let joined = match self.op {
            Op::Pass => inputs[0].clone(),
            Op::Join(join) => Expr::join(join, inputs.to_vec()),
            Op::Select { low, high } => {
                let pick = |p: Pick| match p.inverted {
                    true => inputs[p.input].clone().not(),
                    false => inputs[p.input].clone(),
                };
                let select = &inputs[2];
                let low = Expr::join(Join::And, vec![select.clone().not(), pick(low)]);
                let high = Expr::join(Join::And, vec![select.clone(), pick(high)]);
                Expr::join(Join::Or, vec![low, high])
            }
        };
        match self.inverted {
            true => joined.not(),
            false => joined,
        }
    }
}

/// The level of a net by what its outputs give, each with whether it is open drain; `rest` with all of them open
fn wired(drives: &[(Level, bool)], rest: Level) -> Level {
    let has = |wanted: Level| drives.iter().any(|(level, _)| *level == wanted);
    let (low, high) = (has(Level::Low), has(Level::High));
    // An open-drain output of unknown level is low or open: it changes nothing on a net that is held low
    let is_unsure = drives
        .iter()
        .any(|(level, open_drain)| *level == Level::Unknown && !(*open_drain && low));
    match (low, high) {
        (true, true) => Level::Clash,
        _ if is_unsure => Level::Unknown,
        (true, false) => Level::Low,
        (false, true) => Level::High,
        (false, false) => rest,
    }
}

/// A formula over nets
#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Const(bool),
    Net(String),
    Not(Box<Expr>),
    Join(Join, Vec<Expr>),
}

impl Expr {
    fn not(self) -> Expr {
        match self {
            Expr::Const(bit) => Expr::Const(!bit),
            Expr::Not(inner) => *inner,
            other => Expr::Not(Box::new(other)),
        }
    }

    /// Joins terms and drops what changes nothing: constants, and a term given twice
    fn join(join: Join, terms: Vec<Expr>) -> Expr {
        let mut kept: Vec<Expr> = Vec::new();
        let mut is_inverted = false;
        let flat = terms.into_iter().flat_map(|term| match term {
            Expr::Join(inner, terms) if inner == join => terms,
            other => vec![other],
        });
        for term in flat {
            match term {
                Expr::Const(bit) if join == Join::Xor => is_inverted ^= bit,
                Expr::Const(bit) if bit == join.neutral() => {}
                Expr::Const(bit) => return Expr::Const(bit),
                term => match kept.iter().position(|k| *k == term) {
                    // Twice the same: x xor x is low
                    Some(at) if join == Join::Xor => drop(kept.remove(at)),
                    Some(_) => {}
                    None => kept.push(term),
                },
            }
        }
        let joined = match kept.len() {
            0 => Expr::Const(join.neutral()),
            1 => kept.remove(0),
            _ => Expr::Join(join, kept),
        };
        match is_inverted {
            true => joined.not(),
            false => joined,
        }
    }

    /// How many nets it names
    fn terms(&self) -> usize {
        match self {
            Expr::Const(_) => 0,
            Expr::Net(_) => 1,
            Expr::Not(inner) => inner.terms(),
            Expr::Join(_, terms) => terms.iter().map(Expr::terms).sum(),
        }
    }

    /// `not (/A and /B)`
    fn show(&self) -> String {
        match self {
            Expr::Const(bit) => format!("always {}", u8::from(*bit)),
            Expr::Net(name) => name.clone(),
            Expr::Not(inner) => format!("not {}", inner.show_within()),
            Expr::Join(join, terms) => {
                let terms: Vec<String> = terms.iter().map(Expr::show_within).collect();
                terms.join(&format!(" {} ", join.word()))
            }
        }
    }

    fn show_within(&self) -> String {
        match self {
            Expr::Join(..) => format!("({})", self.show()),
            _ => self.show(),
        }
    }
}

// One circuit

/// What an output does, in words and as a term of the next gate's formula
struct Formula {
    text: Result<String, Missing>,
    logic: Result<Expr, Missing>,
}

impl Formula {
    fn plain(expr: Expr) -> Formula {
        if expr.terms() > TERMS_MAX {
            return Formula::missing(Missing::new(format!(
                "The formula names more than {TERMS_MAX} nets: the table Gates has each step of it."
            )));
        }
        Formula {
            text: Ok(expr.show()),
            logic: Ok(expr),
        }
    }

    fn missing(missing: Missing) -> Formula {
        Formula {
            text: Err(missing.clone()),
            logic: Err(missing),
        }
    }
}

/// Gates that drive each other
struct Group<'a> {
    wiring: &'a Wiring<'a>,
    /// The first in the signal's way first
    gates: Vec<usize>,
    /// Those that are in a loop
    loops: BTreeSet<usize>,
    /// The most gates that a signal passes; 0 with a loop
    depth: usize,
    /// The nets that are inputs of the table
    inputs: Vec<NetId>,
    /// The nets that the gates drive: those inside the circuit first, then those that leave it
    driven: Vec<NetId>,
    /// Those that leave it
    outputs: Vec<NetId>,
}

impl<'a> Group<'a> {
    fn of(wiring: &'a Wiring<'a>, members: &[usize]) -> Group<'a> {
        let is_loop = |gate: &usize| wiring.cone(wiring.before(*gate)).contains(gate);
        let loops: BTreeSet<usize> = members.iter().copied().filter(is_loop).collect();
        let mut depths: BTreeMap<usize, usize> = BTreeMap::new();
        let mut gates = Vec::new();
        loop {
            let ready = members.iter().copied().find_map(|gate| {
                let before = wiring.before(gate);
                let depth = before.iter().map(|b| depths.get(b).copied());
                let depth: Option<Vec<usize>> = depth.collect();
                let is_new = !depths.contains_key(&gate);
                let depth = depth.filter(|_| is_new)?;
                Some((gate, depth.into_iter().max().unwrap_or(0) + 1))
            });
            let Some((gate, depth)) = ready else { break };
            depths.insert(gate, depth);
            gates.push(gate);
        }
        // What is left is in a loop or behind one
        gates.extend(members.iter().filter(|gate| !depths.contains_key(*gate)));

        let mut inputs = Vec::new();
        let mut read = BTreeSet::new();
        let mut driven = Vec::new();
        for gate in &gates {
            let gate = &wiring.gates[*gate];
            for net in gate.inputs.iter().filter_map(|pin| wiring.read(*pin)) {
                read.insert(net);
                let is_free = matches!(wiring.nodes[&net].source, Source::Free);
                if is_free && !inputs.contains(&net) {
                    inputs.push(net);
                }
            }
            let output = wiring.pins[&gate.output];
            let is_driven = !wiring.drivers(output).is_empty();
            if is_driven && !driven.contains(&output) {
                driven.push(output);
            }
        }
        driven.sort_by_key(|net| !read.contains(net));
        let leaves = |net: &NetId| !read.contains(net) || wiring.nodes[net].is_used;
        let mut outputs: Vec<NetId> = driven.iter().copied().filter(leaves).collect();
        if outputs.is_empty() {
            outputs.clone_from(&driven);
        }
        Group {
            wiring,
            gates,
            depth: match loops.is_empty() {
                true => depths.values().copied().max().unwrap_or(0),
                false => 0,
            },
            loops,
            inputs,
            driven,
            outputs,
        }
    }

    fn name(&self, root: NetId) -> &'a str {
        let wiring = self.wiring;
        wiring.cx.net_name(wiring.nodes[&root].name)
    }

    fn names(&self, roots: &[NetId]) -> String {
        let names: Vec<&str> = roots.iter().map(|root| self.name(*root)).collect();
        names.join(", ")
    }

    /// The level of an input pin with the levels of the free and driven nets
    fn level(&self, pin: PinId, levels: &BTreeMap<NetId, Level>) -> Level {
        let Some(net) = self.wiring.read(pin) else {
            return Level::Unknown;
        };
        match &self.wiring.nodes[&net].source {
            Source::Fixed(level, _) => *level,
            _ => levels.get(&net).copied().unwrap_or(Level::Unknown),
        }
    }

    /// The levels of the inputs in each row of the truth table; the first input changes the slowest, as in a datasheet
    fn given(&self) -> impl Iterator<Item = Vec<Level>> {
        let count = self.inputs.len();
        (0..1_usize << count).map(move |row| {
            let bit = |at: usize| Level::of(Some((row >> (count - 1 - at)) & 1 == 1));
            (0..count).map(bit).collect()
        })
    }

    /// The driven nets that have one level whatever the inputs are, also where an open pin or a loop leaves the
    /// formula of a gate without a term
    fn constants(&self) -> BTreeMap<NetId, Level> {
        let rows: Vec<BTreeMap<NetId, Level>> = match self.inputs.len() <= INPUTS_MAX {
            true => self.given().map(|given| self.settle(&given)).collect(),
            false => vec![self.settle(&vec![Level::Unknown; self.inputs.len()])],
        };
        let constant = |net: &NetId| {
            let level = rows.first()?[net];
            let is_level = matches!(level, Level::Low | Level::High | Level::Open);
            (is_level && rows.iter().all(|row| row[net] == level)).then_some((*net, level))
        };
        self.driven.iter().filter_map(constant).collect()
    }

    /// The levels of the driven nets with given inputs. Every net starts unknown and takes the level that the known
    /// ones decide, until nothing changes: a net in a loop stays unknown where the inputs do not decide it (ternary
    /// simulation, E. B. Eichelberger, Hazard Detection in Combinational and Sequential Switching Circuits, IBM
    /// Journal, March 1965).
    fn settle(&self, given: &[Level]) -> BTreeMap<NetId, Level> {
        let wiring = self.wiring;
        let given = self.inputs.iter().copied().zip(given.iter().copied());
        let mut levels: BTreeMap<NetId, Level> = given.collect();
        // Each round settles one net at least
        for _ in 0..=self.driven.len() {
            let mut is_changed = false;
            for net in &self.driven {
                let drives: Vec<(Level, bool)> = wiring
                    .drivers(*net)
                    .iter()
                    .map(|gate| self.drive(&wiring.gates[*gate], &levels))
                    .collect();
                let level = wired(&drives, wiring.nodes[net].rest);
                is_changed |= levels.insert(*net, level) != Some(level);
            }
            if !is_changed {
                break;
            }
        }
        levels
    }

    /// What a gate's output gives, and whether it is open drain
    fn drive(&self, gate: &Gate, levels: &BTreeMap<NetId, Level>) -> (Level, bool) {
        let Ok(function) = &gate.function else {
            return (Level::Unknown, false);
        };
        let inputs: Vec<Level> = gate
            .inputs
            .iter()
            .map(|pin| self.level(*pin, levels))
            .collect();
        (function.output(&inputs), function.stage == Stage::OpenDrain)
    }

    /// Why the level of a driven net is not known
    fn why(&self, net: NetId) -> Missing {
        let wiring = self.wiring;
        let cone = wiring.cone(wiring.drivers(net).to_vec());
        for gate in &cone {
            if let Err(missing) = &wiring.gates[*gate].function {
                return missing.clone();
            }
        }
        for pin in cone.iter().flat_map(|gate| &wiring.gates[*gate].inputs) {
            match wiring.read(*pin).map(|net| &wiring.nodes[&net].source) {
                None => return self.open(*pin),
                Some(Source::Fixed(Level::Unknown, why)) => return Missing::new(why),
                Some(_) => {}
            }
        }
        if cone.iter().any(|gate| self.loops.contains(gate)) {
            return self.looped();
        }
        let driven = cone.iter().map(|g| wiring.pins[&wiring.gates[*g].output]);
        let unsure = driven
            .map(|root| &wiring.nodes[&root])
            .find(|node| node.rest == Level::Unknown);
        match unsure {
            Some(node) => Missing::new(wiring.both_ways(node)),
            None => Missing::new(format!(
                "A net before {} floats, or two outputs drive it against each other.",
                self.name(net)
            )),
        }
    }

    fn open(&self, pin: PinId) -> Missing {
        Missing::new(format!(
            "The input {} is open, so nothing sets its level.",
            self.wiring.cx.pin_name(pin)
        ))
    }

    fn looped(&self) -> Missing {
        let outputs = self.loops.iter().map(|gate| {
            let output = self.wiring.gates[*gate].output;
            self.wiring.cx.pin_name(output)
        });
        Missing::new(format!(
            "The outputs {} lead back to the inputs of their own gates: the level depends on what was before, or it swings.",
            outputs.collect::<Vec<String>>().join(", ")
        ))
    }

    /// The formulas of the driven nets
    fn formulas(&self) -> BTreeMap<NetId, Formula> {
        let constant = |(net, level): (NetId, Level)| {
            let formula = match level.bit() {
                Some(bit) => Formula::plain(Expr::Const(bit)),
                None => Formula {
                    text: Ok("always Z".to_owned()),
                    logic: Err(self.floats(net)),
                },
            };
            (net, formula)
        };
        let mut known: BTreeMap<NetId, Formula> =
            self.constants().into_iter().map(constant).collect();
        // The nets inside come first in `driven`, but only the order of the gates has every net after what it needs
        for gate in &self.gates {
            let net = self.wiring.pins[&self.wiring.gates[*gate].output];
            let drivers = self.wiring.drivers(net);
            let is_last = self.gates.iter().rev().find(|g| drivers.contains(g)) == Some(gate);
            if is_last && !known.contains_key(&net) {
                let formula = self.formula(net, &known);
                known.insert(net, formula.unwrap_or_else(Formula::missing));
            }
        }
        known
    }

    fn floats(&self, net: NetId) -> Missing {
        Missing::new(format!(
            "{} floats while no output drives it.",
            self.name(net)
        ))
    }

    fn formula(&self, net: NetId, known: &BTreeMap<NetId, Formula>) -> Result<Formula, Missing> {
        let wiring = self.wiring;
        let mut terms = Vec::new();
        for gate in wiring.drivers(net) {
            let gate = &wiring.gates[*gate];
            let function = gate.function.clone()?;
            let inputs = gate.inputs.iter().map(|pin| self.term(*pin, known));
            let mut inputs = inputs.collect::<Result<Vec<Expr>, Missing>>()?;
            let on = match function.stage {
                Stage::Enabled { active_low } => {
                    let enable = inputs.pop().expect("an enabled stage has an enable");
                    if active_low { enable.not() } else { enable }
                }
                Stage::PushPull | Stage::OpenDrain => Expr::Const(true),
            };
            terms.push((function.stage, function.formula(&inputs), on));
        }
        let rest = wiring.nodes[&net].rest;
        if terms.iter().all(|(stage, ..)| *stage == Stage::OpenDrain) {
            // Each may pull it low, so it is high only when all let go
            let terms = terms.into_iter().map(|(_, expr, _)| expr).collect();
            let high = Expr::join(Join::And, terms);
            return match rest {
                Level::High => Ok(Formula::plain(high)),
                Level::Low => Ok(Formula::plain(Expr::Const(false))),
                Level::Open | Level::Clash => Ok(Formula {
                    text: match &high {
                        Expr::Const(true) => Ok("always Z".to_owned()),
                        Expr::Const(false) => Ok("always 0".to_owned()),
                        _ => Ok(format!("0 when {}, else Z", high.not().show())),
                    },
                    logic: Err(self.floats(net)),
                }),
                Level::Unknown => Err(Missing::new(wiring.both_ways(&wiring.nodes[&net]))),
            };
        }
        let Ok([(_, expr, on)]) = <[_; 1]>::try_from(terms) else {
            return Err(Missing::new(format!(
                "Several outputs share {}: the truth table has what they give together.",
                self.name(net)
            )));
        };
        Ok(match (on, rest) {
            (Expr::Const(true), _) => Formula::plain(expr),
            (on, Level::High) => Formula::plain(Expr::join(Join::Or, vec![expr, on.not()])),
            (on, Level::Low) => Formula::plain(Expr::join(Join::And, vec![expr, on])),
            (_, Level::Unknown) => {
                return Err(Missing::new(wiring.both_ways(&wiring.nodes[&net])));
            }
            (Expr::Const(false), _) => Formula {
                text: Ok("always Z".to_owned()),
                logic: Err(self.floats(net)),
            },
            (on, _) => {
                let level = match &expr {
                    Expr::Const(bit) => u8::from(*bit).to_string(),
                    expr => expr.show(),
                };
                Formula {
                    text: Ok(format!("{level} when {}, else Z", on.show())),
                    logic: Err(self.floats(net)),
                }
            }
        })
    }

    /// What an input pin puts into a formula
    fn term(&self, pin: PinId, known: &BTreeMap<NetId, Formula>) -> Result<Expr, Missing> {
        let net = self.wiring.read(pin).ok_or_else(|| self.open(pin))?;
        match &self.wiring.nodes[&net].source {
            Source::Fixed(level, why) => {
                let bit = level.bit().ok_or_else(|| Missing::new(why))?;
                Ok(Expr::Const(bit))
            }
            Source::Gates(_) => match known.get(&net) {
                Some(formula) => formula.logic.clone(),
                None => Err(self.looped()),
            },
            Source::Through(..) | Source::Free => Ok(Expr::Net(self.name(net).to_owned())),
        }
    }

    fn entry(&self) -> Entry {
        let outputs = self.names(&self.outputs);
        let title = match self.inputs.is_empty() {
            true => outputs,
            false => format!("{outputs} from {}", self.names(&self.inputs)),
        };
        let (parts, nets) = self.subjects();
        let mut entry = Entry::new(title).about(nets).about(parts);
        let formulas = self.formulas();
        entry.figures = self.figures(&formulas);
        entry.notes = self.notes();
        if self.inputs.len() <= INPUTS_MAX {
            entry.tables.push(self.truth_table());
        } else {
            let is_missing = |net: &NetId| formulas.get(net).is_none_or(|f| f.text.is_err());
            let missing: Vec<NetId> = self.outputs.iter().copied().filter(is_missing).collect();
            let formulas = match missing.as_slice() {
                [] => "the formulas say the same".to_owned(),
                missing => format!("no formula describes {}", self.names(missing)),
            };
            entry.notes.push(format!(
                "The circuit has {} inputs. A truth table is made for up to {INPUTS_MAX}; {formulas}.",
                self.inputs.len()
            ));
        }
        entry.tables.push(self.gate_table());
        entry
    }

    /// Every net on the pins of the gates, with the resistors on the way
    fn nodes(&self) -> BTreeSet<NetId> {
        let mut roots = BTreeSet::new();
        for gate in &self.gates {
            let gate = &self.wiring.gates[*gate];
            for pin in gate.inputs.iter().chain([&gate.output]) {
                let mut next = self.wiring.pins.get(pin).copied();
                while let Some(root) = next {
                    roots.insert(root);
                    next = match self.wiring.nodes[&root].source {
                        Source::Through(_, far) => Some(far),
                        _ => None,
                    };
                }
            }
        }
        roots
    }

    fn subjects(&self) -> (BTreeSet<PartId>, Vec<NetId>) {
        let gates = self.gates.iter().map(|g| self.wiring.gates[*g].part);
        let mut parts: BTreeSet<PartId> = gates.collect();
        let named = |root: &NetId| self.wiring.nodes[root].name;
        // The outputs and inputs come first, then what is between them
        let mut nets: Vec<NetId> = self.outputs.iter().chain(&self.inputs).map(named).collect();
        for root in self.nodes() {
            let node = &self.wiring.nodes[&root];
            nets.extend(&node.tied.nets);
            parts.extend(&node.tied.parts);
            if let Source::Through(part, _) = node.source {
                parts.insert(part);
            }
            if matches!(node.source, Source::Gates(_) | Source::Fixed(..)) {
                parts.extend(&node.pulls);
            }
        }
        (parts, nets)
    }

    fn figures(&self, formulas: &BTreeMap<NetId, Formula>) -> Vec<Figure> {
        let mut out = Vec::new();
        for net in &self.outputs {
            let value = match formulas.get(net).map(|f| f.text.clone()) {
                Some(Ok(text)) => Value::text(text),
                Some(Err(missing)) => Value::unknown(missing.0),
                None => Value::unknown(self.looped().0),
            };
            out.push(Figure::of(
                format!("Function of {}", self.name(*net)),
                "When the output is high, as a formula of the inputs; Z means that nothing drives it.",
                value,
                self.sources(*net),
            ));
        }
        let count = |n: usize| Value::number(Spread::exact(n as f64), Unit::One);
        out.push(Figure::of(
            "Inputs",
            "How many nets decide the outputs; the truth table has a row for each combination of their levels.",
            count(self.inputs.len()),
            Vec::new(),
        ));
        let depth = match self.loops.is_empty() {
            true => count(self.depth),
            false => Value::unknown(self.looped().0),
        };
        out.push(Figure::of(
            "Gates in series",
            "The most gates that a signal passes from an input to an output; each adds its delay.",
            depth,
            Vec::new(),
        ));
        out
    }

    /// What the formula of a net rests on: the function of each gate before it
    fn sources(&self, net: NetId) -> Vec<Input> {
        let wiring = self.wiring;
        let mut parts = BTreeSet::new();
        let mut out = Vec::new();
        for gate in wiring.cone(wiring.drivers(net).to_vec()) {
            let gate = &wiring.gates[gate];
            if let Ok(function) = &gate.function
                && parts.insert(gate.part)
            {
                let rule = gate.place.clone();
                out.push(Input::new(
                    format!("{} function", wiring.cx.part_name(gate.part)),
                    Value::text(function.name()),
                    Provenance::Derived { rule },
                ));
            }
        }
        out
    }

    fn truth_table(&self) -> Table {
        let input = "A level that the circuit is given: 0 is low, 1 is high.";
        let inside = "A net between the gates: 0 is low, 1 is high, Z is driven by nothing.";
        let output = "What the circuit gives: 0 is low, 1 is high, Z is driven by nothing.";
        let mut columns: Vec<(&str, &str)> = Vec::new();
        columns.extend(self.inputs.iter().map(|net| (self.name(*net), input)));
        columns.extend(self.driven.iter().map(|net| {
            let help = match self.outputs.contains(net) {
                true => output,
                false => inside,
            };
            (self.name(*net), help)
        }));
        let mut table = Table::new("Truth table", &columns);
        for given in self.given() {
            let levels = self.settle(&given);
            let nets = self.inputs.iter().chain(&self.driven);
            table.row(nets.map(|net| self.cell(*net, levels[net])).collect());
        }
        table
    }

    fn cell(&self, net: NetId, level: Level) -> Cell {
        let name = self.name(net);
        let reason = match level {
            Level::Low => return Cell::text("0"),
            Level::High => return Cell::text("1"),
            Level::Open => return Cell::text("Z"),
            Level::Clash => format!("Two outputs on {name} drive against each other."),
            Level::Unknown => self.why(net).0,
        };
        Value::unknown(reason).into()
    }

    fn gate_table(&self) -> Table {
        let columns = [
            ("Part", "The IC that the gate is in."),
            (
                "Output pin",
                "The pin that tells the gate from others of the IC.",
            ),
            ("Gate", "What the gate does with its inputs."),
            ("Inputs", "The nets that it reads; an enable comes last."),
            ("Output", "The net that it drives."),
        ];
        let mut table = Table::new("Gates", &columns);
        for gate in &self.gates {
            let gate = &self.wiring.gates[*gate];
            let kind: Cell = match &gate.function {
                Ok(function) => Cell::text(function.name()),
                Err(missing) => Value::unknown(missing.0.clone()).into(),
            };
            let inputs = gate.inputs.iter().map(|pin| match self.wiring.read(*pin) {
                Some(net) => self.name(net),
                None => "open",
            });
            let output = self.wiring.pins[&gate.output];
            table.row(vec![
                Cell::item(gate.part),
                Cell::text(self.wiring.cx.pin_name(gate.output)),
                kind,
                Cell::text(inputs.collect::<Vec<&str>>().join(", ")),
                Cell::item(self.wiring.nodes[&output].name),
            ]);
        }
        table
    }

    fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for root in self.nodes() {
            let node = &self.wiring.nodes[&root];
            if let Source::Fixed(_, why) = &node.source {
                out.push(why.clone());
            }
            out.extend(node.notes.iter().cloned());
        }
        for gate in &self.gates {
            for pin in &self.wiring.gates[*gate].inputs {
                if self.wiring.read(*pin).is_none() {
                    out.push(self.open(*pin).0);
                }
            }
        }
        if !self.loops.is_empty() {
            out.push(self.looped().0);
        }
        out
    }
}

fn run(cx: &Circuit, _inputs: &Inputs) -> Answer {
    let (gates, notes) = gates(cx);
    let wiring = Wiring::of(cx, gates);
    let groups = wiring.groups();
    let groups = groups.iter().map(|gates| Group::of(&wiring, gates));
    // A gate whose output is on a ground drives nothing
    let circuits = groups.filter(|group| !group.driven.is_empty());
    let mut answer = Answer::of(
        circuits.map(|group| group.entry()).collect(),
        "The board has no gate, buffer or inverter whose output goes somewhere.",
    );
    answer.notes.extend(notes);
    answer
}
