//! Logic truth tables (RPT-14). The truth tables of gates, buffers and inverters, across several ICs where the output
//! of one drives an input of another.
//!
//! The file has three steps: what a gate does with levels, which gates the board has, and how their nets connect them.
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
use erc_analysis::access::is_series;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::pull::pulls;
use erc_model::class::DiodeKind;
use erc_model::part_data::PullSide;
use erc_model::{EcadPinType, NetId, NetKind, PartClass, PartId, PinId, Provenance};
use erc_parts::mpn::mpns;
use std::collections::{BTreeMap, BTreeSet};

/// The most inputs a table is made for: 64 rows
const INPUTS_MAX: usize = 6;
/// The most nets a formula names; a longer one is harder to read than the table of the gates
const TERMS_MAX: usize = 32;
/// The longest maker prefix in front of a 74-series type number: `NLV74HC00`
const MAKER_LETTERS_MAX: usize = 3;
/// Of two resistors into a net, the one this many times smaller sets its level
const DOMINANT_RATIO: f64 = 10.0;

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

// Which gates the board has

/// The families of the 74 series; the empty one is the first TTL (`SN7400`)
const FAMILIES: &[&str] = &[
    "", "ABT", "AC", "ACT", "AHC", "AHCT", "ALS", "ALVC", "AS", "AUC", "AUP", "AVC", "F", "HC",
    "HCS", "HCT", "L", "LCX", "LS", "LV", "LVC", "LVT", "LVX", "S", "VHC", "VHCT",
];

/// The function of a 74-series type number (`SN74LVC1G08DCKR`). The number 74 inside another part's (`LM74700`,
/// `SI7461`) is none.
fn series_74(word: &str) -> Option<Function> {
    let start = word.find("74")?;
    let (maker, rest) = (&word[..start], &word[start + 2..]);
    let is_maker =
        maker.len() <= MAKER_LETTERS_MAX && maker.chars().all(|c| c.is_ascii_alphabetic());
    let letters = rest.chars().take_while(char::is_ascii_alphabetic).count();
    let (family, number) = rest.split_at(letters);
    // `74HCU04` is unbuffered
    let family = family.strip_suffix('U').unwrap_or(family);
    let is_known = match family {
        "" => ["", "SN", "DM"].contains(&maker),
        _ => FAMILIES.contains(&family),
    };
    if !(is_maker && is_known) {
        return None;
    }
    // One to three gates in a small package: `1G08`, `2GU04`, `1T08`
    let (size, number) = match number.as_bytes() {
        [b'1'..=b'3', b'G' | b'T', ..] => (&number[1..2], number[2..].trim_start_matches('U')),
        _ => ("", number),
    };
    function_74(leading_digits(number), size)
}

fn leading_digits(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_ascii_digit());
    &text[..end.unwrap_or(text.len())]
}

/// The function by the number in the 74 series: TI, Logic Guide, SDYU001AD, appendix D, and for 132 the SN74HC132
/// datasheet. `size` is `G` or `T` for the small packages, where 16 and 17 are other functions than in `SN7416` and
/// `SN7417`.
///
/// The configurable gates are by table 7-1 of their datasheets: SN74LVC1G57 (SCES414Q), SN74LVC1G97 (SCES416O) and
/// SN74LVC1G98 (SCES417M). The table of SN74LVC1G58 (SCES415O) names its columns in an order that contradicts its
/// neighbours, so 58 is left out.
fn function_74(number: &str, size: &str) -> Option<Function> {
    use Join::{And, Or, Xor};
    let gate = Function::gate;
    let pick = |input, inverted| Pick { input, inverted };
    let enabled = |active_low| Function::pass(false).staged(Stage::Enabled { active_low });
    Some(match (number, size) {
        ("00" | "132", _) => gate(And, true, 2),
        ("01" | "03" | "38", _) => gate(And, true, 2).open_drain(),
        ("10", _) => gate(And, true, 3),
        ("20", _) => gate(And, true, 4),
        ("30", _) => gate(And, true, 8),
        ("02", _) => gate(Or, true, 2),
        ("27", _) => gate(Or, true, 3),
        ("33", _) => gate(Or, true, 2).open_drain(),
        ("04" | "14", _) => Function::pass(true),
        ("05" | "06", _) | ("16", "G") => Function::pass(true).open_drain(),
        ("08" | "7001", _) => gate(And, false, 2),
        ("09", _) => gate(And, false, 2).open_drain(),
        ("11", _) => gate(And, false, 3),
        ("21", _) => gate(And, false, 4),
        ("32" | "7032", _) => gate(Or, false, 2),
        ("86", _) => gate(Xor, false, 2),
        ("386", _) => gate(Xor, false, 3),
        ("7266", _) => gate(Xor, true, 2),
        ("266", _) => gate(Xor, true, 2).open_drain(),
        ("34", _) | ("17", "G" | "T") => Function::pass(false),
        ("07", _) => Function::pass(false).open_drain(),
        ("125", _) => enabled(true),
        ("126", _) => enabled(false),
        ("57", "G") => Function::select(pick(0, true), pick(1, false), false),
        ("97", "G") => Function::select(pick(1, false), pick(0, false), false),
        ("98", "G") => Function::select(pick(1, false), pick(0, false), true),
        // `74HC4075`
        _ => return function_4000(number),
    })
}

