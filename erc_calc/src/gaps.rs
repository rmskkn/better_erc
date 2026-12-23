//! What the entries without a known figure lack: their reasons merged into one line. Two reasons are the same when
//! they differ only in the parts and nets that they name.

use crate::circuit::Circuit;
use crate::entry::Entry;
use std::collections::BTreeSet;

/// So many names stand in the line; the entries have the rest
const NAMES_MAX: usize = 6;
/// A net's name has at most so many words, else it is not found in a reason
const NAME_WORDS_MAX: usize = 8;
/// Stands for a name in a pattern
const SLOT: &str = "\0";

/// The names of a circuit, to find them in a sentence
pub struct Names<'a> {
    parts: BTreeSet<&'a str>,
    nets: BTreeSet<&'a str>,
}

/// A reason without its names
#[derive(Debug, PartialEq, Eq)]
struct Pattern<'r> {
    text: String,
    /// The first name in it, or the first list of names: what the data is missing for
    about: Vec<&'r str>,
}

impl<'a> Names<'a> {
    pub fn of(cx: &Circuit<'a>) -> Names<'a> {
        let board = cx.board();
        Names {
            parts: board.parts.iter().map(|p| p.designator.as_str()).collect(),
            nets: board.nets.iter().map(|n| n.name.as_str()).collect(),
        }
    }

    fn has(&self, text: &str) -> bool {
        let is_pin = || {
            text.split_once('.').is_some_and(|(part, pin)| {
                // `U3.4 is open` and `U3.4.` are more than a pin
                let is_number = !pin.is_empty() && pin.chars().all(char::is_alphanumeric);
                is_number && self.parts.contains(part)
            })
        };
        self.nets.contains(text) || self.parts.contains(text) || is_pin()
    }

    /// The part, net or pin that `text` is, without the punctuation after it
    fn name<'r>(&self, text: &'r str) -> Option<&'r str> {
        let mut text = text;
        while !self.has(text) {
            text = text.strip_suffix(['.', ',', ':', ';', ')'])?;
        }
        Some(text)
    }

    fn pattern<'r>(&self, reason: &'r str) -> Pattern<'r> {
        let mut out = Pattern {
            text: String::new(),
            about: Vec::new(),
        };
        let mut slots = 0;
        let mut rest = reason;
        while !rest.is_empty() {
            let ends = rest.match_indices(' ').map(|(at, _)| at);
            let ends: Vec<usize> = ends.chain([rest.len()]).take(NAME_WORDS_MAX).collect();
            let name = ends.iter().rev().find_map(|end| self.name(&rest[..*end]));
            let taken = if let Some(name) = name {
                let in_list = out.text.ends_with(&format!("{SLOT}, "));
                if in_list {
                    out.text.truncate(out.text.len() - ", ".len());
                } else {
                    out.text.push_str(SLOT);
                    slots += 1;
                }
                if slots == 1 {
                    out.about.push(name);
                }
                name.len()
            } else {
                0
            };
            // What is left of the word, with the space after it
            let next = rest[taken..]
                .find(' ')
                .map_or(rest.len(), |at| taken + at + 1);
            out.text.push_str(&rest[taken..next]);
            rest = &rest[next..];
        }
        out
    }
}

/// Reasons that say the same about different parts and nets
#[derive(Debug)]
struct Gap {
    pattern: String,
    /// The first of them as it is
    reason: String,
    /// What they are about, each once; those of `reason` first
    about: Vec<String>,
    /// How many of them `reason` names
    named: usize,
    /// How many entries have it
    entries: usize,
}

/// Collects what entries lack
#[derive(Debug, Default)]
pub struct Gaps {
    entries: usize,
    found: Vec<Gap>,
}

impl Gaps {
    /// Counts the reasons of an entry on the circuit of `names`
    pub fn add(&mut self, names: &Names, entry: &Entry) {
        self.entries += 1;
        let mut counted = BTreeSet::new();
        for reason in entry.reasons() {
            let Pattern { text, about } = names.pattern(reason);
            let at = self.found.iter().position(|gap| gap.pattern == text);
            let at = at.unwrap_or_else(|| {
                self.found.push(Gap {
                    pattern: text,
                    reason: reason.to_owned(),
                    about: about.iter().map(|&name| name.to_owned()).collect(),
                    named: about.len(),
                    entries: 0,
                });
                self.found.len() - 1
            });
            let gap = &mut self.found[at];
            for name in about {
                if !gap.about.iter().any(|known| known == name) {
                    gap.about.push(name.to_owned());
                }
            }
            if counted.insert(at) {
                gap.entries += 1;
            }
        }
    }

    /// The reason that most entries have, with the parts or nets it holds for; `None` without entries. A reason that
    /// names none says less than one that does, so it stands only when there is no other.
    pub fn line(&self) -> Option<String> {
        let rank = |gap: &Gap| (!gap.about.is_empty(), gap.entries, gap.about.len());
        // Of equal ones the first
        let most = self.found.iter().rev().max_by_key(|gap| rank(gap))?;
        let lead = match self.entries {
            1 => "Missing".to_owned(),
            all => format!("Missing most often, in {} of {all}", most.entries),
        };
        let others = most.about[most.named..].iter().map(String::as_str);
        let others: Vec<&str> = others.collect();
        let same = match others.as_slice() {
            [] => String::new(),
            [one] => format!(" The same holds for {one}."),
            [all @ .., last] if others.len() <= NAMES_MAX => {
                format!(" The same holds for {} and {last}.", all.join(", "))
            }
            all => format!(
                " The same holds for {} and {} others.",
                all[..NAMES_MAX].join(", "),
                all.len() - NAMES_MAX
            ),
        };
        Some(format!("{lead}: {}{same}", most.reason))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names<'static> {
        Names {
            parts: BTreeSet::from(["U1", "U2", "U3"]),
            nets: BTreeSet::from(["+3V3", "/Bus Power/+VIN", "Net-(U1-SW)"]),
        }
    }

    #[test]
    fn a_pattern_has_no_names() {
        let names = names();
        let of = |reason| {
            let Pattern { text, about } = names.pattern(reason);
            (text.replace(SLOT, "#"), about)
        };
        let (text, about) = of("No source gives the voltage of /Bus Power/+VIN: state it.");
        assert_eq!(text, "No source gives the voltage of #: state it.");
        assert_eq!(about, ["/Bus Power/+VIN"]);
        let (text, about) = of("The current of U1, U2 is not known on Net-(U1-SW).");
        assert_eq!(text, "The current of # is not known on #.");
        assert_eq!(about, ["U1", "U2"]);
        assert_eq!(of("Pin U3.4 is open.").1, ["U3.4"]);
        assert_eq!(of("Nothing drives U3.4.").1, ["U3.4"]);
        assert_eq!(of("U4 is no part of it.").0, "U4 is no part of it.");
    }
}
