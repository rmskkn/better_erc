//! Channels of parts that pass or repeat a signal: mechanical switches and buttons, analog switches and muxes,
//! translators and bus buffers, isolators.

use super::Element;
use super::reader::{
    Channel, NOT_CONNECTED, Reader, Term, affixes, by_tag, is_channel_tag, stem, two_ends,
};
use erc_model::EcadPinType;
use erc_model::class::{SwitchKind, TranslatorClass};
use std::collections::{BTreeMap, BTreeSet};

type Pair<'t> = (&'t Term, &'t Term);

/// Pins with the channel their name states
type Tagged<'t> = Vec<(String, &'t Term)>;

fn as_channels(element: Element, pairs: Vec<Pair>) -> Vec<Channel> {
    pairs
        .into_iter()
        .map(|(a, b)| (element, a.id, b.id))
        .collect()
}

/// The contacts of a mechanical switch or button, and the LED an illuminated one has. A part with a pin that drives,
/// listens or takes a supply is a switch IC, not a contact.
pub(super) fn mechanical(r: &Reader, kind: Option<SwitchKind>) -> Vec<Channel> {
    use EcadPinType as T;
    let passive = r.terms.iter().all(|t| {
        !matches!(
            t.etype,
            Some(
                T::Input
                    | T::Output
                    | T::TriState
                    | T::PowerIn
                    | T::PowerOut
                    | T::OpenCollector
                    | T::OpenEmitter
            )
        )
    });
    if !passive {
        return Vec::new();
    }
    let named = |name: &str| r.terms.iter().find(|t| t.name == name);
    let led = named("A").zip(named("K"));
    let contacts: Vec<&Term> = r
        .terms
        .iter()
        .filter(|t| led.is_none_or(|(a, k)| t.id != a.id && t.id != k.id))
        .collect();
    let mut out = as_channels(
        Element::Switch,
        contact_pairs(r, &contacts, kind).unwrap_or_default(),
    );
    out.extend(led.map(|(a, k)| (Element::Diode, a.id, k.id)));
    out
}

fn contact_pairs<'r>(
    r: &'r Reader,
    contacts: &[&'r Term],
    kind: Option<SwitchKind>,
) -> Option<Vec<Pair<'r>>> {
    if let Some(ends) = two_ends(contacts) {
        return Some(vec![ends]);
    }
    if r.says(&["encoder"]) {
        return encoder(contacts);
    }
    let throws = common_and_throws(contacts);
    if throws.is_some() {
        return throws;
    }
    if r.symbol.starts_with("SW_DIP_x") {
        return dip(contacts);
    }
    if let Some(poles) = double_throws(r, contacts) {
        return Some(poles);
    }
    joined_contacts(r, contacts).or_else(|| two_net_button(contacts, kind))
}

/// A rotary encoder: A and B each close to C, its button joins S1 and S2
fn encoder<'t>(contacts: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let named = |name: &str| contacts.iter().copied().find(|t| t.name == name);
    let common = named("C")?;
    let mut out = vec![(named("A")?, common), (named("B")?, common)];
    out.extend(named("S1").zip(named("S2")));
    Some(out)
}

/// KiCad's DIP switches (`SW_DIP_x04`): numbered as a DIP package, each switch across it
fn dip<'t>(contacts: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let count = contacts.len();
    let numbered = |n: usize| {
        let number = n.to_string();
        contacts.iter().copied().find(|t| t.number == number)
    };
    if !count.is_multiple_of(2) {
        return None;
    }
    (1..=count / 2)
        .map(|n| Some((numbered(n)?, numbered(count + 1 - n)?)))
        .collect()
}

/// Double-throw switches, one or two poles: three pins in turn, the common one in the middle, as KiCad's `SW_SPDT`
/// and the slide switches of the makers number them
fn double_throws<'t>(r: &Reader, contacts: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    if !r.says(&["spdt", "dpdt", "double throw"]) {
        return None;
    }
    let mut by_number: BTreeMap<u32, &'t Term> = BTreeMap::new();
    for t in contacts {
        if by_number.insert(t.number.parse().ok()?, *t).is_some() {
            return None;
        }
    }
    let count = by_number.len();
    let in_turn = by_number.keys().copied().eq(1..=u32::try_from(count).ok()?);
    if !in_turn || !matches!(count, 3 | 6) {
        return None;
    }
    let pins: Vec<&Term> = by_number.into_values().collect();
    let throw_named = |t: &Term| t.name.starts_with("NO") || t.name.starts_with("NC");
    let mut out = Vec::new();
    for pole in pins.as_chunks::<3>().0 {
        let [first, common, last] = *pole;
        if common.unit != first.unit || common.unit != last.unit || throw_named(common) {
            return None;
        }
        out.push((common, first));
        out.push((common, last));
    }
    Some(out)
}

