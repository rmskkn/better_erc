//! `LIB-1` Symbol pin names differ from the same part elsewhere in the database

use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::names::active_low;
use erc_model::part_data::{OtherPin, OtherPinout};
use erc_model::{Board, PartId, PinId, Provenance, natural_cmp};
use erc_parts::mpn::mpns;
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib1;

static META: CheckMeta = CheckMeta {
    id: "LIB-1",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph],
    overlaps: &[],
    params: &[],
};

/// How many pins a message names before it counts the rest
const NAMED_MAX: usize = 6;

/// ` and 3 more` for the items a message leaves out
fn more(count: usize) -> String {
    match count.saturating_sub(NAMED_MAX) {
        0 => String::new(),
        rest => format!(" and {rest} more"),
    }
}

/// The functions a pin name states, without case, separators and active-low marks: `EN/UVLO` has two, `PC14-OSC32_IN`
/// also the port. A name that only repeats a number (`1`, `Pin_1`) states none.
fn functions(name: &str) -> BTreeSet<String> {
    name.split(['/', '(', '[', ','])
        .flat_map(|f| [Some(f), f.split_once('-').map(|(port, _)| port)])
        .flatten()
        .map(|f| {
            let f = f.trim().trim_end_matches([')', ']']);
            let base = active_low(f).map_or_else(|| f.to_owned(), |low| low.base);
            base.to_uppercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-'))
                .collect::<String>()
        })
        .filter(|f| {
            let rest = f.strip_prefix("PIN").unwrap_or(f);
            !rest.bytes().all(|c| c.is_ascii_digit())
        })
        .collect()
}

/// The pin numbers of a part with their names, in order
type Pinout = Vec<(String, String)>;

fn pinout(b: &Board, part: PartId) -> Pinout {
    let mut pins: Pinout = b
        .part(part)
        .pins
        .iter()
        .map(|pin| (b.pin(*pin).number.clone(), b.pin(*pin).name.clone()))
        .collect();
    pins.sort_by(|x, y| natural_cmp(&x.0, &y.0).then_with(|| x.1.cmp(&y.1)));
    pins.dedup();
    pins
}

/// The pin numbers two pinouts share under names without a common function
fn differing(one: &Pinout, other: &Pinout) -> Vec<String> {
    one.iter()
        .filter(|(number, name)| {
            let here = functions(name);
            let mut there = other
                .iter()
                .filter(|(n, _)| n == number)
                .map(|(_, name)| functions(name))
                .peekable();
            !here.is_empty()
                && there.peek().is_some()
                && there.all(|f| !f.is_empty() && f.is_disjoint(&here))
        })
        .map(|(number, _)| number.clone())
        .collect()
}

/// Parts of one part number drawn with two pinouts
#[derive(Default)]
struct Drawn {
    numbers: BTreeSet<String>,
    one: BTreeSet<PartId>,
    other: BTreeSet<PartId>,
}

/// The pairs of pinouts that one part number is drawn with
fn drawn_twice(cx: &Ctx) -> BTreeMap<(Pinout, Pinout), Drawn> {
    let b = cx.board();
    let mut by_number: BTreeMap<String, BTreeMap<Pinout, BTreeSet<PartId>>> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        for (_, number) in mpns(cx.view(), part) {
            // A placeholder (`-`, `TBD`) is no part number
            if number.bytes().any(|c| c.is_ascii_digit()) {
                by_number
                    .entry(number.trim().to_uppercase())
                    .or_default()
                    .entry(pinout(b, part))
                    .or_default()
                    .insert(part);
            }
        }
    }
    let mut pairs: BTreeMap<(Pinout, Pinout), Drawn> = BTreeMap::new();
    for (number, pinouts) in by_number {
        let pinouts: Vec<(Pinout, BTreeSet<PartId>)> = pinouts.into_iter().collect();
        for (i, (one, ones)) in pinouts.iter().enumerate() {
            for (other, others) in &pinouts[i + 1..] {
                let drawn = pairs.entry((one.clone(), other.clone())).or_default();
                drawn.numbers.insert(number.clone());
                drawn.one.extend(ones);
                drawn.other.extend(others);
            }
        }
    }
    pairs
}

