//! `GND-6` Isolation rating vs the voltage the barrier must hold

use super::designators;
use super::gnd_5::{deliberate, rated_voltage, safety_rated};
use super::iso_spans::spanned_domains;
use super::isolation::Isolation;
use crate::losses::{about, datasheet};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;
use std::f64::consts::SQRT_2;

pub struct Gnd6;

/// The project's key for the voltage a barrier must hold
const REQUIRED: &str = "intent.isolation_voltage";

static META: CheckMeta = CheckMeta {
    id: "GND-6",
    category: "GND",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    // The part database is no need: capacitors state their rating on the part
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::Project(REQUIRED),
    ],
    overlaps: &[],
    params: &[],
};

/// The voltage a part holds between its two sides
struct Rating {
    volts: f64,
    /// Given as DC, to compare with the peak of the required voltage
    dc: bool,
    /// `None` for the voltage a capacitor states on the part
    source: Option<Provenance>,
}

impl Rating {
    /// The rating in the part database: the withstand voltage of an isolator, converter, transformer or Y capacitor
    fn of_data(cx: &Ctx, part: PartId) -> Option<Rating> {
        let figures = &cx.part_data().get(part)?.data.figures;
        let read = |key: &str, dc: bool| {
            let figure = figures.get(key)?;
            Some(Rating {
                volts: figure.max?,
                dc,
                source: Some(datasheet(figure)),
            })
        };
        read("isolation_rms", false).or_else(|| read("isolation_dc", true))
    }

    /// The least that holds `required` volts RMS
    fn least(&self, required: f64) -> f64 {
        if self.dc { required * SQRT_2 } else { required }
    }

    fn shown(&self) -> String {
        volts(self.volts, self.dc)
    }
}

/// `3.75 kV RMS`, `5.66 kV DC`
fn volts(value: f64, dc: bool) -> String {
    let kind = if dc { "DC" } else { "RMS" };
    format!("{} {kind}", about(value, Unit::Volt))
}

impl Check for Gnd6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every part between two isolated grounds with a rating: barrier parts and capacitors by the part database, a
    /// capacitor without a safety class also by the voltage it states. Barrier parts with no rating are noted. A
    /// capacitor that does not belong across a barrier is `GND-5`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(required) = cx.config().intent.isolation_voltage else {
            return Vec::new();
        };
        let isolation = Isolation::of(cx);
        let mut capacitors: BTreeSet<PartId> = BTreeSet::new();
        for edge in &cx.conduction().edges {
            if matches!(edge.element, Element::Capacitor(_)) && deliberate(cx, edge) {
                capacitors.insert(edge.part);
            }
        }
        let mut out = Vec::new();
        let mut unrated = Vec::new();
        for part in cx.view().fitted_components() {
            let barrier = isolation.is_barrier(part);
            let capacitor = capacitors.contains(&part);
            let data = Rating::of_data(cx, part);
            if !barrier && !capacitor && (data.is_none() || cx.classes().get(part).is_capacitor()) {
                continue;
            }
            let Some(pair) = spanned_domains(cx, &isolation, part) else {
                continue;
            };
            let rating = data.or_else(|| {
                let stated = rated_voltage(cx, part).filter(|_| capacitor)?;
                (!safety_rated(cx, part)).then_some(Rating {
                    volts: stated,
                    dc: true,
                    source: None,
                })
            });
            match rating {
                Some(r) if r.volts < r.least(required) => {
                    let grounds = [pair.0, pair.1].map(|d| isolation.ground(cx, d));
                    out.push(finding(cx, part, grounds, &r, required));
                }
                None if barrier => unrated.push(part),
                _ => {}
            }
        }
        if !unrated.is_empty() {
            cx.note(format!(
                "GND-6: no isolation rating is known for {}: give `isolation_rms` or `isolation_dc` in a part file of the project",
                designators(cx, unrated)
            ));
        }
        out
    }
}

fn finding(cx: &Ctx, part: PartId, grounds: [NetId; 2], rating: &Rating, required: f64) -> Finding {
    let b = cx.board();
    let name = &b.part(part).designator;
    let [one, two] = grounds.map(|g| &b.net(g).name);
    let needed = volts(required, false);
    let peak = if rating.dc {
        format!(", a peak of {}", about(rating.least(required), Unit::Volt))
    } else {
        String::new()
    };
    let source = rating
        .source
        .clone()
        .unwrap_or_else(|| Provenance::Derived {
            rule: "the voltage the capacitor states".into(),
        });
    cx.finding(&META)
        .part(part)
        .related_nets(grounds)
        .message(format!(
            "{} {name} holds {} between {one} and {two}, and the barrier must hold {needed}{peak}",
            cx.classes().get(part).describe(),
            rating.shown()
        ))
        .fact(format!("{name} rating"), rating.shown(), source)
        .fact(
            "isolation voltage",
            &needed,
            Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: REQUIRED.to_owned(),
            },
        )
        .input(format!("{name}.rating"), rating.volts)
        .input(REQUIRED, required)
        .fix("a part rated for the voltage of the barrier; for a capacitor a Y1 or Y2 class one, as the standard of the application asks")
        .build()
}

inventory::submit!(Registered(&Gnd6));

#[cfg(test)]
mod tests {
    use super::Gnd6;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    const SCHEMATIC: &str = "gnd-6_barrier_ratings";

    #[test]
    fn ratings_below_the_barrier() {
        // The barrier must hold 4 kV: U1 holds 3.75 kV RMS, C1 states 2 kV. Right: C2 (6 kV), C3 (a Y1 capacitor), C4
        // (no voltage stated), U3 (both sides on one ground)
        let found = fingerprints(&Gnd6, SCHEMATIC);
        assert_eq!(found, ["GND-6:part C1", "GND-6:part U1"], "{found:?}");
    }

    #[test]
    fn a_lower_requirement() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.intent.isolation_voltage = Some(3000.0);
        let found = fingerprints_with(&Gnd6, SCHEMATIC, &opts);
        assert_eq!(found, ["GND-6:part C1"], "{found:?}");
    }

    #[test]
    fn a_barrier_part_without_a_rating_is_noted() {
        let report = report_with(&Gnd6, SCHEMATIC, &with_project(SCHEMATIC));
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.message.contains("is known for U2:")),
            "{:?}",
            report.notes
        );
    }
}
