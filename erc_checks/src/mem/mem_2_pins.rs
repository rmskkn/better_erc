//! What the pins of a DDR memory and of its controller are, by their names: the byte lane of a data line, a strobe or
//! a mask, and the number of an address line. Shared by `MEM-2` and `MEM-9`.

use crate::Ctx;
use erc_model::class::MemoryKind;
use erc_model::{PartClass, PartId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Data,
    Strobe,
    Mask,
}

/// A line of a byte
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Signal {
    pub role: Role,
    pub lane: u8,
    /// The name marks the negative line of a strobe
    pub negative: bool,
}

impl Signal {
    /// Whether `all` has both lines of this strobe
    pub(super) fn lane_is_paired<'a>(&self, all: impl Iterator<Item = &'a Signal>) -> bool {
        let mut seen = [0, 0];
        for other in all.filter(|s| s.role == Role::Strobe && s.lane == self.lane) {
            seen[usize::from(other.negative)] += 1;
        }
        seen == [1, 1]
    }
}

/// The fitted DDR memories with a strobe and whole bytes. LPDDR is left out: its channels and its command bus follow
/// other rules.
pub(super) fn drams(cx: &Ctx) -> Vec<PartId> {
    let b = cx.board();
    cx.view()
        .fitted_components()
        .filter(|part| {
            cx.classes().get(*part)
                == PartClass::Memory {
                    kind: Some(MemoryKind::Dram),
                }
        })
        .filter(|part| {
            let pins = &b.part(*part).pins;
            let signals = || {
                pins.iter()
                    .filter_map(move |p| signal(&b.pin(*p).name, true))
            };
            let bits = signals().filter(|s| s.role == Role::Data).count();
            let has_address = pins
                .iter()
                .any(|p| address(&b.pin(*p).name, true).is_some());
            signals().any(|s| s.role == Role::Strobe) && bits >= 8 && has_address
        })
        .collect()
}

/// The words of each function of a name, upper case: `~{LDM}/~{LDBI}` is `LDM` and `LDBI`
fn functions(name: &str) -> impl Iterator<Item = Vec<String>> {
    name.split('/').map(|function| {
        function
            .replace("~{", "")
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_ascii_uppercase)
            .collect()
    })
}

/// The number after `prefix`, when nothing else follows it
fn number(word: &str, prefix: &str) -> Option<u8> {
    let digits = word.strip_prefix(prefix)?;
    let only_digits = !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit());
    only_digits.then(|| digits.parse().ok()).flatten()
}

/// Whether the name of a controller's pin says that it is one of its DRAM interface
fn of_dram_interface(words: &[String]) -> bool {
    let starts = |word: &String| ["DDR", "DRAM", "SDRAM"].iter().any(|p| word.starts_with(p));
    words.iter().any(starts)
}

/// The byte line that a pin's name states. `dram` for the memory's own pins: there a bare `DQS` or `DM` is that of the
/// only byte.
pub(super) fn signal(name: &str, dram: bool) -> Option<Signal> {
    functions(name).find_map(|words| {
        let known = dram || of_dram_interface(&words);
        let found = words.iter().enumerate().find_map(|(i, word)| {
            let next = words.get(i + 1).map(String::as_str);
            line(word, next, dram, known)
        });
        let (role, lane, negative) = found?;
        Some(Signal {
            role,
            lane,
            negative: negative || role == Role::Strobe && ends_negative(name, &words),
        })
    })
}

fn ends_negative(name: &str, words: &[String]) -> bool {
    name.contains("~{")
        || name.ends_with(['#', '-'])
        || words
            .last()
            .is_some_and(|w| matches!(w.as_str(), "N" | "C" | "B"))
}