/// The function of a 4000-series type number (`CD4011BE`, `HEF4081B`, `MC14001B`). A bare `4011` counts for a part
/// that is known to be logic.
fn series_4000(word: &str, is_logic: bool) -> Option<Function> {
    let makers = ["CD", "HEF", "HCF", "TC", "MC1"];
    let number = makers.iter().find_map(|maker| word.strip_prefix(maker));
    let number = number.or_else(|| is_logic.then_some(word))?;
    function_4000(leading_digits(number))
}

/// The function by the number in the 4000 series: TI datasheets CD4001B (4001, 4002, 4025), CD4011B (4011, 4012,
/// 4023), CD4049UB (4049, 4050), CD4069UB, CD4070B (4070, 4077), CD4071B (4071, 4072, 4075), CD4081B (4073, 4081,
/// 4082), CD4093B and CD40106B
fn function_4000(number: &str) -> Option<Function> {
    use Join::{And, Or, Xor};
    let gate = Function::gate;
    Some(match number {
        "4001" => gate(Or, true, 2),
        "4002" => gate(Or, true, 4),
        "4025" => gate(Or, true, 3),
        "4011" | "4093" => gate(And, true, 2),
        "4012" => gate(And, true, 4),
        "4023" => gate(And, true, 3),
        "4049" | "4069" | "40106" => Function::pass(true),
        "4050" => Function::pass(false),
        "4070" => gate(Xor, false, 2),
        "4077" => gate(Xor, true, 2),
        "4071" => gate(Or, false, 2),
        "4072" => gate(Or, false, 4),
        "4075" => gate(Or, false, 3),
        "4073" => gate(And, false, 3),
        "4081" => gate(And, false, 2),
        "4082" => gate(And, false, 4),
        _ => return None,
    })
}

/// The function by a type number in a text
fn by_number(text: &str, is_logic: bool) -> Option<Function> {
    text.to_ascii_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|word| series_74(word).or_else(|| series_4000(word, is_logic)))
}

/// Words of a description that make the part something else than plain gates
const NO_GATE: &str = "comparator configurable counter crystal decoder demultiplexer flip-flop flip-flops latch latches \
    monostable multiplexer multivibrator mux oscillator register selector switch transceiver translator";

/// The function by the words of a description: `Quad 2-input NAND gate`, `Hex Schmitt-trigger inverter`. A plain
/// buffer or inverter counts only for a part that is known to be logic, because other parts have those words too.
fn by_words(text: &str, is_logic: bool) -> Option<Function> {
    let text = text
        .to_lowercase()
        .replace("exclusive or", "exclusive-or")
        .replace("exclusive nor", "exclusive-nor");
    // `AND/OR gate` stays one word, which is no gate
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || "-/".contains(c)))
        .filter(|w| !w.is_empty())
        .collect();
    let has = |wanted: &[&str]| words.iter().any(|w| wanted.contains(w));
    // Of a part that is not known to be logic, `drain and gate protection` is no gate; `2-input AND gate` is
    let inputs = stated_inputs(&words);
    let is_other = NO_GATE.split_whitespace().any(|word| has(&[word]));
    if is_other || !(is_logic || inputs.is_some()) {
        return None;
    }
    let mut joins: Vec<(Join, bool)> = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let after = |by: usize| words.get(at + by).copied().unwrap_or_default();
        let is_gate = ["gate", "gates", "schmitt", "schmitt-trigger"].contains(&after(1));
        // A `high-side and gate driver` is no AND
        let is_driver = after(2).starts_with("driv") || after(2).starts_with("charg");
        if is_gate
            && !is_driver
            && let Some(join) = join_word(word)
            && !joins.contains(&join)
        {
            joins.push(join);
        }
    }
    let is_inverting = has(&["inverter", "inverters", "inverting"]);
    let is_buffer = has(&["buffer", "buffers", "non-inverting"]);
    let function = match joins.as_slice() {
        // `with one inverted input` is another function
        [_] if words.iter().any(|w| w.starts_with("invert")) => return None,
        [(join, inverted)] => Function::new(Op::Join(*join), *inverted, inputs),
        [] if is_logic && has(&["not"]) && has(&["gate", "gates"]) => Function::pass(true),
        [] if is_logic && is_inverting && !has(&["non-inverting"]) => Function::pass(true),
        [] if is_logic && is_buffer && !is_inverting => Function::pass(false),
        _ => return None,
    };
    let is_open_drain = has(&["open-drain", "open-collector"])
        || words
            .windows(2)
            .any(|w| w[0] == "open" && ["drain", "collector"].contains(&w[1]));
    Some(match is_open_drain {
        true => function.open_drain(),
        false => function,
    })
}

/// A gate's name in a description, and whether it inverts
fn join_word(word: &str) -> Option<(Join, bool)> {
    Some(match word.strip_prefix("positive-").unwrap_or(word) {
        "and" => (Join::And, false),
        "nand" => (Join::And, true),
        "or" => (Join::Or, false),
        "nor" => (Join::Or, true),
        "xor" | "ex-or" | "exclusive-or" => (Join::Xor, false),
        "xnor" | "ex-nor" | "exclusive-nor" => (Join::Xor, true),
        _ => return None,
    })
}

/// The number in `2-input`
fn stated_inputs(words: &[&str]) -> Option<usize> {
    let mut numbers = words.iter().filter_map(|w| w.strip_suffix("-input"));
    numbers.find_map(|n| n.parse().ok())
}

/// What one text says about a part
struct Claim {
    /// Where it stands: `its value `74LVC1G08``
    place: String,
    function: Function,
    /// From a description, which may leave out the output stage
    by_words: bool,
}