/// A button whose symbol states which pins it joins inside: one contact between the two groups
fn joined_contacts<'t>(r: &Reader, contacts: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let [one, other] = &r.view.board.part(r.part).ties[..] else {
        return None;
    };
    let in_group = |group: &[String]| contacts.iter().copied().find(|t| group.contains(&t.number));
    contacts
        .iter()
        .all(|t| one.contains(&t.number) || other.contains(&t.number))
        .then(|| Some(vec![(in_group(one)?, in_group(other)?)]))
        .flatten()
}

/// A button of more than two pins wired to two nets: whichever pins it joins inside, its contact is between the two
fn two_net_button<'t>(contacts: &[&'t Term], kind: Option<SwitchKind>) -> Option<Vec<Pair<'t>>> {
    let nets: BTreeSet<_> = contacts.iter().map(|t| t.net).collect();
    if kind != Some(SwitchKind::Momentary) || nets.len() != 2 || nets.contains(&None) {
        return None;
    }
    let first = *contacts.first()?;
    let second = contacts.iter().copied().find(|t| t.net != first.net)?;
    Some(vec![(first, second)])
}

/// The channel of a pin named by one of `words` with a number or letter behind it or a number before it (`COM`,
/// `COM1`, `1COM`, `NO1A`)
fn tag_of(name: &str, words: &[&str]) -> Option<String> {
    let name = name.replace('_', "");
    words.iter().find_map(|word| {
        let behind = name.strip_prefix(*word).filter(|tag| is_channel_tag(tag));
        let before = name
            .strip_suffix(*word)
            .filter(|tag| tag.chars().all(|c| c.is_ascii_digit()));
        behind.or(before).map(str::to_owned)
    })
}

fn tagged<'t>(terms: &[&'t Term], tag: impl Fn(&str) -> Option<String>) -> Tagged<'t> {
    terms
        .iter()
        .filter_map(|t| Some((tag(&t.name)?, *t)))
        .collect()
}

/// `COM` to each `NO` and `NC`; several switches by their number (`COM1` to `NO1` and `NC1`). Without a `NO` pin, `NC`
/// may as well mean not connected.
fn common_and_throws<'t>(terms: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let commons = tagged(terms, |n| tag_of(n, &["COM", "COMMON"]));
    if tagged(terms, |n| tag_of(n, &["NO"])).is_empty() {
        return None;
    }
    let throws = tagged(terms, |n| tag_of(n, &["NO", "NC"]));
    fan_out(&commons, &throws)
}

/// Each throw with its common pin: the only one there is, the one of the same number or letter, or for `S1A` the one
/// of either half (`D1`, `DA`). `None` when a throw fits none or several, or a common pin gets none.
fn fan_out<'t>(commons: &Tagged<'t>, throws: &Tagged<'t>) -> Option<Vec<Pair<'t>>> {
    if commons.is_empty() || throws.is_empty() {
        return None;
    }
    let fits = |common: &str, throw: &str| {
        let digits = throw.trim_end_matches(|c: char| c.is_ascii_uppercase());
        common == throw
            || (!common.is_empty()
                && digits.len() < throw.len()
                && (common == digits || common == &throw[digits.len()..]))
    };
    let mut out = Vec::new();
    for (throw, term) in throws {
        let mut own = commons
            .iter()
            .filter(|(common, _)| commons.len() == 1 || fits(common, throw));
        let (_, common) = own.next()?;
        if own.next().is_some() {
            return None;
        }
        out.push((*common, *term));
    }
    let used = |common: &Term| out.iter().any(|(c, _)| c.id == common.id);
    commons.iter().all(|(_, c)| used(c)).then_some(out)
}

/// The channels of an analog switch or multiplexer
pub(super) fn analog(r: &Reader) -> Vec<Channel> {
    let all: Vec<&Term> = r.terms.iter().collect();
    // Some symbols type the contacts as supplies, so names that can be nothing else are read whatever the type
    let by_name = common_and_throws(&all);
    let signals: Vec<&Term> = all
        .into_iter()
        .filter(|t| {
            !matches!(
                t.etype,
                Some(
                    EcadPinType::Input
                        | EcadPinType::Output
                        | EcadPinType::OpenCollector
                        | EcadPinType::PowerIn
                        | EcadPinType::PowerOut
                )
            ) && !t.is(NOT_CONNECTED)
        })
        .collect();
    let pairs = by_name
        .or_else(|| usb_mux(&signals))
        .or_else(|| sources_and_drains(&signals))
        .or_else(|| lettered_mux(&signals))
        .or_else(|| sides(&signals));
    as_channels(Element::PassGate, pairs.unwrap_or_default())
}

