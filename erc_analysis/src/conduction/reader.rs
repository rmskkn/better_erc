//! A part as the pairing rules read it: its pins with their names normalised, what its symbol says of itself, and
//! the name forms several classes share.

use super::Element;
use crate::connector::is_shell_pin;
use crate::pins::Pins;
use crate::power::Power;
use crate::value::Values;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Unit, View};

/// An element between two pins, `a` first
pub(super) type Channel = (Element, PinId, PinId);

/// A pin
#[derive(Clone, Debug)]
pub(super) struct Term {
    pub id: PinId,
    pub number: String,
    /// Upper case, without overbar, braces and spaces; empty for KiCad's `~`
    pub name: String,
    pub unit: u32,
    pub net: Option<NetId>,
    pub etype: Option<EcadPinType>,
}

impl Term {
    pub fn is(&self, names: &[&str]) -> bool {
        names.contains(&self.name.as_str())
    }

    /// Drives and never listens, by type
    pub fn is_output(&self) -> bool {
        matches!(
            self.etype,
            Some(EcadPinType::Output | EcadPinType::TriState | EcadPinType::OpenCollector)
        )
    }

    pub fn is_input(&self) -> bool {
        self.etype == Some(EcadPinType::Input)
    }
}

/// A part with what the rules ask about it
pub(super) struct Reader<'a> {
    pub view: View<'a>,
    pub class: PartClass,
    pub values: &'a Values,
    pub power: &'a Power,
    pub pins: &'a Pins,
    pub part: PartId,
    /// The symbol's name without its library (`L_Coupled_1423`)
    pub symbol: &'a str,
    /// Symbol name, description and keywords, lower case
    text: String,
    /// The pins without shell and mounting pins and pins typed no-connect
    pub terms: Vec<Term>,
}

impl<'a> Reader<'a> {
    pub fn new(
        view: View<'a>,
        class: PartClass,
        values: &'a Values,
        power: &'a Power,
        pins: &'a Pins,
        part: PartId,
    ) -> Reader<'a> {
        let b = view.board;
        let p = b.part(part);
        let symbol = p.lib_id.split_once(':').map_or(p.lib_id.as_str(), |s| s.1);
        let definition = p.symbol.map(|s| &b.symbols[s.index()]);
        let text = format!(
            "{symbol} {} {} {}",
            definition.map_or("", |s| s.description.as_str()),
            definition.map_or("", |s| s.keywords.as_str()),
            p.field("Description").unwrap_or(""),
        )
        .to_lowercase();
        let terms = p
            .pins
            .iter()
            .map(|id| (*id, b.pin(*id)))
            .filter(|(_, pin)| {
                pin.etype.get() != Some(&EcadPinType::NoConnect)
                    && !is_shell_pin(pin)
                    && !matches!(stem(&pin.number.to_uppercase()), "SH" | "MP" | "MH")
            })
            .map(|(id, pin)| Term {
                id,
                number: pin.number.clone(),
                name: normalise(&pin.name),
                unit: pin.unit,
                net: pin.net,
                etype: pin.etype.get().copied(),
            })
            .collect();
        Reader {
            view,
            class,
            values,
            power,
            pins,
            part,
            symbol,
            text,
            terms,
        }
    }

    /// Whether the symbol's name, description or keywords hold one of `words` (lower case)
    pub fn says(&self, words: &[&str]) -> bool {
        words.iter().any(|w| self.text.contains(w))
    }

    /// The part's value, when it is written in `unit`
    pub fn value(&self, unit: Unit) -> Option<f64> {
        let v = self.values.get(self.part);
        v.value.filter(|_| v.unit == Some(unit))
    }

    /// The pin with a number
    pub fn numbered(&self, number: &str) -> Option<&Term> {
        self.terms.iter().find(|t| t.number == number)
    }

    /// The two ends of a part of two pins; pins that share a number are one end
    pub fn ends(&self) -> Option<(&Term, &Term)> {
        let terms: Vec<&Term> = self.terms.iter().filter(|t| !t.is(NOT_CONNECTED)).collect();
        two_ends(&terms)
    }
}

/// Names of pins that are connected to nothing inside the part
pub(super) const NOT_CONNECTED: &[&str] = &["NC", "N.C.", "N/C", "DNC", "NIC"];

/// The two ends of a contact or element when `terms` have two pin numbers between them
pub(super) fn two_ends<'t>(terms: &[&'t Term]) -> Option<(&'t Term, &'t Term)> {
    let first = *terms.first()?;
    let second = *terms.iter().find(|t| t.number != first.number)?;
    terms
        .iter()
        .all(|t| t.number == first.number || t.number == second.number)
        .then_some((first, second))
}

/// The first pin on each net of `terms`: pins of one terminal brought out more than once count once
pub(super) fn per_net<'t>(terms: &[&'t Term]) -> Vec<&'t Term> {
    let mut out: Vec<&Term> = Vec::new();
    for t in terms {
        if t.net.is_some() && !out.iter().any(|o| o.net == t.net) {
            out.push(t);
        }
    }
    out
}

fn normalise(name: &str) -> String {
    if name == "~" {
        return String::new();
    }
    name.replace("~{", "")
        .replace(['{', '}', ' '], "")
        .replace('−', "-")
        .to_uppercase()
}

/// A name without its trailing digits
pub(super) fn stem(name: &str) -> &str {
    name.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// A name without the digits around it, with those before and after: `1A2` is (`1`, `A`, `2`)
pub(super) fn affixes(name: &str) -> (&str, &str, &str) {
    let rest = name.trim_start_matches(|c: char| c.is_ascii_digit());
    let before = &name[..name.len() - rest.len()];
    let middle = stem(rest);
    (before, middle, &rest[middle.len()..])
}

/// What numbers a channel in a pin name: digits (`IN1`), a letter (`INA`), digits and a letter (`S1A`) or nothing
pub(super) fn is_channel_tag(tag: &str) -> bool {
    let letters = tag.trim_start_matches(|c: char| c.is_ascii_digit());
    letters.is_empty() || (letters.len() == 1 && letters.chars().all(|c| c.is_ascii_uppercase()))
}

/// The one item of a list with `tag`; `None` when none or several have it
fn single<'t>(list: &[(String, &'t Term)], tag: &str) -> Option<&'t Term> {
    let mut with = list.iter().filter(|(t, _)| t == tag);
    let (_, term) = with.next()?;
    with.next().is_none().then_some(*term)
}

/// Pairs items of two lists by their tag, when every tag is on exactly one item of each list; `None` when one is not
pub(super) fn by_tag<'t>(
    left: &[(String, &'t Term)],
    right: &[(String, &'t Term)],
) -> Option<Vec<(&'t Term, &'t Term)>> {
    if left.is_empty() || left.len() != right.len() {
        return None;
    }
    left.iter()
        .map(|(tag, _)| Some((single(left, tag)?, single(right, tag)?)))
        .collect()
}