/// Role, lane and a negative mark inside the word (`DQS0N`, `DQSN0`, `DQS_N0`)
fn line(word: &str, next: Option<&str>, dram: bool, known: bool) -> Option<(Role, u8, bool)> {
    let plain = |role: Role, lane: u8| Some((role, lane, false));
    let bit = number(word, "DQ")
        .or_else(|| known.then(|| number(word, "DATA")).flatten())
        .or_else(|| (!dram).then(|| number(word, "SDQ")).flatten())
        .or_else(|| (known && !dram).then(|| number(word, "D")).flatten());
    if let Some(bit) = bit {
        return plain(Role::Data, bit / 8);
    }
    if number(word, "DQL").is_some() {
        return plain(Role::Data, 0);
    }
    if number(word, "DQU").is_some() {
        return plain(Role::Data, 1);
    }
    match word {
        "LDQS" | "DQSL" => return plain(Role::Strobe, 0),
        "UDQS" | "DQSU" => return plain(Role::Strobe, 1),
        "LDM" | "DML" | "LDQM" | "DQML" => return plain(Role::Mask, 0),
        "UDM" | "DMU" | "UDQM" | "DQMU" => return plain(Role::Mask, 1),
        "DQS" => {
            let half = |mark: &str| next.and_then(|next| number(next, mark));
            if let Some(lane) = half("P").or_else(|| half("T")) {
                return plain(Role::Strobe, lane);
            }
            if let Some(lane) = half("N").or_else(|| half("C")) {
                return Some((Role::Strobe, lane, true));
            }
            return dram.then_some((Role::Strobe, 0, false));
        }
        "DM" | "DQM" => return dram.then_some((Role::Mask, 0, false)),
        _ => {}
    }
    let mask = ["DM", "DQM", "SDQM"].iter().find_map(|p| number(word, p));
    if let Some(lane) = mask {
        return plain(Role::Mask, lane);
    }
    let strobe = word
        .strip_prefix("SDQS")
        .or_else(|| word.strip_prefix("DQS"))?;
    if let Some(lane) = number(strobe, "N") {
        return Some((Role::Strobe, lane, true));
    }
    if let Some(lane) = number(strobe, "P") {
        return plain(Role::Strobe, lane);
    }
    let lane = strobe.trim_end_matches(['P', 'T', 'N', 'C', 'B']);
    let mark = &strobe[lane.len()..];
    let lane = number(lane, "")?;
    (mark.len() <= 1).then_some((Role::Strobe, lane, matches!(mark, "N" | "C" | "B")))
}

/// The address and bank numbers that a pin's name states: `A10/AP` is `("A", 10)`
pub(super) fn address(name: &str, dram: bool) -> Option<Vec<(&'static str, u8)>> {
    let mut out = Vec::new();
    for words in functions(name) {
        let known = dram || of_dram_interface(&words);
        for word in &words {
            // `SA0` and `SBA0` say by themselves that they are of a DRAM interface
            let of_controller = |prefix: &str| (!dram).then(|| number(word, prefix)).flatten();
            let named = |prefix: &str| known.then(|| number(word, prefix)).flatten();
            let bank = named("BA")
                .or_else(|| named("SDBA"))
                .or_else(|| of_controller("SBA"));
            let line = named("A")
                .or_else(|| named("ADDR"))
                .or_else(|| of_controller("SA"));
            out.extend(bank.map(|n| ("BA", n)));
            out.extend(line.map(|n| ("A", n)));
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::{Role, address, signal};

    #[test]
    fn data_pin_names() {
        let read =
            |name: &str, dram: bool| signal(name, dram).map(|s| (s.role, s.lane, s.negative));
        assert_eq!(read("DQ12", true), Some((Role::Data, 1, false)));
        assert_eq!(read("DQL3", true), Some((Role::Data, 0, false)));
        assert_eq!(read("~{UDQS}", true), Some((Role::Strobe, 1, true)));
        assert_eq!(read("DQS_c", true), Some((Role::Strobe, 0, true)));
        assert_eq!(read("DM/TDQS", true), Some((Role::Mask, 0, false)));
        assert_eq!(read("DDR_DQS1N", false), Some((Role::Strobe, 1, true)));
        assert_eq!(read("DRAM_SDQS2_P", false), Some((Role::Strobe, 2, false)));
        assert_eq!(read("DRAM_DATA09", false), Some((Role::Data, 1, false)));
        assert_eq!(
            read("PS_DDR_DQS_N1_502", false),
            Some((Role::Strobe, 1, true))
        );
        assert_eq!(read("DDR_D9", false), Some((Role::Data, 1, false)));
        assert_eq!(read("DDR_DQSn1", false), Some((Role::Strobe, 1, true)));
        assert_eq!(read("SDQ9", false), Some((Role::Data, 1, false)));
        assert_eq!(read("SDQM1", false), Some((Role::Mask, 1, false)));
        assert_eq!(read("DATA3", false), None);
        assert_eq!(read("PD9", false), None);
        assert_eq!(read("D9", false), None);
        assert_eq!(read("DQS", false), None);
        assert_eq!(read("CK", true), None);
    }

    #[test]
    fn address_pin_names() {
        assert_eq!(address("A10/AP", true), Some(vec![("A", 10)]));
        assert_eq!(address("~{RAS}/A16", true), Some(vec![("A", 16)]));
        assert_eq!(address("DDR_BA1", false), Some(vec![("BA", 1)]));
        assert_eq!(address("SA3", false), Some(vec![("A", 3)]));
        assert_eq!(address("SBA1", false), Some(vec![("BA", 1)]));
        assert_eq!(address("PA3", false), None);
        assert_eq!(address("A3", false), None);
    }
}