impl Claim {
    fn agrees(&self, other: &Claim) -> bool {
        let (a, b) = (self.function, other.function);
        let loose = self.by_words || other.by_words;
        a.op == b.op && a.inverted == b.inverted && (loose || a.stage == b.stage)
    }
}

/// The function of a part's gates with what says so
struct Named {
    function: Result<Function, Missing>,
    by_words: bool,
    place: String,
    /// What a reader has to know about it
    note: Option<String>,
}

/// What a part's gates do: its order codes decide, else the value, the symbol and the description together. `None` when
/// nothing names a gate.
fn named(cx: &Circuit, part: PartId, is_logic: bool) -> Option<Named> {
    let name = cx.part_name(part);
    let by_type = |what: &str, text: &str| {
        by_number(text, is_logic).map(|function| Claim {
            place: format!("{what} `{text}`"),
            function,
            by_words: false,
        })
    };
    let codes = mpns(cx.view, part);
    let codes: Vec<Claim> = codes
        .iter()
        .filter_map(|(field, text)| by_type(&format!("its field {field}"), text))
        .collect();
    let symbol = cx.board().part(part).lib_id.rsplit(':').next();
    let mut drawn: Vec<Claim> = [
        ("its value", cx.view.value_text(part)),
        ("its symbol", symbol),
    ]
    .into_iter()
    .filter_map(|(what, text)| by_type(what, text?))
    .collect();
    drawn.extend(described(cx, part, is_logic));

    let has_codes = !codes.is_empty();
    let claims = if has_codes { &codes } else { &drawn };
    let first = claims.first()?;
    let other = claims.iter().find(|c| !c.agrees(first));
    let function = match other {
        None => Ok(first.function),
        Some(other) => Err(Missing::new(format!(
            "{name} is a gate of type {} by {} and of type {} by {}: a field MPN with its order code would decide.",
            first.function.name(),
            first.place,
            other.function.name(),
            other.place
        ))),
    };
    let differs = drawn.iter().find(|c| has_codes && !c.agrees(first));
    let note = differs.map(|c| {
        format!(
            "{name} is taken as {} by {}, but {} says {}.",
            first.function.name(),
            first.place,
            c.place,
            c.function.name()
        )
    });
    Some(Named {
        function,
        by_words: first.by_words,
        place: first.place.clone(),
        note,
    })
}

/// What the description of a part says
fn described(cx: &Circuit, part: PartId, is_logic: bool) -> Option<Claim> {
    let placed = cx.view.field(part, "Description");
    let symbol = cx.board().part(part).symbol;
    let library = symbol.map(|s| cx.board().symbols[s.index()].description.as_str());
    let text = placed.or(library)?;
    Some(Claim {
        place: format!("its description `{text}`"),
        function: by_words(text, is_logic)?,
        by_words: true,
    })
}

/// The letters of a pin's name and the number of its gate: `1A` and `A1` are A of gate 1, `~{2OE}` is OE of gate 2
fn label(name: &str) -> (String, Option<u32>) {
    let plain = plain(name);
    let leading = leading_digits(&plain);
    if !leading.is_empty() {
        return (plain[leading.len()..].to_owned(), leading.parse().ok());
    }
    let letters = plain.trim_end_matches(|c: char| c.is_ascii_digit());
    (letters.to_owned(), plain[letters.len()..].parse().ok())
}

fn plain(name: &str) -> String {
    let kept = name.chars().filter(char::is_ascii_alphanumeric);
    kept.collect::<String>().to_ascii_uppercase()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Input,
    Output,
    /// Supply, ground, not connected inside
    Aside,
}

/// What a pin of a gate is, by its type in the symbol, else by its name
fn role(cx: &Circuit, pin: PinId) -> Option<Role> {
    use EcadPinType as T;
    let aside = [PinUse::Supply, PinUse::Ground, PinUse::NoConnect];
    if cx.pins.what(pin).is_some_and(|what| aside.contains(&what)) {
        return Some(Role::Aside);
    }
    let pin = cx.board().pin(pin);
    match pin.etype.get() {
        Some(T::Input) => return Some(Role::Input),
        Some(T::Output | T::TriState | T::OpenCollector | T::OpenEmitter) => {
            return Some(Role::Output);
        }
        Some(T::PowerIn | T::PowerOut | T::NoConnect | T::Free) => return Some(Role::Aside),
        Some(T::Bidirectional | T::Passive | T::Unspecified) | None => {}
    }
    match label(&pin.name).0.as_str() {
        "A" | "B" | "C" | "D" | "I" | "IN" | "OE" | "EN" => Some(Role::Input),
        "Y" | "Q" | "O" | "OUT" => Some(Role::Output),
        "VCC" | "VDD" | "GND" | "VSS" | "NC" | "DNC" => Some(Role::Aside),
        _ => None,
    }
}

/// The pins of one gate
struct Channel {
    inputs: Vec<PinId>,
    output: PinId,
}

impl Channel {
    /// `None` without exactly one output
    fn of(pins: &[(PinId, Role)]) -> Option<Channel> {
        let with = |role: Role| {
            let of_role = pins.iter().filter(move |(_, r)| *r == role);
            of_role.map(|(pin, _)| *pin).collect::<Vec<PinId>>()
        };
        match with(Role::Output).as_slice() {
            [output] => Some(Channel {
                inputs: with(Role::Input),
                output: *output,
            }),
            _ => None,
        }
    }
}

