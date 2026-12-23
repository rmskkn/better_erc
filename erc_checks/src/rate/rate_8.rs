//! `RATE-8` Parts not specified for the ambient temperatures of the product

use super::rate_11_supply::part_number;
use crate::component::{dielectric, fitted_sorted};
use crate::losses::datasheet;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::passive::PassiveParam;
use erc_model::{PartId, Provenance};
use std::collections::BTreeMap;

pub struct Rate8;

static META: CheckMeta = CheckMeta {
    id: "RATE-8",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Project("intent.ambient"),
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rate8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted part with an ambient range in the part data, and each class 2 or 3 ceramic capacitor by its
    /// dielectric code: the range against the ambient temperatures the project states. One finding per part number or
    /// dielectric.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(ambient) = cx.config().intent.ambient else {
            return Vec::new();
        };
        let mut narrow: BTreeMap<String, (Range, Vec<PartId>)> = BTreeMap::new();
        for part in fitted_sorted(cx) {
            for (name, range) in ranges(cx, part) {
                if range.min <= ambient.0 && range.max >= ambient.1 {
                    continue;
                }
                let parts = &mut narrow.entry(name).or_insert((range, Vec::new())).1;
                if !parts.contains(&part) {
                    parts.push(part);
                }
            }
        }
        narrow
            .into_iter()
            .map(|(name, (range, parts))| finding(cx, ambient, &name, &range, &parts))
            .collect()
    }
}

/// The temperatures something is specified for, °C
struct Range {
    min: f64,
    max: f64,
    source: Provenance,
}

/// The ranges that count for a part, by what states them: a part number, or the dielectric code of each order code
fn ranges(cx: &Ctx, part: PartId) -> Vec<(String, Range)> {
    if cx.classes().get(part).is_capacitor() {
        let Some(passive) = cx.passive_tech().get(part) else {
            return Vec::new();
        };
        return passive
            .each(PassiveParam::Dielectric)
            .into_iter()
            .flatten()
            .filter_map(|stated| {
                let code = stated.value().word()?;
                let (min, max) = dielectric::temperatures(code)?;
                let source = stated.fact.source.clone();
                Some((code.to_owned(), Range { min, max, source }))
            })
            .collect();
    }
    let stated = || {
        let figure = cx
            .part_data()
            .get(part)?
            .data
            .figures
            .get("ambient_range")?;
        let range = Range {
            min: figure.min?,
            max: figure.max?,
            source: datasheet(figure),
        };
        Some((part_number(cx, part).to_owned(), range))
    };
    stated().into_iter().collect()
}

fn finding(cx: &Ctx, ambient: (f64, f64), name: &str, range: &Range, parts: &[PartId]) -> Finding {
    let span = |min: f64, max: f64| format!("{min} °C to {max} °C");
    let (own, product) = (span(range.min, range.max), span(ambient.0, ambient.1));
    let verb = if parts.len() > 1 { "are" } else { "is" };
    cx.finding(&META)
        .parts(parts.iter().copied())
        .message(format!(
            "{} ({name}) {verb} specified for {own}, and the board has to work at {product}",
            designators(cx, parts.iter().copied()),
        ))
        .fact(
            format!("{name} temperature range"),
            &own,
            range.source.clone(),
        )
        .fact(
            "ambient",
            &product,
            Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: "intent.ambient".to_owned(),
            },
        )
        .input(format!("{name} range"), &own)
        .input("ambient", &product)
        .fix("a part of a grade that covers the product's range, for a capacitor X7R or better")
        .build()
}

inventory::submit!(Registered(&Rate8));

#[cfg(test)]
mod tests {
    use super::Rate8;
    use crate::testing::{fingerprints_with, with_project};

    const SCH: &str = "rate-8_temperature_ranges";

    #[test]
    fn parts_that_narrow_the_range() {
        // For -40 °C to 95 °C: U1 (0 °C to 70 °C), U3 (-40 °C to 85 °C), C1 and C2 (X5R), C4 (Y5V). Right or not judged:
        // U2 (-40 °C to 105 °C), U4 (no range in the part data), C3 (X7R), C5 (C0G)
        let found = fingerprints_with(&Rate8, SCH, &with_project(SCH));
        assert_eq!(
            found,
            [
                "RATE-8:part C1|part C2",
                "RATE-8:part C4",
                "RATE-8:part U1",
                "RATE-8:part U3",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_room_temperature_product() {
        let mut opts = with_project(SCH);
        opts.config.intent.ambient = Some((5.0, 40.0));
        let found = fingerprints_with(&Rate8, SCH, &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