/// The finding of a part number whose two symbols name the same pin numbers differently
fn two_symbols(cx: &Ctx, pinouts: &(Pinout, Pinout), drawn: &Drawn) -> Option<Finding> {
    let b = cx.board();
    let numbers = differing(&pinouts.0, &pinouts.1);
    if numbers.is_empty() {
        return None;
    }
    let (one, other) = (*drawn.one.first()?, *drawn.other.first()?);
    let pairs: Vec<[PinId; 2]> = numbers
        .iter()
        .filter_map(|n| {
            Some([
                b.pins_by_number(one, n).next()?,
                b.pins_by_number(other, n).next()?,
            ])
        })
        .collect();
    let named = &pairs[..pairs.len().min(NAMED_MAX)];
    let differ: Vec<String> = named.iter().map(|pins| pin_list(cx, pins)).collect();
    let parts = || drawn.one.iter().chain(&drawn.other).copied();
    let mpns: Vec<&str> = drawn.numbers.iter().map(String::as_str).collect();
    let mut finding = cx
        .finding(&META)
        .parts(parts())
        .related_pins(named.iter().flatten().copied())
        .message(format!(
            "{} are one part ({}) drawn with symbols that name its pins differently: {}{}",
            designators(cx, parts()),
            mpns.join(", "),
            differ.join("; "),
            more(pairs.len())
        ))
        .input("part_number", mpns.join(", "))
        .fix("use one symbol for the part, with the pin names of its datasheet");
    for pin in pairs.iter().flatten() {
        finding = finding.input(b.pin_name(*pin), &b.pin(*pin).name);
    }
    Some(finding.build())
}

/// What a package has at the pins of one part number: `no GPIO at U1.30 (PC6)`, `PA8 at U1.18 (PA7)`
fn elsewhere(cx: &Ctx, pins: &[OtherPin]) -> String {
    let named = &pins[..pins.len().min(NAMED_MAX)];
    let mut by_function: BTreeMap<Option<&str>, Vec<PinId>> = BTreeMap::new();
    for p in named {
        by_function.entry(p.has.as_deref()).or_default().push(p.pin);
    }
    let said: Vec<String> = by_function
        .iter()
        .map(|(has, at)| format!("{} at {}", has.unwrap_or("no GPIO"), pin_list(cx, at)))
        .collect();
    format!("{}{}", and_list(&said), more(pins.len()))
}

/// The finding of an MCU whose part numbers do not have the symbol's pinout
fn other_package(cx: &Ctx, part: PartId, pinouts: &[&OtherPinout]) -> Finding {
    let mut by_pins: BTreeMap<&[OtherPin], Vec<&str>> = BTreeMap::new();
    for p in pinouts {
        by_pins.entry(&p.pins).or_default().push(&p.number);
    }
    let said: Vec<String> = by_pins
        .iter()
        .map(|(pins, numbers)| format!("{} has {}", numbers.join(", "), elsewhere(cx, pins)))
        .collect();
    let named = by_pins
        .keys()
        .flat_map(|pins| pins.iter().take(NAMED_MAX))
        .map(|p| p.pin);
    let source = Provenance::Vendor {
        name: "MCU pin data".to_owned(),
    };
    let mut finding = cx
        .finding(&META)
        .part(part)
        .related_pins(named)
        .message(format!(
            "The symbol of {} does not have the pinout of its part number: {}",
            cx.board().part(part).designator,
            said.join("; ")
        ))
        .fix(
            "give the part a symbol of that part number, or take the part number out of its fields",
        );
    for p in pinouts {
        finding = finding.input("part_number", &p.number).fact(
            &p.number,
            elsewhere(cx, &p.pins),
            source.clone(),
        );
    }
    finding.build()
}

impl Check for Lib1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted parts that share a part number and are drawn with different symbols: the pin numbers whose names have
    /// no function in common, one finding per pair of symbols. And each MCU the vendor's pin data covers: the GPIOs
    /// the symbol names at pin numbers where the package of one of its part numbers has something else.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out: Vec<Finding> = drawn_twice(cx)
            .iter()
            .filter_map(|(pinouts, drawn)| two_symbols(cx, pinouts, drawn))
            .collect();
        let mut by_part: BTreeMap<PartId, Vec<&OtherPinout>> = BTreeMap::new();
        for p in &cx.mcu_pins().other_pinouts {
            by_part.entry(p.part).or_default().push(p);
        }
        out.extend(
            by_part
                .into_iter()
                .map(|(part, pinouts)| other_package(cx, part, &pinouts)),
        );
        out
    }
}

inventory::submit!(Registered(&Lib1));

#[cfg(test)]
mod tests {
    use super::functions;

    // U1, U2: one part number, pin 3 PG and PGOOD. U3, U4: one part number, names that differ in case, an
    // active-low mark and an added function only (right). U5: the symbol of the standard pinout with a part number of
    // the N pinout beside it. U6: the same symbol with the standard part number (right). U7: a symbol that names
    // both pinouts (right).
    #[test]
    fn pin_names() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib1, "lib-1_pin_names"),
            ["LIB-1:part U1|part U2", "LIB-1:part U5"]
        );
    }

    #[test]
    fn functions_of_names() {
        let common = |a: &str, b: &str| !functions(a).is_disjoint(&functions(b));
        assert!(common("EN", "en/UVLO"));
        assert!(common("~{RST}", "RST_N"));
        assert!(common("PC14", "PC14-OSC32_IN"));
        assert!(!common("PG", "PGOOD"));
        assert!(!common("IN+", "IN-"));
        assert!(functions("Pin_1").is_empty() && functions("7").is_empty());
        assert!(functions("~").is_empty());
    }
}
