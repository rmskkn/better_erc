//! `LIB-5` Pins missing or duplicated against the package

use super::lib_13_nets::repeated_pins;
use crate::meta::*;
use crate::package_pins::PackagePins;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{NetId, PartId, PinDef, PinId, SymbolDef};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib5;

static META: CheckMeta = CheckMeta {
    id: "LIB-5",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// How many numbers a message lists before it counts the rest
const NUMBERS_MAX: usize = 8;

/// `3, 4 and 7`, or `3, 4, ... and 12 more`
fn numbers(list: &[u32]) -> String {
    let mut shown: Vec<String> = list
        .iter()
        .take(NUMBERS_MAX)
        .map(ToString::to_string)
        .collect();
    let more = list.len().saturating_sub(NUMBERS_MAX);
    if more > 0 {
        shown.push(format!("{more} more"));
    }
    and_list(&shown)
}

/// A finding in the making: what is wrong, and the pins that show it
#[derive(Default)]
struct Faults {
    said: Vec<String>,
    pins: Vec<PinId>,
}

/// The numbers of the symbol's pins, unplaced units included; `None` when an unplaced unit has stacked numbers
/// (`[1,2]`), which only placing it takes apart
fn pin_numbers<'b>(cx: &'b Ctx, part: PartId) -> Option<BTreeSet<&'b str>> {
    let b = cx.board();
    let p = b.part(part);
    let mut all: BTreeSet<&str> = p.pins.iter().map(|q| b.pin(*q).number.as_str()).collect();
    if let Some(symbol) = p.symbol {
        let placed = |unit: u32| unit == 0 || p.units.iter().any(|u| u.unit == unit);
        for def in &b.symbols[symbol.index()].pins {
            if !def.number.starts_with('[') {
                all.insert(&def.number);
            } else if !placed(def.unit) {
                return None;
            }
        }
    }
    Some(all)
}

/// The symbol's numbers against the leads and pads of its package
fn against_package(cx: &Ctx, part: PartId, package: PackagePins, faults: &mut Faults) {
    let Some(all) = pin_numbers(cx, part) else {
        return;
    };
    let numeric: BTreeSet<u32> = all.iter().filter_map(|n| n.parse().ok()).collect();
    let leads = 1..=package.leads;
    // A symbol numbered in another way (`A1`) cannot be compared
    if !numeric.iter().any(|n| leads.contains(n)) {
        return;
    }
    let missing: Vec<u32> = leads.filter(|n| !numeric.contains(n)).collect();
    if !missing.is_empty() {
        let pins = if missing.len() == 1 { "pin" } else { "pins" };
        faults
            .said
            .push(format!("the symbol has no {pins} {}", numbers(&missing)));
    }
    let named = all.iter().filter(|n| n.parse::<u32>().is_err()).count();
    let above: Vec<u32> = numeric.range(package.leads + 1..).copied().collect();
    if named + above.len() < package.pads as usize {
        faults
            .said
            .push("the symbol has no pin for the exposed pad".to_owned());
    }
    // One number above the leads may be a pad the footprint's name leaves out
    let last = package.leads + package.pads.max(1);
    if above.iter().any(|n| *n > last) {
        let beyond: Vec<u32> = above
            .into_iter()
            .filter(|n| *n > package.leads + package.pads)
            .collect();
        let pins = if beyond.len() == 1 { "pin" } else { "pins" };
        faults
            .said
            .push(format!("the package has no {pins} {}", numbers(&beyond)));
        let b = cx.board();
        for number in &beyond {
            faults
                .pins
                .extend(b.pins_by_number(part, &number.to_string()));
        }
    }
}

/// The names of each number the symbol draws twice under different names, in one body style
fn two_names(def: &SymbolDef) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut out: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    if def.duplicate_pins_are_jumpers {
        return out;
    }
    let named = |p: &&PinDef| !p.name.is_empty() && p.name != "~";
    let pins: Vec<&PinDef> = def.pins.iter().filter(named).collect();
    for (i, a) in pins.iter().enumerate() {
        for b in &pins[i + 1..] {
            let together = a.body_style == b.body_style || a.body_style == 0 || b.body_style == 0;
            if together && a.number == b.number && !a.name.eq_ignore_ascii_case(&b.name) {
                let names = out.entry(a.number.as_str()).or_default();
                names.extend([a.name.as_str(), b.name.as_str()]);
            }
        }
    }
    out
}

/// The pin numbers whose drawings are on different nets, which LIB-13 (in several units) and LIB-16 (in one, with the
/// footprint on the board) report
fn on_two_nets(cx: &Ctx, on_board: &BTreeSet<PartId>) -> BTreeSet<(PartId, String)> {
    repeated_pins(cx)
        .into_iter()
        .filter(|twice| {
            let nets: BTreeSet<NetId> = twice.nets.iter().map(|n| n.net).collect();
            let units: BTreeSet<u32> = twice.nets.iter().map(|n| n.unit).collect();
            nets.len() > 1 && (units.len() > 1 || on_board.contains(&twice.part))
        })
        .map(|twice| (twice.part, twice.number))
        .collect()
}

impl Check for Lib5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The symbols of fitted ICs: their pin numbers against the count in the footprint's name, and one number under
    /// two names; one finding per part. With the footprint on the board, LIB-16 compares the numbers with its pads.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let on_board: BTreeSet<PartId> = b
            .layout
            .iter()
            .flat_map(|layout| &layout.footprints)
            .filter(|f| !f.pads.is_empty())
            .filter_map(|f| f.part)
            .collect();
        let elsewhere = on_two_nets(cx, &on_board);
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_ic() {
                continue;
            }
            let mut faults = Faults::default();
            let footprint = cx.view().field_fact(part, "Footprint");
            let package = footprint
                .filter(|_| !on_board.contains(&part))
                .and_then(|f| PackagePins::of_footprint(&f.value));
            if let Some(package) = package {
                against_package(cx, part, package, &mut faults);
            }
            let def = b.part(part).symbol.map(|s| &b.symbols[s.index()]);
            for (number, names) in def.map(two_names).unwrap_or_default() {
                if elsewhere.contains(&(part, number.to_owned())) {
                    continue;
                }
                let names: Vec<&str> = names.into_iter().collect();
                faults.said.push(format!(
                    "the symbol uses number {number} for {}",
                    and_list(&names)
                ));
                faults.pins.extend(b.pins_by_number(part, number));
            }
            if faults.said.is_empty() {
                continue;
            }
            let mut f = cx
                .finding(&META)
                .part(part)
                .pins(faults.pins)
                .message(format!(
                    "{}: {}",
                    b.part(part).designator,
                    faults.said.join("; ")
                ));
            if let Some(footprint) = footprint {
                f = f.fact("footprint", &footprint.value, footprint.source.clone());
            }
            out.push(
                f.fix(
                    "draw the symbol from the datasheet's pin table for this package; number an exposed pad one above \
                     the last lead",
                )
                .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lib5));

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_against_the_package() {
        // U1: no pin for the exposed pad; U2: no pin 8; U3: numbers for eight leads on a five-lead package; U4: one
        // number for two functions. Right: U5 with a pin for its pad, U6 with eight pins on SOIC-8, U7 on a package
        // with leads left out
        let found = crate::testing::fingerprints(&super::Lib5, "lib-5_pin_counts");
        assert_eq!(
            found,
            [
                "LIB-5:part U1",
                "LIB-5:part U2",
                "LIB-5:part U3|pin U3.6|pin U3.7|pin U3.8",
                "LIB-5:part U4|pin U4.7",
            ],
            "{found:?}"
        );
    }
}
