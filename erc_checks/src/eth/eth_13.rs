//! `ETH-13` Magnetics not rated for the design

use super::eth_ports::{carries_supply, joined, pads};
use super::eth_straps::datasheet;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::PartEntry;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use erc_parts::db::entries_of;
use erc_parts::mpn::mpns;
use std::collections::BTreeSet;
use std::f64::consts::SQRT_2;

pub struct Eth13;

static META: CheckMeta = CheckMeta {
    id: "ETH-13",
    category: "ETH",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "min_isolation",
        default: 1500.0,
        unit: "V",
        doc: "least RMS voltage the magnetics isolate for one minute; a DC rating is compared with its peak",
        choices: &[],
    }],
};

/// A part number the design allows for the magnetics, with its data
struct Choice {
    number: String,
    entry: PartEntry,
}

impl Check for Eth13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every part number of the magnetics that the part database describes: an isolation voltage below the setting,
    /// and no PoE rating on a part whose cable-side centre taps lead to the inputs of a powered device controller
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let powered = powered_nets(cx);
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let choices = choices(cx, part);
            out.extend(choices.iter().filter_map(|c| low_isolation(cx, part, c)));
            let fed: Vec<PinId> = choices
                .iter()
                .filter_map(|c| c.entry.data.magnetics.as_ref())
                .flat_map(|m| pads(cx, part, &m.cable_taps))
                .filter(|p| cx.board().pin(*p).net.is_some_and(|n| powered.contains(&n)))
                .collect::<BTreeSet<PinId>>()
                .into_iter()
                .collect();
            if !fed.is_empty() {
                let unrated = choices
                    .iter()
                    .filter_map(|c| without_poe(cx, part, c, &fed));
                out.extend(unrated);
            }
        }
        out
    }
}

/// The part numbers of a transformer or a connector with data on magnetics, one for each entry; the entry the part
/// itself has when none is among its MPNs
fn choices(cx: &Ctx, part: PartId) -> Vec<Choice> {
    let class = cx.classes().get(part);
    let own = cx.part_data().get(part);
    let known = own.is_some_and(|e| e.data.magnetics.is_some());
    if !known && class != PartClass::Transformer && !class.is_connector() {
        return Vec::new();
    }
    let numbers: Vec<&str> = mpns(cx.view(), part).into_iter().map(|(_, n)| n).collect();
    let mut out: Vec<Choice> = numbers
        .iter()
        .zip(entries_of(&cx.config().part_files, &numbers))
        .filter_map(|(number, entry)| {
            Some(Choice {
                number: (*number).to_owned(),
                entry: entry?,
            })
        })
        .collect();
    if out.is_empty()
        && let Some(entry) = own
    {
        out.push(Choice {
            number: entry.entry.clone(),
            entry: entry.clone(),
        });
    }
    let mut seen = BTreeSet::new();
    out.retain(|c| c.entry.data.magnetics.is_some() && seen.insert(c.entry.entry.clone()));
    out
}

/// The nets that rectifiers, windings and beads join to the inputs of a powered device controller
fn powered_nets(cx: &Ctx) -> BTreeSet<NetId> {
    let b = cx.board();
    let mut out = BTreeSet::new();
    for (part, entry) in &cx.part_data().entries {
        let Some(device) = &entry.data.powered_device else {
            continue;
        };
        if !cx.fitted(*part) {
            continue;
        }
        for name in &device.inputs {
            for pin in named_pins(cx.view(), *part, std::slice::from_ref(name)) {
                let Some(net) = b.pin(pin).net else {
                    continue;
                };
                out.extend(joined(
                    cx,
                    net,
                    |e| carries_supply(e) || matches!(e.element, Element::Diode),
                    |_| false,
                ));
            }
        }
    }
    out
}

/// `1.5 kV RMS`
fn volts(value: f64, dc: bool) -> String {
    let kind = if dc { "DC" } else { "RMS" };
    format!("{} {kind}", format_si(value, Unit::Volt))
}

fn low_isolation(cx: &Ctx, part: PartId, choice: &Choice) -> Option<Finding> {
    let figures = &choice.entry.data.figures;
    let (figure, dc) = figures
        .get("isolation_rms")
        .map(|f| (f, false))
        .or_else(|| Some((figures.get("isolation_dc")?, true)))?;
    let rated = figure.max?;
    let rms = cx.param(&META, "min_isolation");
    let least = if dc { rms * SQRT_2 } else { rms };
    if rated >= least {
        return None;
    }
    Some(
        cx.finding(&META)
            .part(part)
            .key(format!("isolation {}", choice.number))
            .message(format!(
                "Ethernet magnetics {} ({}): isolation of {}, below {}",
                designators(cx, [part]),
                choice.number,
                volts(rated, dc),
                volts(least, dc)
            ))
            .fact("isolation", volts(rated, dc), datasheet(&figure.doc))
            .fact(
                "least isolation",
                volts(rms, false),
                cx.param_source(&META, "min_isolation"),
            )
            .input("isolation", rated)
            .input("min_isolation", rms)
            .fix("magnetics that isolate the voltage the design needs")
            .build(),
    )
}

fn without_poe(cx: &Ctx, part: PartId, choice: &Choice, fed: &[PinId]) -> Option<Finding> {
    let data = choice.entry.data.magnetics.as_ref()?;
    if data.poe {
        return None;
    }
    Some(
        cx.finding(&META)
            .part(part)
            .key(format!("poe {}", choice.number))
            .related_pins(fed.iter().copied())
            .message(format!(
                "Ethernet magnetics {} ({}): the current of power over Ethernet flows through {}, and the datasheet gives no rating for it",
                designators(cx, [part]),
                choice.number,
                pin_list(cx, fed)
            ))
            .fact("PoE rating", "none", datasheet(&data.doc))
            .fix("magnetics rated for power over Ethernet, with the same pinout")
            .build(),
    )
}

inventory::submit!(Registered(&Eth13));

#[cfg(test)]
mod tests {
    #[test]
    fn ratings() {
        // The project asks for 1.55 kV RMS, which only the jacks with 2.25 kV DC isolate. Without a PoE rating in the
        // path of PoE: T1, and the second part number of J2. T2 has none either, but carries no PoE.
        let found = crate::testing::fingerprints(&super::Eth13, "eth-13_magnetics_ratings");
        assert_eq!(
            found,
            [
                "ETH-13:part J2",
                "ETH-13:part T1",
                "ETH-13:part T1",
                "ETH-13:part T2",
                "ETH-13:part T3",
            ],
            "{found:?}"
        );
    }
}
