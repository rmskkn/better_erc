//! A pin's name taken apart: its `/`-separated functions, the mark of an active-low signal, words and stems.

use super::context::{Context, is_gpio};
use crate::names::active_low;
use erc_model::EcadPinType;

/// What a symbol says of a pin
#[derive(Clone, Copy, Debug)]
pub struct PinText<'a> {
    pub name: &'a str,
    pub etype: Option<EcadPinType>,
    /// Drawn with a bubble or an active-low flag
    pub inverted: bool,
}

/// The functions of a pin name: `EN/UVLO` has two, `PF2-NRST` and `PA11[PA9]` a port and what it carries.
/// Subscripts (`V_{CC}`) are plain text, a leading `/` alone (`/OE`) is an overbar.
pub fn alternates(name: &str) -> Vec<String> {
    let name = without_subscripts(name.trim());
    let name = match name.strip_prefix('/') {
        Some(rest) if !rest.is_empty() && !rest.contains('/') => format!("~{{{rest}}}"),
        _ => name,
    };
    let mut out = Vec::new();
    for part in name.split('/') {
        let part = part.trim();
        // The tail of an overbar over several functions, `~{SHDN/EN}`
        let part = if part.contains("~{") {
            part.to_owned()
        } else {
            part.replace('}', "")
        };
        match part.split_once(['-', '(', '[']) {
            Some((port, carried)) if is_gpio(port) && !carried.is_empty() => {
                out.push(port.to_owned());
                out.push(carried.trim_end_matches([')', ']']).to_owned());
            }
            _ if part.is_empty() => {}
            _ => out.push(part),
        }
    }
    out
}

fn without_subscripts(name: &str) -> String {
    let mut out = name.to_owned();
    while let Some(at) = out.find("_{") {
        if let Some(end) = out[at..].find('}') {
            out.remove(at + end);
        }
        out.replace_range(at..at + 2, "");
    }
    out
}

/// Upper case, without marks and separators; signs stay (`VREF+`)
pub fn plain(name: &str) -> String {
    name.to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '+' | '-'))
        .collect()
}

/// A name without its trailing number
pub fn stem(name: &str) -> &str {
    name.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// How well a datasheet's and a symbol's name of one pin agree
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Same {
    /// One function of either name (`EN` and `EN/UVLO`)
    Function,
    Exact,
}

/// How well two pin names agree without case, separators and active-low marks; `None` for different pins
pub fn same_pin(a: &str, b: &str) -> Option<Same> {
    let keys = |name: &str| -> Vec<String> {
        alternates(name)
            .iter()
            .map(|f| plain(&active_low(f).map_or_else(|| f.clone(), |low| low.base)))
            .filter(|k| !k.is_empty())
            .collect()
    };
    let (a, b) = (keys(a), keys(b));
    if a.is_empty() || b.is_empty() {
        None
    } else if a == b {
        Some(Same::Exact)
    } else {
        a.iter().any(|x| b.contains(x)).then_some(Same::Function)
    }
}

/// One function of a pin name, taken apart
pub struct Function<'a> {
    /// As written
    pub raw: &'a str,
    pub etype: Option<EcadPinType>,
    /// Marked active low
    pub low: bool,
    /// One half of a `_P`, `_N` pair of the part
    pub pair: bool,
    /// Without its mark and separators, upper case
    pub whole: String,
    /// The words of the name without its mark, upper case
    pub words: Vec<String>,
    /// The pin has other functions too
    pub shared: bool,
}

impl<'a> Function<'a> {
    pub fn new(raw: &'a str, pin: &PinText, shared: bool, context: &Context) -> Function<'a> {
        let pair = context.is_pair(raw);
        let marked = if pair { None } else { active_low(raw) };
        let base = marked
            .as_ref()
            .map_or(raw, |m| m.base.as_str())
            .to_uppercase();
        Function {
            raw,
            etype: pin.etype,
            low: marked.is_some() || pin.inverted && !shared,
            pair,
            whole: plain(&base),
            words: base
                .split(['_', '-', '.', ' ', '(', ')', ','])
                .filter(|w| !w.is_empty())
                .map(str::to_owned)
                .collect(),
            shared,
        }
    }

    pub fn stem(&self) -> &str {
        stem(&self.whole)
    }

    pub fn is(&self, types: &[EcadPinType]) -> bool {
        self.etype.is_some_and(|t| types.contains(&t))
    }

    /// Typed as an output, so no input function fits it
    pub fn is_output(&self) -> bool {
        self.is(&[
            EcadPinType::Output,
            EcadPinType::OpenCollector,
            EcadPinType::OpenEmitter,
            EcadPinType::PowerOut,
        ])
    }

    pub fn is_power(&self) -> bool {
        self.is(&[EcadPinType::PowerIn, EcadPinType::PowerOut])
    }

    /// Typed as nothing in particular
    pub fn is_untyped(&self) -> bool {
        self.etype.is_none()
            || self.is(&[
                EcadPinType::Passive,
                EcadPinType::Unspecified,
                EcadPinType::Free,
            ])
    }
}
