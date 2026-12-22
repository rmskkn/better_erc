//! `ANA-1` ADC input from a high-impedance source without a buffer

use super::adc_levels::{Source, may_be_analog, source, stated_analog};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::divider::{Divider, dividers};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::PartEntry;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana1;

static META: CheckMeta = CheckMeta {
    id: "ANA-1",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "reservoir_ratio",
        default: 1000.0,
        unit: "",
        doc: "the least capacitance at the pin that serves as a reservoir, in sampling capacitances of the ADC",
        choices: &[],
    }],
};

/// ADC pins of one part that see the same resistance
#[derive(Default)]
struct Group {
    pins: BTreeSet<PinId>,
    nets: BTreeSet<NetId>,
    resistors: BTreeSet<PartId>,
    ohms: f64,
    /// Whether the schematic says of every pin that it is an analog input
    stated: bool,
}

impl Check for Ana1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The ADC pins of the MCUs with a source resistance limit in the part data, on the tap of a divider or behind a
    /// series resistor from it, against the resistance they see
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut groups: BTreeMap<(PartId, String), Group> = BTreeMap::new();
        for divider in dividers(cx.view(), cx.classes(), cx.values(), cx.power()) {
            let tap = (divider.tap, 0.0, Vec::<PartId>::new());
            let behind = divider.branches.iter().map(|leg| {
                (
                    leg.end,
                    leg.ohms(),
                    leg.resistors().map(|r| r.part).collect(),
                )
            });
            for (net, series, resistors) in std::iter::once(tap).chain(behind) {
                read(cx, &divider, net, series, &resistors, &mut groups);
            }
        }
        groups
            .iter()
            .filter_map(|((part, _), group)| finding(cx, *part, group))
            .collect()
    }
}

/// Adds the ADC pins on `net`, `series` ohms behind the tap over `resistors`, that see more than their part allows
fn read(
    cx: &Ctx,
    divider: &Divider,
    net: NetId,
    series: f64,
    resistors: &[PartId],
    groups: &mut BTreeMap<(PartId, String), Group>,
) {
    let b = cx.board();
    let mut readers: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if cx.fitted(part) && limit(cx, part).is_some() && may_be_analog(cx, pin) {
            readers.entry(part).or_default().push(pin);
        }
    }
    for (part, pins) in readers {
        let Some((entry, highest)) = limit(cx, part) else {
            continue;
        };
        if source(cx, &[divider.tap, net], &pins, net) != Source::Resistors
            || reservoir(cx, entry, net)
        {
            continue;
        }
        let stated = pins.iter().all(|pin| stated_analog(cx, *pin).is_some());
        // A divider below a logic output makes a logic level
        let top = divider.top.end;
        if !stated
            && !cx.power().is_power_net(top)
            && source(cx, &[top], &pins, net) == Source::Unknown
        {
            continue;
        }
        let ohms = if net != divider.tap && reservoir(cx, entry, divider.tap) {
            series
        } else {
            divider.source_ohms() + series
        };
        if ohms <= highest {
            continue;
        }
        let group = groups
            .entry((part, format_si(ohms, Unit::Ohm)))
            .or_insert_with(|| Group {
                ohms,
                stated: true,
                ..Group::default()
            });
        group.pins.extend(pins);
        group.nets.insert(net);
        group.resistors.extend(divider.parts());
        group.resistors.extend(resistors);
        group.stated &= stated;
    }
}

/// The figure of the highest source resistance of a part's ADC
const SOURCE_OHMS: &str = "adc_source_ohms";

/// The highest source resistance of a part's ADC, with the entry that gives it
fn limit<'c>(cx: &'c Ctx, part: PartId) -> Option<(&'c PartEntry, f64)> {
    let entry = cx.part_data().get(part)?;
    let ohms = entry.data.figures.get(SOURCE_OHMS)?.max?;
    Some((entry, ohms))
}

/// Whether the capacitors from `net` to a ground hold the level while the ADC samples. A capacitor counts when its
/// value or the ADC's sampling capacitance is not known.
fn reservoir(cx: &Ctx, entry: &PartEntry, net: NetId) -> bool {
    let values: Vec<Option<f64>> = cx
        .conduction()
        .edges_at(net)
        .filter(|edge| cx.power().is_ground(edge.far(net)))
        .filter_map(|edge| match edge.element {
            Element::Capacitor(farads) => Some(farads),
            _ => None,
        })
        .collect();
    let sampling = entry
        .data
        .figures
        .get("adc_sample_cap")
        .and_then(|f| f.typ.or(f.max));
    let (Some(known), Some(sampling)) = (values.iter().copied().sum::<Option<f64>>(), sampling)
    else {
        return !values.is_empty();
    };
    known >= sampling * cx.param(&META, "reservoir_ratio")
}

fn finding(cx: &Ctx, part: PartId, group: &Group) -> Option<Finding> {
    let b = cx.board();
    let (entry, highest) = limit(cx, part)?;
    // Its text names the conditions, such as the silicon revision
    let doc = &entry.data.figures.get(SOURCE_OHMS)?.doc;
    let pins: Vec<PinId> = group.pins.iter().copied().collect();
    let ohms = format_si(group.ohms, Unit::Ohm);
    let sees = if pins.len() == 1 { "sees" } else { "each see" };
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(group.nets.iter().copied())
        .related_pins(pins.iter().copied())
        .related_parts(group.resistors.iter().copied())
        .message(format!(
            "{} {sees} {ohms} through {}, above the {} that the datasheet allows for the ADC at 12 bits",
            pin_list(cx, &pins),
            designators(cx, group.resistors.iter().copied()),
            format_si(highest, Unit::Ohm)
        ))
        .fact(
            format!("{} highest source resistance", b.part(part).designator),
            format!("{} ({doc})", format_si(highest, Unit::Ohm)),
            Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        )
        .input("source resistance", group.ohms)
        .input("highest source resistance", highest)
        .fix("a capacitor to ground at the pin, an op-amp follower, or lower resistor values");
    if !group.stated {
        f = f.fact(
            format!("{} use", pin_list(cx, &pins)),
            "analog input",
            Provenance::Assumed {
                rule: "a divider on a pin with an ADC input is read by the ADC".to_owned(),
            },
        );
    }
    Some(f.build())
}

inventory::submit!(Registered(&Ana1));

#[cfg(test)]
mod tests {
    #[test]
    fn high_impedance_dividers() {
        // 90.9 kΩ on two pins, one with only 22 pF, and 105 kΩ over a series resistor. Right: 90.9 kΩ with 100 nF,
        // 909 Ω, 1 kΩ behind a capacitor on the tap, a follower between, and a divider below a logic output
        let found = crate::testing::fingerprints(&super::Ana1, "ana-1_adc_source_resistance");
        assert_eq!(
            found,
            [
                "ANA-1:net /BATTERY|net /BATTERY_22P|part U1",
                "ANA-1:net /SERIES_PIN|part U1"
            ],
            "{found:?}"
        );
    }
}
