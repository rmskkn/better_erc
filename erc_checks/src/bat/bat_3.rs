//! `BAT-3` Charger without power path while the system load sits on the battery

use super::lithium::{BATTERY_PINS, chargers, wired};
use super::pin_net::held;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::{NetId, PartId};
use std::collections::BTreeSet;

pub struct Bat3;

static META: CheckMeta = CheckMeta {
    id: "BAT-3",
    category: "BAT",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// The names of a charger's system output
const SYSTEM_PINS: &[&str] = &["SYS", "VSYS", "SYSTEM", "PMID"];
/// The names of an output that is the system's on a charger with a battery pin beside it
const OUTPUT_PINS: &[&str] = &["OUT", "VOUT"];

impl Check for Bat3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The chargers without a system output whose battery net also supplies a regulator that is always on, or an MCU
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        chargers(cx)
            .into_iter()
            .filter(|(part, _)| !has_power_path(cx, *part))
            .filter_map(|(part, battery)| {
                let loads = loads(cx, part, battery);
                (!loads.is_empty()).then(|| finding(cx, part, battery, &loads))
            })
            .collect()
    }
}

/// Whether a charger supplies the system from a pin of its own
fn has_power_path(cx: &Ctx, part: PartId) -> bool {
    let has = |names: &[&str]| {
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        !named_pins(cx.view(), part, &names).is_empty()
    };
    has(SYSTEM_PINS) || (has(OUTPUT_PINS) && has(BATTERY_PINS))
}

/// The regulators and programmable parts that draw from the battery net while the charger works
fn loads(cx: &Ctx, charger: PartId, battery: NetId) -> BTreeSet<PartId> {
    let nets = wired(cx, [battery]);
    let tree = cx.power_tree();
    let regulators = tree
        .converters
        .iter()
        .filter(|c| !matches!(c.kind, ConverterKind::Charger | ConverterKind::LoadSwitch))
        .filter(|c| c.power_input.is_some_and(|n| nets.contains(&n)) && always_on(cx, c, &nets))
        .map(|c| c.part);
    let programmable = nets
        .iter()
        .filter_map(|n| tree.loads.get(n))
        .flatten()
        .map(|p| cx.board().pin(*p).part)
        .filter(|p| cx.classes().get(*p).is_programmable());
    regulators
        .chain(programmable)
        .filter(|p| *p != charger)
        .collect()
}

/// Whether nothing can turn a converter off: it has no enable, or only the battery holds the enable
fn always_on(cx: &Ctx, converter: &Converter, battery: &BTreeSet<NetId>) -> bool {
    let Some(enable) = converter.enable else {
        return true;
    };
    let on_battery = |n: NetId| battery.contains(&n);
    let high = cx.pins().what(enable).and_then(PinUse::runs_high) == Some(true);
    high && held(cx, enable, &on_battery).is_some_and(|h| {
        let leads_to = |end: &dyn Fn(NetId) -> bool| h.resistors.iter().any(|(_, _, n)| end(*n));
        h.nets.iter().any(|n| on_battery(*n))
            || leads_to(&on_battery) && !leads_to(&|n| !on_battery(n) && !cx.power().is_ground(n))
    })
}

fn finding(cx: &Ctx, charger: PartId, battery: NetId, loads: &BTreeSet<PartId>) -> Finding {
    let b = cx.board();
    let who = &b.part(charger).designator;
    let names = designators(cx, loads.iter().copied());
    let run = if loads.len() == 1 { "runs" } else { "run" };
    cx.finding(&META)
        .part(charger)
        .net(battery)
        .related_parts(loads.iter().copied())
        .message(format!(
            "{names} {run} from {}, which {who} charges without a power path: {who} measures the load with the charge current and may never end the charge",
            b.net(battery).name
        ))
        .input("loads", &names)
        .fix("a charger with a power path, or a PMOS and a Schottky diode that move the load to the input supply while it is present")
        .build()
}

inventory::submit!(Registered(&Bat3));

#[cfg(test)]
mod tests {
    #[test]
    fn loads_on_the_battery() {
        // U1 with a regulator, U3 with one behind a fuse and an MCU. Right: U6 (a PMOS and a diode share the load),
        // U8 (a charger with power path), U10 (its regulator is switched by an MCU), U13 (only a divider)
        let found = crate::testing::fingerprints(&super::Bat3, "bat-3_load_on_battery");
        assert_eq!(
            found,
            ["BAT-3:net /BAT_A|part U1", "BAT-3:net /BAT_B|part U3"],
            "{found:?}"
        );
    }
}