/// The gates of a part: a unit of the symbol with one output is one gate, a unit with several has their numbers in the
/// pin names
fn channels(cx: &Circuit, part: PartId) -> Result<Vec<Channel>, Missing> {
    let board = cx.board();
    let mut units: BTreeMap<u32, Vec<(PinId, Role)>> = BTreeMap::new();
    for pin in &board.part(part).pins {
        let role = role(cx, *pin).ok_or_else(|| {
            Missing::new(format!(
                "Neither the type nor the name of pin {} says whether it is an input or an output.",
                cx.pin_name(*pin)
            ))
        })?;
        if role != Role::Aside {
            let unit = board.pin(*pin).unit;
            units.entry(unit).or_default().push((*pin, role));
        }
    }
    let mut out = Vec::new();
    for pins in units.values() {
        if let Some(channel) = Channel::of(pins) {
            out.push(channel);
            continue;
        }
        let unclear = || {
            let name = cx.part_name(part);
            Missing::new(format!(
                "The pins of {name} do not say which inputs belong to which output: a unit for each gate or names such as `1A` and `1Y` would."
            ))
        };
        let mut numbered: BTreeMap<u32, Vec<(PinId, Role)>> = BTreeMap::new();
        for (pin, role) in pins {
            let number = label(&board.pin(*pin).name).1.ok_or_else(unclear)?;
            numbered.entry(number).or_default().push((*pin, *role));
        }
        for pins in numbered.values() {
            out.push(Channel::of(pins).ok_or_else(unclear)?);
        }
    }
    Ok(out)
}

/// Which of two pins of a tri-state buffer is the enable. Without a name the pin number says it: 1 in the small
/// packages, 1, 4, 10 and 13 in the quad ones (TI SN74LVC1G125, SCES223U, and SN74LVC125A, SCAS290T).
fn enable_of(cx: &Circuit, pins: [PinId; 2], gates: usize) -> Option<PinId> {
    let is_named = |pin: &PinId| {
        let is_enable = matches!(cx.pins.what(*pin), Some(PinUse::OutputEnable { .. }));
        let letters = label(&cx.board().pin(*pin).name).0;
        is_enable || ["OE", "EN", "G", "E"].contains(&letters.as_str())
    };
    let numbers: &[&str] = match gates {
        1 => &["1"],
        4 => &["1", "4", "10", "13"],
        _ => &[],
    };
    let is_numbered = |pin: &PinId| numbers.contains(&cx.board().pin(*pin).number.as_str());
    let only = |found: Vec<PinId>| match found.as_slice() {
        [pin] => Some(*pin),
        _ => None,
    };
    only(pins.into_iter().filter(is_named).collect())
        .or_else(|| only(pins.into_iter().filter(is_numbered).collect()))
}

/// In0, In1 and In2 of a configurable gate: by name, `A`, `B` and `C` in newer datasheets, or by number, 3, 1 and 6
/// (SCES414Q, SCES416O, SCES417M, table 4-1)
fn select_pins(cx: &Circuit, pins: &[PinId]) -> Option<Vec<PinId>> {
    let slots = [["IN0", "A", "3"], ["IN1", "B", "1"], ["IN2", "C", "6"]];
    (0..3).find_map(|form| {
        let find = |slot: &[&str; 3]| {
            pins.iter().copied().find(|pin| {
                let pin = cx.board().pin(*pin);
                match form {
                    2 => pin.number == slot[form],
                    _ => plain(&pin.name) == slot[form],
                }
            })
        };
        slots.iter().map(find).collect()
    })
}

/// A gate on the board
struct Gate {
    part: PartId,
    /// In the order of the function, an enable last
    inputs: Vec<PinId>,
    output: PinId,
    function: Result<Function, Missing>,
    /// What says the function: `its value `74LVC1G08``
    place: String,
}

/// Fits what a part's gates do to the pins of one
fn fit(cx: &Circuit, part: PartId, named: &Named, channel: Channel, gates: usize) -> Gate {
    let fitted = named.function.clone().and_then(|function| {
        let function = with_stage(cx, function, named.by_words, channel.output);
        ordered(cx, function, named.by_words, &channel.inputs, gates).ok_or_else(|| {
            Missing::new(format!(
                "{} is of type {} by {}, which does not fit the {} input pins that its symbol has for {}.",
                cx.part_name(part),
                function.name(),
                named.place,
                channel.inputs.len(),
                cx.pin_name(channel.output)
            ))
        })
    });
    let (function, inputs) = match fitted {
        Ok((function, inputs)) => (Ok(function), inputs),
        Err(missing) => (Err(missing), channel.inputs),
    };
    Gate {
        part,
        inputs,
        output: channel.output,
        function: function.and_then(|f| supplied(cx, part).map(|()| f)),
        place: named.place.clone(),
    }
}

/// A description may leave out that the output is open drain: then the pin says it
fn with_stage(cx: &Circuit, function: Function, by_words: bool, output: PinId) -> Function {
    let is_open_drain = cx.pins.drive(output) == Some(Drive::OpenDrain)
        || cx.board().pin(output).etype.get() == Some(&EcadPinType::OpenCollector);
    match by_words && is_open_drain {
        true => function.open_drain(),
        false => function,
    }
}

