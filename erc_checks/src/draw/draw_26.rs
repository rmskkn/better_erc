//! `DRAW-26` Sheet with calculated parts and no note that gives a calculation or a reason

use super::block::is_cost;
use super::draw_50::note_id;
use super::{HEADING_SIZE, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::scene::Scene;
use erc_model::PartId;
use std::collections::BTreeMap;

pub struct Draw26;

static META: CheckMeta = CheckMeta {
    id: "DRAW-26",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PassiveRoles],
    overlaps: &[],
    params: &[HEADING_SIZE],
};

/// The roles whose values come out of a calculation. A setting resistor is not among them: a datasheet often states
/// its one value.
const CALCULATED: [PassiveRole; 6] = [
    PassiveRole::FeedbackDivider,
    PassiveRole::RefDivider,
    PassiveRole::AdcDivider,
    PassiveRole::Divider,
    PassiveRole::Gain,
    PassiveRole::Timing,
];

/// How many parts of a role the message names
const NAMED: usize = 4;

/// What a prefix of a unit may be, none included
const PREFIXES: [&str; 11] = ["", "p", "n", "u", "µ", "μ", "m", "k", "K", "M", "G"];

/// The units a calculation on a schematic is in, but for ohm written out
const UNITS: [&str; 11] = [
    "V", "A", "W", "F", "H", "Hz", "s", "R", "Ω", "\u{2126}", "dB",
];

/// What may follow volts and amperes: `VDC`, `Vpp`, `Arms`
const KINDS: [&str; 9] = ["DC", "AC", "dc", "ac", "pp", "p", "pk", "rms", "RMS"];

/// Whether letters are a unit without its prefix
fn is_unit(letters: &str) -> bool {
    let kind = letters.strip_prefix(['V', 'A']);
    UNITS.contains(&letters)
        || kind.is_some_and(|k| KINDS.contains(&k))
        || ["ohm", "ohms"]
            .iter()
            .any(|o| letters.eq_ignore_ascii_case(o))
}

/// Whether a word starts with a unit: `V`, `mA,`, `kHz)`, `K`, `V3` of `3V3`, `VDC`, `%`
fn starts_with_unit(word: &str) -> bool {
    if word.starts_with('%') {
        return true;
    }
    let end = word.find(|c: char| !c.is_alphabetic());
    let unit = &word[..end.unwrap_or(word.len())];
    let prefixed = |p: &str| unit.strip_prefix(p).is_some_and(is_unit);
    matches!(unit, "k" | "K" | "M") || PREFIXES.iter().any(|p| prefixed(p))
}

/// Whether a text gives a quantity: a number with a unit (`3.3 V`, `10K`, `4k7`, `1 %`), or a result or a ratio
/// (`Gain = 50`, `Gain: 50`, `1:6`)
fn gives_a_quantity(text: &str) -> bool {
    let digit = |c: char| c.is_ascii_digit();
    let result = text
        .split(['=', ':'])
        .skip(1)
        .map(|r| r.trim_start_matches([' ', '~', '+', '-']))
        .any(|r| r.starts_with(digit));
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, '/' | '(' | '='))
        .map(|w| w.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '%'))
        .collect();
    let measured = words.iter().enumerate().any(|(i, w)| {
        let rest = w.trim_start_matches(|c: char| digit(c) || matches!(c, '.' | ','));
        let number = w.starts_with(digit);
        let unit = if rest.is_empty() {
            words.get(i + 1).copied().unwrap_or("")
        } else {
            rest
        };
        number && starts_with_unit(unit)
    });
    result || measured
}

/// Whether a text can be the reason for a value: it gives a quantity, names one of the parts, or points at a note
/// kept elsewhere (`See N4`)
fn explains(text: &str, references: &[&str]) -> bool {
    let mut words = text.split(|c: char| !c.is_ascii_alphanumeric());
    gives_a_quantity(text) || words.any(|w| references.contains(&w) || note_id(w).is_some())
}

