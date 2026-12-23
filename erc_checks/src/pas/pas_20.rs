//! `PAS-20` Passives without AEC-Q200 on a board for a car, or for another harsh place

use super::pasrobust_codes::{Lacking, board_finding, failing};
use crate::meta::*;
use crate::project_file::intent::Environment;
use crate::{Ctx, Finding};
use erc_analysis::passive_tech::PassiveKind;
use erc_model::passive::PassiveParam;
use std::collections::BTreeMap;

pub struct Pas20;

static META: CheckMeta = CheckMeta {
    id: "PAS-20",
    category: "PAS",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::PassiveTech,
        Need::Project("intent.environment"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_ambient",
            default: -40.0,
            unit: "°C",
            doc: "an `ambient` that goes below this makes the place a harsh one",
            choices: &[],
        },
        Param {
            name: "max_ambient",
            default: 85.0,
            unit: "°C",
            doc: "an `ambient` that goes above this makes the place a harsh one",
            choices: &[],
        },
    ],
};

impl Check for Pas20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board for a car, an industrial one, one that vibrates or one whose ambient goes beyond the limits: the
    /// passives with an order code of a series known to have no AEC-Q200 qualification. One finding for each kind of
    /// part, a warning for a car and a suggestion elsewhere.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some((severity, place)) = place(cx) else {
            return Vec::new();
        };
        let mut by: BTreeMap<&str, Lacking> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            let Some(tech) = cx.passive_tech().get(part) else {
                continue;
            };
            let codes = failing(cx, part, PassiveParam::AecQ200, |v| v.flag() == Some(false));
            if !codes.is_empty() {
                by.entry(plural(tech.kind)).or_default().insert(part, codes);
            }
        }
        by.iter()
            .filter_map(|(kind, parts)| {
                let (f, names) = board_finding(cx, &META, parts)?;
                let f = f.severity(severity).message(format!(
                    "{kind} of commercial series on {place}, without AEC-Q200 qualification (temperature cycles, humidity, vibration, board flex): {names}",
                ));
                Some(
                    f.fix("the AEC-Q200 series of the same maker in the same size and value")
                        .build(),
                )
            })
            .collect()
    }
}

/// What makes the place of the board one for qualified parts, and how much that weighs; `None` for a mild place
fn place(cx: &Ctx) -> Option<(Severity, String)> {
    let intent = &cx.config().intent;
    if intent.is_in(Environment::Automotive) {
        return Some((Severity::Warning, "a board for a vehicle".to_owned()));
    }
    let harsh = if intent.is_in(Environment::Industrial) {
        "an industrial board".to_owned()
    } else if intent.is_in(Environment::Vibration) {
        "a board that vibrates".to_owned()
    } else {
        let (min, max) = intent.ambient?;
        let is_mild =
            min >= cx.param(&META, "min_ambient") && max <= cx.param(&META, "max_ambient");
        if is_mild {
            return None;
        }
        format!("a board for {min} to {max} °C")
    };
    Some((Severity::Suggestion, harsh))
}

fn plural(kind: PassiveKind) -> &'static str {
    match kind {
        PassiveKind::Resistor => "Resistors",
        PassiveKind::Thermistor => "Thermistors",
        PassiveKind::Capacitor => "Capacitors",
        PassiveKind::Inductor => "Inductors",
        PassiveKind::FerriteBead => "Ferrite beads",
    }
}

inventory::submit!(Registered(&Pas20));

#[cfg(test)]
mod tests {
    use super::Pas20;
    use crate::project_file::intent::Environment;
    use crate::testing::{fingerprints, report_with, with_project};
    use crate::{RunOptions, Severity};

    const SCHEMATIC: &str = "pas-20_commercial_passives";

    #[test]
    fn commercial_series_in_a_vehicle() {
        // C1 and C2 in one finding, R1 in another. Right: C3 and R2 (qualified series), C4 (no order code)
        let found = fingerprints(&Pas20, SCHEMATIC);
        assert_eq!(found, ["PAS-20:part C1", "PAS-20:part R1"], "{found:?}");
    }

    #[test]
    fn the_place_sets_the_severity() {
        let severities = |opts: &RunOptions| -> Vec<Severity> {
            let report = report_with(&Pas20, SCHEMATIC, opts);
            report.findings.iter().map(|f| f.severity).collect()
        };
        let mut opts = with_project(SCHEMATIC);
        assert_eq!(severities(&opts), [Severity::Warning; 2]);
        opts.config.intent.environment = Some([Environment::Industrial].into());
        assert_eq!(severities(&opts), [Severity::Suggestion; 2]);
        opts.config.intent.environment = Some([Environment::Sulfur].into());
        assert!(severities(&opts).is_empty());
    }
}