/// The inputs in the order of the function; `None` when they do not fit it
fn ordered(
    cx: &Circuit,
    function: Function,
    by_words: bool,
    inputs: &[PinId],
    gates: usize,
) -> Option<(Function, Vec<PinId>)> {
    let is_enabled = matches!(function.stage, Stage::Enabled { .. });
    match (function.op, inputs) {
        (Op::Pass, [_]) if !is_enabled => Some((function, inputs.to_vec())),
        (Op::Pass, [a, b]) if is_enabled || by_words => {
            let enable = enable_of(cx, [*a, *b], gates)?;
            let data = if enable == *a { *b } else { *a };
            let stage = match (is_enabled, cx.pins.what(enable)) {
                (true, _) => function.stage,
                (false, Some(PinUse::OutputEnable { active_low })) => Stage::Enabled { active_low },
                (false, _) => return None,
            };
            Some((function.staged(stage), vec![data, enable]))
        }
        (Op::Join(_), [_, _, ..]) if function.inputs.is_none_or(|n| n == inputs.len()) => {
            Some((function, inputs.to_vec()))
        }
        (Op::Select { .. }, [_, _, _]) => Some((function, select_pins(cx, inputs)?)),
        _ => None,
    }
}

/// Whether a part has its supply in the power state looked at
fn supplied(cx: &Circuit, part: PartId) -> Result<(), Missing> {
    let Some(state) = cx.state else {
        return Ok(());
    };
    let pins = cx.board().part(part).pins.iter();
    let mut supplies = pins
        .filter(|pin| cx.pins.what(**pin) == Some(PinUse::Supply))
        .filter_map(|pin| cx.board().pin(*pin).net);
    match supplies.any(|net| state.is_off(net)) {
        true => Err(Missing::new(format!(
            "{} has no supply in the power state `{}`.",
            cx.part_name(part),
            state.name
        ))),
        false => Ok(()),
    }
}

/// The net of a pin that is not left open
fn net_of(cx: &Circuit, pin: PinId) -> Option<NetId> {
    let net = cx.board().pin(pin).net?;
    (cx.board().net(net).kind != NetKind::Unconnected).then_some(net)
}

/// Every gate of the board whose output goes somewhere, with what holds for the whole answer
fn gates(cx: &Circuit) -> (Vec<Gate>, Vec<String>) {
    let (mut found, mut notes, mut others) = (Vec::new(), Vec::new(), Vec::new());
    for part in cx.view.fitted_components() {
        let class = cx.classes.get(part);
        let is_logic = matches!(class, PartClass::Logic { .. });
        if !(is_logic || class.is_ic() || class == PartClass::Unknown) {
            continue;
        }
        let Some(named) = named(cx, part, is_logic) else {
            if is_logic {
                others.push(cx.part_name(part));
            }
            continue;
        };
        match channels(cx, part) {
            Ok(channels) => {
                let count = channels.len();
                let used = channels
                    .into_iter()
                    .filter(|c| net_of(cx, c.output).is_some());
                let before = found.len();
                found.extend(used.map(|c| fit(cx, part, &named, c, count)));
                notes.extend(named.note.filter(|_| found.len() > before));
            }
            Err(missing) => notes.push(format!(
                "{} has no truth table. {missing}",
                cx.part_name(part)
            )),
        }
    }
    if !others.is_empty() {
        notes.push(format!(
            "No truth table for {}: only gates, buffers and inverters have one, by the type number in the MPN, the value or the symbol, or by the description.",
            others.join(", ")
        ));
    }
    (found, notes)
}

// How the nets connect them

/// A two-pin part from one net to another that a signal passes
struct Series {
    part: PartId,
    far: NetId,
    ohms: Option<f64>,
}

fn series(cx: &Circuit, net: NetId) -> Vec<Series> {
    let board = cx.board();
    let mut out = Vec::new();
    for pin in net_pins(board, net) {
        let part = board.pin(pin).part;
        if !is_series(cx.view, cx.classes, part) {
            continue;
        }
        let ohms = match cx.classes.get(part).is_dc_tie() {
            true => Some(0.0),
            false => cx.values.get(part).value,
        };
        let ends = board.part(part).pins.iter().filter(|p| **p != pin);
        let far = ends
            .filter_map(|p| board.pin(*p).net)
            .find(|far| *far != net);
        out.extend(far.map(|far| Series { part, far, ohms }));
    }
    out
}

/// Nets that 0 Ω links, beads and jumpers make one
struct Tied {
    nets: BTreeSet<NetId>,
    parts: BTreeSet<PartId>,
    /// The rails and grounds they are tied to
    power: BTreeSet<NetId>,
}

impl Tied {
    fn of(cx: &Circuit, net: NetId) -> Tied {
        let mut tied = Tied {
            nets: BTreeSet::from([net]),
            parts: BTreeSet::new(),
            power: BTreeSet::new(),
        };
        if cx.power.is_power_net(net) {
            tied.power.insert(net);
            return tied;
        }
        let mut open = vec![net];
        while let Some(at) = open.pop() {
            for link in series(cx, at) {
                if link.ohms != Some(0.0) {
                    continue;
                }
                tied.parts.insert(link.part);
                if cx.power.is_power_net(link.far) {
                    tied.power.insert(link.far);
                } else if tied.nets.insert(link.far) {
                    open.push(link.far);
                }
            }
        }
        tied
    }

    /// The net that stands for all of them in [`Wiring`]
    fn root(&self) -> NetId {
        *self.nets.first().expect("a net is tied to itself")
    }
}