/// The texts of a sheet's notes: free texts below the heading size, text boxes and table cells, cost lines left out
fn notes<'s>(scene: &'s Scene, heading: i64) -> impl Iterator<Item = &'s str> {
    let g = scene.geometry;
    let free = g.texts.iter().map(|t| &t.text);
    let free = free.filter(move |t| t.size.0 < heading);
    let cells = g.tables.iter().flat_map(|t| &t.cells);
    let boxes = g.text_boxes.iter().chain(cells).map(|b| &b.text);
    free.chain(boxes)
        .map(|t| t.text.as_str())
        .filter(|t| !is_cost(t))
}

/// The calculated parts of a sheet by their role, each once, by the role's name; a role read from the shape of the
/// circuit alone is left out
fn calculated(cx: &Ctx, scene: &Scene) -> BTreeMap<&'static str, Vec<PartId>> {
    let mut out: BTreeMap<&'static str, Vec<PartId>> = BTreeMap::new();
    for symbol in scene.geometry.symbols.iter().filter(|s| !s.power) {
        let Some(part) = cx.board().part_by_designator(&symbol.reference) else {
            continue;
        };
        let mut roles = cx.passive_roles().get(part).iter();
        let sure = roles.find(|f| CALCULATED.contains(&f.value.role) && !f.source.is_estimate());
        if let Some(fact) = sure {
            let parts = out.entry(fact.value.role.name()).or_default();
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
    }
    out
}

impl Check for Draw26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet: calculated parts, and no note on it that could be the reason for any value
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let heading = nm(cx, &META, &HEADING_SIZE);
        let b = cx.board();
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let roles = calculated(cx, scene);
            let parts: Vec<PartId> = roles.values().flatten().copied().collect();
            let reference = |p: &PartId| b.part(*p).designator.as_str();
            let references: Vec<&str> = parts.iter().map(reference).collect();
            if parts.is_empty() || notes(scene, heading).any(|t| explains(t, &references)) {
                continue;
            }
            let list: Vec<String> = roles
                .iter()
                .map(|(role, parts)| {
                    let first: Vec<&str> = parts.iter().take(NAMED).map(reference).collect();
                    match parts.len().saturating_sub(NAMED) {
                        0 => format!("{role} {}", first.join(", ")),
                        more => format!("{role} {} and {more} more", first.join(", ")),
                    }
                })
                .collect();
            out.push(
                cx.finding(&META)
                    .subject(sheet_subject(cx, scene))
                    .related_parts(parts)
                    .message(format!(
                        "no note on the sheet gives a number or names a calculated part: {}",
                        list.join("; ")
                    ))
                    .fix("add a note with the formula and its result, or the reason for the value")
                    .candidate()
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw26));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fingerprints;

    #[test]
    fn quantities() {
        for t in [
            "Vout = 3.3 V",
            "Gain = 50",
            "Scaled to 3V3",
            "fc of 10kHz",
            "R1 is 4k7",
            "Trips at 5A.",
            "Load (0.5 W) on the board",
            "Within 1 %",
            "Gain 20 dB",
            "10 kohm over 4.7 kohm",
            "Drops 5 Ohms",
            "Set to 3.3VDC",
            "Swings 5 Vpp",
            "Filters 2.4 GHz",
            "Gain: 50",
            "Ratio 1:6",
        ] {
            assert!(gives_a_quantity(t), "{t}");
        }
        for t in [
            "Place the inductor close to pin 3",
            "16 channels",
            "2 of 4 fitted",
            "See the TLV9004 datasheet",
            "OE = high",
            "Note: see the datasheet",
            "3 dBus nodes",
            "",
        ] {
            assert!(!gives_a_quantity(t), "{t}");
        }
    }

    #[test]
    fn a_reference_or_a_pointer_explains() {
        assert!(explains("R1 and R2 set the output", &["R1"]));
        assert!(explains("See N4", &["R1"]));
        assert!(!explains("R10 is a jumper", &["R1"]));
    }

    #[test]
    fn fires_without_a_calculation() {
        assert_eq!(
            fingerprints(&Draw26, "draw-26_no_calculation"),
            ["DRAW-26:sheet /"]
        );
        assert!(fingerprints(&Draw26, "draw-26_calculation_noted").is_empty());
    }
}
