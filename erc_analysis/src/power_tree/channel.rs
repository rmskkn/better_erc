//! Which pins of a part with several outputs belong together, by the number or letter in their names: `EN1`, `SW1`,
//! `FB1` and `VOUT1`, `ENA` and `OUTA`, `1EN` and `1OUT`, `EN_LDO2` and `VLDO2`.

use crate::feed::is_output_name;

/// Pin names that take the letter of their channel (`VOUTA`)
const LETTERED: &[&str] = &[
    "OUT", "VOUT", "VO", "IN", "VIN", "PVIN", "EN", "ON", "FB", "VFB", "ADJ", "SW", "LX", "PG",
];

/// Pin names of the input that carries the output current
const POWER_INPUTS: &[&str] = &[
    "IN", "VIN", "PVIN", "VI", "VINP", "INPUT", "PVDD", "VBUS", "DCIN",
];

/// What a name says makes its channel's output
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Switching,
    Linear,
}

/// The channel a pin name states
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Channel {
    /// `1` of `EN1`, `A` of `VOUTA`
    index: Option<String>,
    pub(super) stage: Option<Stage>,
}

impl Channel {
    pub(super) fn read(name: &str) -> Channel {
        let name = plain(name);
        let stage = if name.contains("LDO") {
            Some(Stage::Linear)
        } else if ["DCDC", "BUCK", "BOOST"].iter().any(|w| name.contains(w)) {
            Some(Stage::Switching)
        } else {
            None
        };
        Channel {
            index: words(&name).find_map(|w| split(w).1.map(str::to_owned)),
            stage,
        }
    }

    /// Whether both names state the same channel. A name without a number states one only by its kind of output
    /// (`EN_LDO` and `LDO_OUT`).
    pub(super) fn is(&self, other: &Channel) -> bool {
        let stages = match (self.stage, other.stage) {
            (Some(a), Some(b)) => a == b,
            _ => self.index.is_some(),
        };
        stages && self.index == other.index
    }

    /// A pin of the whole part: its name states no channel
    pub(super) fn is_shared(&self) -> bool {
        self.index.is_none() && self.stage.is_none()
    }
}

/// Whether a pin is named as a supply output, with or without its channel
pub(super) fn names_output(name: &str) -> bool {
    let name = plain(name);
    Channel::read(&name).stage.is_some() || words(&name).any(|w| is_output_name(split(w).0))
}

/// Whether a pin is named as the input that carries the output current, not as a bias or logic supply
pub(super) fn names_power_input(name: &str) -> bool {
    words(&plain(name)).any(|w| POWER_INPUTS.contains(&split(w).0))
}

fn plain(name: &str) -> String {
    name.to_uppercase().replace("~{", "").replace('}', "")
}

fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// A word of a pin name without its channel, and the channel
fn split(word: &str) -> (&str, Option<&str>) {
    let stem = word.trim_end_matches(|c: char| c.is_ascii_digit());
    if stem.len() < word.len() {
        return (stem, Some(&word[stem.len()..]));
    }
    let rest = word.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() < word.len() && LETTERED.contains(&rest) {
        return (rest, Some(&word[..word.len() - rest.len()]));
    }
    if let Some(base) = word.strip_suffix(['A', 'B', 'C', 'D'])
        && LETTERED.contains(&base)
    {
        return (base, Some(&word[base.len()..]));
    }
    (word, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_by_name() {
        for (a, b) in [
            ("EN1", "VOUT1"),
            ("~{EN2}", "SW2"),
            ("ENA", "OUTA"),
            ("1EN", "1OUT"),
            ("LX_1", "FB1"),
            ("EN_LDO2", "VLDO2"),
            ("EN_LDO", "LDO_OUT"),
        ] {
            assert!(Channel::read(a).is(&Channel::read(b)), "{a} {b}");
        }
        for (a, b) in [
            ("EN1", "VOUT2"),
            ("EN", "VOUT"),
            ("EN", "VOUT1"),
            ("EN_DCDC1", "VLDO1"),
            ("ENA", "OUTB"),
        ] {
            assert!(!Channel::read(a).is(&Channel::read(b)), "{a} {b}");
        }
        assert!(Channel::read("VIN").is_shared());
        assert!(!Channel::read("VINLDO").is_shared());
    }

    #[test]
    fn inputs_and_outputs() {
        for n in ["VOUT", "OUTB", "2OUT", "VLDO1", "VOUT_2"] {
            assert!(names_output(n), "{n}");
        }
        for n in ["VCC", "INTVCC", "VREG", "VDD3.3"] {
            assert!(!names_output(n), "{n}");
        }
        for n in ["IN", "VIN2", "PVIN", "INA", "VIN/EN"] {
            assert!(names_power_input(n), "{n}");
        }
        for n in ["VBIAS", "BIAS", "VCC", "VDD", "AVIN"] {
            assert!(!names_power_input(n), "{n}");
        }
    }
}
