//! `ANA-5` Reference or bias input fed from a divider

use super::adc_levels::{Source, source};
use super::connected;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::divider::Divider;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::part_data::PartEntry;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ana5;

static META: CheckMeta = CheckMeta {
    id: "ANA-5",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "shift_max",
        default: 0.0005,
        unit: "V/V",
        doc: "the highest reference shift per volt of common mode, where the datasheet gives no source limit",
        choices: &[],
    }],
};

/// What the part data says about the source of a reference pin
enum Limit {
    /// The highest resistance the datasheet allows
    Source(f64),
    /// The resistance from the pin to each input, which carries the common-mode voltage to it
    ToInput(f64),
}

impl Check for Ana5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The reference pins of the parts with a limit or a resistance for them in the part data, on the tap of a divider
    /// that nothing buffers
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let Some(limit) = limit(entry) else {
                continue;
            };
            let mut nets: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
            for pin in cx
                .pins()
                .of_part(cx.view(), *part, |u| u == PinUse::Reference)
            {
                if let Some(net) = connected(cx, Some(pin)) {
                    nets.entry(net).or_default().push(pin);
                }
            }
            out.extend(
                nets.iter()
                    .filter_map(|(net, pins)| unbuffered(cx, *part, entry, &limit, *net, pins)),
            );
        }
        out
    }
}

fn limit(entry: &PartEntry) -> Option<Limit> {
    let figures = &entry.data.figures;
    let allowed = figures.get("ref_source_ohms").and_then(|f| f.max);
    allowed.map(Limit::Source).or_else(|| {
        let ohms = figures.get("ref_ohms")?;
        ohms.min.or(ohms.typ).map(Limit::ToInput)
    })
}

/// The finding on reference pins on the tap `net` of a divider with too high a resistance
fn unbuffered(
    cx: &Ctx,
    part: PartId,
    entry: &PartEntry,
    limit: &Limit,
    net: NetId,
    pins: &[PinId],
) -> Option<Finding> {
    if cx.power().is_ground(net)
        || !cx.feeds().sources_on(net).is_empty()
        || source(cx, &[net], pins, net) != Source::Resistors
    {
        return None;
    }
    let divider = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net)?;
    let ohms = divider.source_ohms();
    let (figure, name, effect) = match *limit {
        Limit::Source(allowed) => {
            if ohms <= allowed {
                return None;
            }
            let effect = format!(
                "above the {} that the datasheet allows",
                format_si(allowed, Unit::Ohm)
            );
            (allowed, "highest reference source resistance", effect)
        }
        Limit::ToInput(inner) => {
            let shift = ohms / inner;
            if shift <= cx.param(&META, "shift_max") {
                return None;
            }
            let effect = format!(
                "which moves it by {} or more for each volt of common mode",
                format_si(shift, Unit::Volt)
            );
            (inner, "resistance from reference to input", effect)
        }
    };
    let b = cx.board();
    Some(
        cx.finding(&META)
            .part(part)
            .net(net)
            .related_pins(pins.iter().copied())
            .related_parts(divider.parts())
            .message(format!(
                "{} takes its reference from the divider of {} with {}, {effect}",
                pin_list(cx, pins),
                designators(cx, divider.parts()),
                format_si(ohms, Unit::Ohm)
            ))
            .fact(
                format!("{} {name}", b.part(part).designator),
                format_si(figure, Unit::Ohm),
                Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                },
            )
            .input("source resistance", ohms)
            .input(name, figure)
            .fix("an op-amp follower after the divider, or a reference IC")
            .build(),
    )
}

inventory::submit!(Registered(&Ana5));

#[cfg(test)]
mod tests {
    #[test]
    fn dividers_on_reference_pins() {
        // 5 kΩ into an INA199, 500 Ω into an INA826. Right: 50 Ω into an INA199, a follower after the divider, and a
        // reference on ground
        let found = crate::testing::fingerprints(&super::Ana5, "ana-5_reference_divider");
        assert_eq!(
            found,
            [
                "ANA-5:net /MID_LIMIT|part U2",
                "ANA-5:net /MID_SHIFT|part U1"
            ],
            "{found:?}"
        );
    }
}