/// The contacts of an IC of no stated class whose pins are a switch's: `COM` with `NO`
pub(super) fn named_contacts(r: &Reader) -> Vec<Channel> {
    let all: Vec<&Term> = r.terms.iter().collect();
    as_channels(
        Element::PassGate,
        common_and_throws(&all).unwrap_or_default(),
    )
}

/// A USB data mux: `D+` to each `1D+`, `D2+`, `HSD1+`, and `D-` alike
fn usb_mux<'t>(terms: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let half = |name: &str, ends: &[&str]| {
        let name = name.strip_prefix("HS").unwrap_or(name);
        let port: String = name.chars().filter(char::is_ascii_digit).collect();
        let rest: String = name.chars().filter(|c| !c.is_ascii_digit()).collect();
        (port.len() <= 1 && ends.contains(&rest.as_str())).then_some(port)
    };
    let mut out = Vec::new();
    for ends in [&["D+", "DP"][..], &["D-", "DM", "DN"][..]] {
        let (commons, ports): (Tagged, Tagged) = tagged(terms, |n| half(n, ends))
            .into_iter()
            .partition(|(port, _)| port.is_empty());
        let [(_, common)] = commons[..] else {
            return None;
        };
        if ports.is_empty() {
            return None;
        }
        out.extend(ports.into_iter().map(|(_, port)| (common, port)));
    }
    Some(out)
}

/// Drain and source names: `D1` with `S1`, `D` with `S1` to `S8`, `D1` with `S1A` and `S1B`, `DA` with `S1A` to `S4A`
fn sources_and_drains<'t>(terms: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let prefixed = |letter: char| {
        move |name: &str| {
            let tag = name.strip_prefix(letter)?;
            // `S1`, `S1A`, `DA`, `SA1`
            (is_channel_tag(tag) || is_channel_tag(stem(tag))).then(|| tag.to_owned())
        }
    };
    fan_out(&tagged(terms, prefixed('D')), &tagged(terms, prefixed('S')))
}

/// Muxes of the 4000 series: `COM` with `I0` to `I15`, `X` with `X0` to `X7`, `Z` with `Y0` to `Y7` (`1Z` with `1Y0`),
/// and switches `1Y` with `1Z`
fn lettered_mux<'t>(terms: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let mut commons: Vec<(&str, &str, &'t Term)> = Vec::new();
    let mut inputs: Vec<(&str, &str, &'t Term)> = Vec::new();
    for t in terms {
        let (before, letter, after) = affixes(&t.name);
        match (letter, after) {
            ("COM" | "X" | "Y" | "Z", "") => commons.push((before, letter, *t)),
            ("I" | "X" | "Y" | "Z" | "CH", _) if !after.is_empty() => {
                inputs.push((before, letter, *t));
            }
            _ => {}
        }
    }
    if inputs.is_empty() {
        let of = |wanted: &str| -> Tagged<'t> {
            commons
                .iter()
                .filter(|(_, letter, _)| *letter == wanted)
                .map(|(before, _, t)| ((*before).to_owned(), *t))
                .collect()
        };
        return by_tag(&of("Y"), &of("Z"));
    }
    let own_letter = |common: &str, input: &str| match common {
        "COM" => true,
        // `Z` is the common pin of the `Y` inputs where no input is a `Z`
        "Z" => input == "Z" || (input == "Y" && !inputs.iter().any(|(_, l, _)| *l == "Z")),
        _ => common == input,
    };
    let families: BTreeSet<&str> = inputs.iter().map(|(_, letter, _)| *letter).collect();
    if commons.iter().any(|(_, letter, _)| *letter == "COM") && families.len() > 1 {
        return None;
    }
    let mut out = Vec::new();
    for (before, letter, term) in &inputs {
        let mut own = commons
            .iter()
            .filter(|(number, common, _)| number == before && own_letter(common, letter));
        let (_, _, common) = own.next()?;
        if own.next().is_some() {
            return None;
        }
        out.push((*common, *term));
    }
    Some(out)
}

/// Which side of a translator or switch a pin name states, with its channel: `A1` and `B1`, `1A2` and `1B2`, `A` and
/// `BY`, `B4Y` (the `Y` marks an output)
fn side(name: &str, letter: &str) -> Option<String> {
    let name = name
        .strip_suffix('Y')
        .filter(|rest| !rest.is_empty())
        .unwrap_or(name);
    let (before, middle, after) = affixes(name);
    (middle == letter).then(|| format!("{before}.{after}"))
}

/// The pins of side A with those of side B of the same channel. A channel with one side only is left out.
fn sides<'t>(terms: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let (mut a, mut b) = (
        tagged(terms, |n| side(n, "A")),
        tagged(terms, |n| side(n, "B")),
    );
    let on = |list: &Tagged| -> BTreeSet<String> { list.iter().map(|(t, _)| t.clone()).collect() };
    let (on_a, on_b) = (on(&a), on(&b));
    a.retain(|(tag, _)| on_b.contains(tag));
    b.retain(|(tag, _)| on_a.contains(tag));
    by_tag(&a, &b)
}

