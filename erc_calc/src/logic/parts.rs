//! Which gates the board has: what the type number or the description of a part says that it does, and which of its
//! pins belong to one gate.

use super::{Function, Join, Op, Pick, Stage};
use crate::circuit::Circuit;
use crate::reading::Missing;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{EcadPinType, NetId, NetKind, PartClass, PartId, PinId};
use erc_parts::mpn::mpns;
use std::collections::BTreeMap;

/// The longest maker prefix in front of a 74-series type number: `NLV74HC00`
const MAKER_LETTERS_MAX: usize = 3;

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
    // One to three gates in a small package: `1G08`, `2GU04`, `1T08`, and with TTL levels `1GT08`
    let (size, number) = match number.as_bytes() {
        [b'1'..=b'3', b'G' | b'T', ..] => {
            (&number[1..2], number[2..].trim_start_matches(['U', 'T']))
        }
        _ => ("", number),
    };
    function_74(leading_digits(number), size)
}

fn leading_digits(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_ascii_digit());
    &text[..end.unwrap_or(text.len())]
}

/// The function by the number in the 74 series: TI, Logic Guide, SDYU001AD, appendix D, and for 132 the SN74HC132
/// datasheet. `size` is `G` or `T` for the small packages, where 16 (Nexperia 74LVC1G16, table 4) and 17 are
/// other functions than in `SN7416` and `SN7417`.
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
        ("05" | "06", _) => Function::pass(true).open_drain(),
        ("08" | "7001", _) => gate(And, false, 2),
        ("09", _) => gate(And, false, 2).open_drain(),
        ("11", _) => gate(And, false, 3),
        ("21", _) => gate(And, false, 4),
        ("32" | "7032", _) => gate(Or, false, 2),
        ("86", _) => gate(Xor, false, 2),
        // Three inputs only in the small package: `74LS386` is a quad gate with two
        ("386", "G") => gate(Xor, false, 3),
        ("386", _) => gate(Xor, false, 2),
        ("7266", _) => gate(Xor, true, 2),
        ("266", _) => gate(Xor, true, 2).open_drain(),
        ("34", _) | ("16" | "17", "G") | ("17", "T") => Function::pass(false),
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
pub(super) struct Gate {
    pub(super) part: PartId,
    /// In the order of the function, an enable last
    pub(super) inputs: Vec<PinId>,
    pub(super) output: PinId,
    pub(super) function: Result<Function, Missing>,
    /// What says the function: `its value `74LVC1G08``
    pub(super) place: String,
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
pub(super) fn net_of(cx: &Circuit, pin: PinId) -> Option<NetId> {
    let net = cx.board().pin(pin).net?;
    (cx.board().net(net).kind != NetKind::Unconnected).then_some(net)
}

/// Every gate of the board whose output goes somewhere, with what holds for the whole answer
pub(super) fn gates(cx: &Circuit) -> (Vec<Gate>, Vec<String>) {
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