/// What gives a net its level
enum Source {
    /// The gates by their place in [`Wiring::gates`]
    Gates(Vec<usize>),
    /// Always the same, with the reason as a sentence
    Fixed(Level, String),
    /// Another net through a resistor
    Through(PartId, NetId),
    /// Something else on the board or outside: an input of the truth table
    Free,
}

struct Node {
    tied: Tied,
    /// The name a person gave, where there is one
    name: NetId,
    source: Source,
    /// The level with every output on it open
    rest: Level,
    /// The resistors that make `rest`, or the fixed level
    pulls: BTreeSet<PartId>,
    /// Whether something other than the gates is on it
    is_used: bool,
    notes: Vec<String>,
}

/// The gates and the nets on their pins, by [`Tied::root`]
struct Wiring<'a> {
    cx: &'a Circuit<'a>,
    gates: Vec<Gate>,
    /// The gates' pins that are not open
    pins: BTreeMap<PinId, NetId>,
    nodes: BTreeMap<NetId, Node>,
}

impl<'a> Wiring<'a> {
    fn of(cx: &'a Circuit<'a>, gates: Vec<Gate>) -> Wiring<'a> {
        let mut wiring = Wiring {
            cx,
            gates,
            pins: BTreeMap::new(),
            nodes: BTreeMap::new(),
        };
        let mut drivers: BTreeMap<NetId, Vec<usize>> = BTreeMap::new();
        for (at, gate) in wiring.gates.iter().enumerate() {
            for pin in gate.inputs.iter().chain([&gate.output]) {
                if let Some(net) = net_of(cx, *pin) {
                    wiring.pins.insert(*pin, Tied::of(cx, net).root());
                }
            }
            if let Some(root) = wiring.pins.get(&gate.output) {
                drivers.entry(*root).or_default().push(at);
            }
        }
        let mut open: Vec<NetId> = wiring.pins.values().copied().collect();
        while let Some(root) = open.pop() {
            if wiring.nodes.contains_key(&root) {
                continue;
            }
            let node = wiring.node(root, &drivers);
            if let Source::Through(_, far) = node.source {
                open.push(far);
            }
            wiring.nodes.insert(root, node);
        }
        wiring.cut_rings();
        wiring
    }

    /// Two nets with nothing but a resistor between them would each take the other's level: one becomes an input
    fn cut_rings(&mut self) {
        let roots: Vec<NetId> = self.nodes.keys().copied().collect();
        for root in roots {
            let mut seen = BTreeSet::new();
            let mut at = root;
            while let Source::Through(_, far) = self.nodes[&at].source {
                if !seen.insert(at) {
                    break;
                }
                at = far;
            }
            if at == root
                && !seen.is_empty()
                && let Some(node) = self.nodes.get_mut(&root)
            {
                node.source = Source::Free;
            }
        }
    }

    fn node(&self, root: NetId, drivers: &BTreeMap<NetId, Vec<usize>>) -> Node {
        let cx = self.cx;
        let tied = Tied::of(cx, root);
        let is_named = |net: &&NetId| cx.board().net(**net).kind == NetKind::Named;
        let name = tied.nets.iter().find(is_named).copied().unwrap_or(root);
        let (rest, pulls) = self.rest(&tied);
        let others = self.others(&tied);
        let mut node = Node {
            name,
            source: Source::Free,
            rest,
            pulls,
            is_used: !others.is_empty(),
            notes: Vec::new(),
            tied,
        };
        if let Some(fixed) = self.by_power(&node.tied, drivers.contains_key(&root)) {
            node.source = fixed;
            node.pulls.clear();
            return node;
        }
        let givers: Vec<PinId> = others
            .iter()
            .copied()
            .filter(|p| !self.only_reads(*p))
            .collect();
        if let Some(gates) = drivers.get(&root) {
            node.source = Source::Gates(gates.clone());
            let rivals = givers.iter().filter(|p| self.is_output(**p));
            node.notes.extend(rivals.map(|pin| {
                format!(
                    "{} drives {} too. The table counts only the gates.",
                    cx.pin_name(*pin),
                    cx.net_name(name)
                )
            }));
            return node;
        }
        self.without_gate(root, &mut node, &givers, drivers);
        node
    }

    /// A net tied to a rail or a ground
    fn by_power(&self, tied: &Tied, is_driven: bool) -> Option<Source> {
        let cx = self.cx;
        let name = cx.net_name(tied.root());
        let first = *tied.power.first()?;
        let rail = cx.net_name(first);
        let grounds = tied
            .power
            .iter()
            .filter(|n| cx.power.is_ground(**n))
            .count();
        let (level, why) = if grounds > 0 && grounds < tied.power.len() {
            let why = format!("{name} is tied to a rail and to a ground.");
            (Level::Unknown, why)
        } else if grounds > 0 {
            (
                Level::Low,
                format!("{name} is always 0: it is on the ground {rail}."),
            )
        } else if is_driven {
            // A gate may feed what counts as a rail
            return None;
        } else if let Some(state) = cx.state.filter(|state| state.is_off(first)) {
            let state = &state.name;
            (
                Level::Unknown,
                format!("{rail} has no supply in the power state `{state}`."),
            )
        } else {
            (
                Level::High,
                format!("{name} is always 1: it is on the rail {rail}."),
            )
        };
        Some(Source::Fixed(level, why))
    }

    /// The source of a net that no gate drives itself: a resistor from another net, a pull with nothing against it, or
    /// something outside the gates
    fn without_gate(
        &self,
        root: NetId,
        node: &mut Node,
        givers: &[PinId],
        drivers: &BTreeMap<NetId, Vec<usize>>,
    ) {
        let cx = self.cx;
        let name = cx.net_name(node.name);
        let is_driven = givers.iter().any(|pin| {
            let part = cx.board().pin(*pin).part;
            self.is_output(*pin) || cx.classes.get(part).is_connector()
        });
        if is_driven {
            return;
        }
        match self.feeder(&node.tied) {
            Feeder::One(part, far) => {
                let feeders = drivers.get(&far);
                // A resistor from a gate's output back to its own input, as for hysteresis, is not what drives a net
                // that something else drives
                let is_own = feeders.into_iter().flatten().any(|gate| {
                    let inputs = &self.gates[*gate].inputs;
                    inputs.iter().any(|pin| self.pins.get(pin) == Some(&root))
                });
                if givers.is_empty() || (feeders.is_some() && !is_own) {
                    node.source = Source::Through(part, far);
                    return;
                }
            }
            Feeder::Mixed(parts) => {
                node.notes.push(format!(
                    "{} together set the level of {name}, so it counts as an input.",
                    parts.join(" and ")
                ));
                return;
            }
            Feeder::None => {}
        }
        if !givers.is_empty() {
            return;
        }
        let pulls: Vec<&str> = node.pulls.iter().map(|p| cx.part_name(*p)).collect();
        let pulls = pulls.join(", ");
        let why = |bit: u8| match pulls.is_empty() {
            true => format!("{name} is always {bit}: only a pull inside a part is on it."),
            false => format!("{name} is always {bit}: nothing but {pulls} sets it."),
        };
        match node.rest {
            Level::High => node.source = Source::Fixed(Level::High, why(1)),
            Level::Low => node.source = Source::Fixed(Level::Low, why(0)),
            Level::Unknown => node.source = Source::Fixed(Level::Unknown, self.both_ways(node)),
            Level::Open | Level::Clash => {
                node.notes.push(format!(
                    "Nothing on the board drives {name}, so it counts as an input."
                ));
            }
        }
    }

    fn both_ways(&self, node: &Node) -> String {
        let parts: Vec<&str> = node.pulls.iter().map(|p| self.cx.part_name(*p)).collect();
        format!(
            "No single level holds {} while nothing drives it: {} pull it.",
            self.cx.net_name(node.name),
            parts.join(" and ")
        )
    }

    /// The net that feeds these through a resistor
    fn feeder(&self, tied: &Tied) -> Feeder<'a> {
        let cx = self.cx;
        let mut far: BTreeMap<NetId, (f64, PartId)> = BTreeMap::new();
        for link in tied.nets.iter().flat_map(|net| series(cx, *net)) {
            if link.ohms == Some(0.0) || cx.power.is_power_net(link.far) {
                continue;
            }
            let end = Tied::of(cx, link.far);
            // A resistor to a tied rail is a pull, and one between two of these nets carries nothing
            if !end.power.is_empty() || tied.nets.contains(&link.far) {
                continue;
            }
            let ohms = link.ohms.unwrap_or(f64::INFINITY);
            let least = far.entry(end.root()).or_insert((ohms, link.part));
            if ohms < least.0 {
                *least = (ohms, link.part);
            }
        }
        let mut far: Vec<(f64, PartId, NetId)> =
            far.into_iter().map(|(net, (r, p))| (r, p, net)).collect();
        far.sort_by(|a, b| a.0.total_cmp(&b.0));
        match far.as_slice() {
            [] => Feeder::None,
            [(_, part, net)] => Feeder::One(*part, *net),
            [(least, part, net), (next, ..), ..]
                if least.is_finite() && least * DOMINANT_RATIO <= *next =>
            {
                Feeder::One(*part, *net)
            }
            several => Feeder::Mixed(several.iter().map(|(_, p, _)| cx.part_name(*p)).collect()),
        }
    }

    /// The level with every output on the nets open, and the resistors that make it
    fn rest(&self, tied: &Tied) -> (Level, BTreeSet<PartId>) {
        let cx = self.cx;
        let (mut is_up, mut is_down, mut is_switched) = (false, false, false);
        let mut parts = BTreeSet::new();
        for net in &tied.nets {
            let found = pulls(cx.view, cx.classes, cx.values, cx.power, cx.feeds, *net);
            is_up |= !found.up.is_empty();
            is_down |= !found.down.is_empty();
            is_switched |= !found.switched.is_empty();
            parts.extend(found.parts());
        }
        if parts.is_empty() {
            let pins = tied.nets.iter().flat_map(|net| net_pins(cx.board(), *net));
            for pull in pins.filter_map(|pin| cx.pins.get(pin)?.pull.as_ref()) {
                is_up |= pull.value.side == PullSide::Up;
                is_down |= pull.value.side == PullSide::Down;
            }
        }
        let level = match (is_up, is_down, is_switched) {
            (true, false, _) => Level::High,
            (false, true, false) => Level::Low,
            (false, false, false) => Level::Open,
            _ => Level::Unknown,
        };
        (level, parts)
    }

    /// The pins on the nets that are neither of the gates nor of a part that only passes, loads or clamps a signal
    fn others(&self, tied: &Tied) -> Vec<PinId> {
        let cx = self.cx;
        let gates: BTreeSet<PinId> = self.gate_pins().collect();
        let is_other = |pin: &PinId| {
            let part = cx.board().pin(*pin).part;
            let class = cx.classes.get(part);
            let is_quiet = class.is_resistor()
                || class.is_capacitor()
                || class.is_dc_tie()
                || class.is_mechanical()
                || matches!(
                    class,
                    PartClass::TestPoint
                        | PartClass::Diode {
                            kind: Some(DiodeKind::Tvs { .. })
                        }
                );
            cx.view.fitted(part) && !is_quiet && !gates.contains(pin)
        };
        let pins = tied.nets.iter().flat_map(|net| net_pins(cx.board(), *net));
        pins.filter(is_other).collect()
    }

    fn gate_pins(&self) -> impl Iterator<Item = PinId> + '_ {
        let pins = |gate: &Gate| [gate.inputs.clone(), vec![gate.output]].concat();
        self.gates.iter().flat_map(pins)
    }

    fn only_reads(&self, pin: PinId) -> bool {
        self.cx.pins.drive(pin) == Some(Drive::Input)
            || matches!(
                self.cx.board().pin(pin).etype.get(),
                Some(EcadPinType::Input | EcadPinType::PowerIn | EcadPinType::NoConnect)
            )
    }

    fn is_output(&self, pin: PinId) -> bool {
        use EcadPinType as T;
        matches!(
            self.cx.pins.drive(pin),
            Some(Drive::PushPull | Drive::OpenDrain | Drive::OpenSource | Drive::Tristate)
        ) || matches!(
            self.cx.board().pin(pin).etype.get(),
            Some(T::Output | T::TriState | T::OpenCollector | T::OpenEmitter)
        )
    }

    /// The net that sets the level of an input pin, behind the resistors in front of it; `None` for an open pin
    fn read(&self, pin: PinId) -> Option<NetId> {
        let mut at = *self.pins.get(&pin)?;
        while let Source::Through(_, far) = self.nodes[&at].source {
            at = far;
        }
        Some(at)
    }

    /// The gates that drive a net itself
    fn drivers(&self, root: NetId) -> &[usize] {
        match &self.nodes[&root].source {
            Source::Gates(gates) => gates,
            _ => &[],
        }
    }

    /// The gates that drive the inputs of one
    fn before(&self, gate: usize) -> BTreeSet<usize> {
        let nets = self.gates[gate].inputs.iter().filter_map(|p| self.read(*p));
        nets.flat_map(|net| self.drivers(net).to_vec()).collect()
    }

    /// The gates and all that come before them
    fn cone(&self, gates: impl IntoIterator<Item = usize>) -> BTreeSet<usize> {
        let mut open: Vec<usize> = gates.into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(gate) = open.pop() {
            if seen.insert(gate) {
                open.extend(self.before(gate));
            }
        }
        seen
    }

    /// The gates in groups that share no signal but their inputs
    fn groups(&self) -> Vec<Vec<usize>> {
        let mut group: Vec<usize> = (0..self.gates.len()).collect();
        let mut merge = |a: usize, b: usize| {
            let (from, to) = (group[a].max(group[b]), group[a].min(group[b]));
            for of in &mut group {
                if *of == from {
                    *of = to;
                }
            }
        };
        for gate in 0..self.gates.len() {
            for before in self.before(gate) {
                merge(gate, before);
            }
        }
        for node in self.nodes.values() {
            if let Source::Gates(gates) = &node.source {
                for pair in gates.windows(2) {
                    merge(pair[0], pair[1]);
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (gate, of) in group.iter().enumerate() {
            groups.entry(*of).or_default().push(gate);
        }
        groups.into_values().collect()
    }
}

enum Feeder<'a> {
    None,
    One(PartId, NetId),
    /// Several resistors, none of which decides, by their names
    Mixed(Vec<&'a str>),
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
        let mut known: BTreeMap<NetId, Formula> = BTreeMap::new();
        // The nets inside come first in `driven`, but only the order of the gates has every net after what it needs
        for gate in &self.gates {
            let net = self.wiring.pins[&self.wiring.gates[*gate].output];
            let drivers = self.wiring.drivers(net);
            let is_last = self.gates.iter().rev().find(|g| drivers.contains(g)) == Some(gate);
            if is_last {
                let formula = self.formula(net, &known);
                known.insert(net, formula.unwrap_or_else(Formula::missing));
            }
        }
        known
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
        let floats = || {
            Missing::new(format!(
                "{} floats while no output drives it.",
                self.name(net)
            ))
        };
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
                    logic: Err(floats()),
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
                logic: Err(floats()),
            },
            (on, _) => {
                let level = match &expr {
                    Expr::Const(bit) => u8::from(*bit).to_string(),
                    expr => expr.show(),
                };
                Formula {
                    text: Ok(format!("{level} when {}, else Z", on.show())),
                    logic: Err(floats()),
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
        entry.figures = self.figures();
        entry.notes = self.notes();
        if self.inputs.len() <= INPUTS_MAX {
            entry.tables.push(self.truth_table());
        } else {
            entry.notes.push(format!(
                "The circuit has {} inputs. A truth table is made for up to {INPUTS_MAX}; the formulas say the same.",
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

    fn figures(&self) -> Vec<Figure> {
        let formulas = self.formulas();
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
        let count = self.inputs.len();
        for row in 0..1_usize << count {
            // The first input changes the slowest, as in a datasheet
            let given: Vec<Level> = (0..count)
                .map(|at| Level::of(Some((row >> (count - 1 - at)) & 1 == 1)))
                .collect();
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