/// The signals translators and isolators name by function, with their two sides as a suffix
const SIGNALS: &[&str] = &["SCL", "SDA", "CEC", "HPD"];

/// `SCL1` with `SCL2`, `SDA_A` with `SDA_B`: a signal on two sides, the same two for every signal
fn named_signals<'t>(terms: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let mut by_signal: BTreeMap<&str, BTreeMap<&str, &'t Term>> = BTreeMap::new();
    for t in terms {
        let found = SIGNALS
            .iter()
            .find_map(|s| Some((*s, t.name.strip_prefix(*s)?.trim_start_matches('_'))));
        let Some((signal, side)) = found.filter(|(_, side)| side.len() == 1) else {
            continue;
        };
        if by_signal
            .entry(signal)
            .or_default()
            .insert(side, *t)
            .is_some()
        {
            return None;
        }
    }
    let mut suffixes = by_signal.values().map(|s| s.keys().collect::<Vec<_>>());
    let first = suffixes.next()?;
    if first.len() != 2 || suffixes.any(|s| s != first) {
        return None;
    }
    by_signal
        .values()
        .map(|sides| {
            let mut ends = sides.values().copied();
            Some((ends.next()?, ends.next()?))
        })
        .collect()
}

/// A bus buffer's input `A`, `1A` with its output `Y`, `1Y`
fn buffers<'t>(terms: &[&'t Term]) -> Option<Vec<Pair<'t>>> {
    let of = |letter: &str| {
        tagged(terms, |n| {
            let (before, middle, after) = affixes(n);
            (middle == letter).then(|| format!("{before}.{after}"))
        })
    };
    by_tag(&of("A"), &of("Y"))
}

/// A pair with the driving end last, when the pin types say which end drives
fn towards_output<'t>((a, b): Pair<'t>) -> Pair<'t> {
    if a.is_output() && b.is_input() {
        (b, a)
    } else {
        (a, b)
    }
}

/// The channels of a translator or bus buffer. A pass-gate one joins its sides; one with fixed directions, a
/// direction pin or of no stated kind drives them.
pub(super) fn translator(r: &Reader, class: Option<TranslatorClass>) -> Vec<Channel> {
    let terms: Vec<&Term> = r.terms.iter().collect();
    let mut pairs = sides(&terms).unwrap_or_default();
    pairs.extend(named_signals(&terms).unwrap_or_default());
    if pairs.is_empty() {
        pairs = buffers(&terms).unwrap_or_default();
    }
    // The reference pins of a pass-gate translator (LSF0102, PCA9306) bias the gates; a driving one has supplies
    let references = r
        .terms
        .iter()
        .any(|t| t.is(&["VREF_A", "VREFA", "VREF1", "VREF_1"]));
    let direction_pin = r.terms.iter().any(|t| affixes(&t.name).1 == "DIR");
    let gate = !direction_pin && (references || class == Some(TranslatorClass::PassFet));
    pairs
        .into_iter()
        .map(|pair| {
            let (a, b) = towards_output(pair);
            let fixed = a.is_input() && b.is_output();
            let element = if gate && !fixed {
                Element::PassGate
            } else {
                Element::Buffered
            };
            (element, a.id, b.id)
        })
        .collect()
}

/// The channels of a digital isolator, or the LED and output transistor of an optocoupler that names them
pub(super) fn isolator(r: &Reader) -> Vec<Channel> {
    let terms: Vec<&Term> = r
        .terms
        .iter()
        .filter(|t| !matches!(t.etype, Some(EcadPinType::PowerIn | EcadPinType::PowerOut)))
        .collect();
    let named = |name: &str| {
        let mut with = terms.iter().copied().filter(|t| t.name == name);
        with.next().filter(|_| with.next().is_none())
    };
    if let (Some(anode), Some(cathode)) = (named("A"), named("K")) {
        let mut out = vec![(Element::Diode, anode.id, cathode.id)];
        if let (Some(collector), Some(emitter)) = (named("C"), named("E")) {
            let output = Element::Transistor { control: None };
            out.push((output, collector.id, emitter.id));
        }
        return out;
    }
    let inputs = tagged(&terms, |n| tag_of(n, &["IN", "VI"]));
    let outputs = tagged(&terms, |n| tag_of(n, &["OUT", "VO"]));
    let mut pairs = by_tag(&inputs, &outputs).unwrap_or_default();
    pairs.extend(sides(&terms).unwrap_or_default());
    pairs.extend(named_signals(&terms).unwrap_or_default());
    let pairs = pairs.into_iter().map(towards_output).collect();
    as_channels(Element::Isolated, pairs)
}
