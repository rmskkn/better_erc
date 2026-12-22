//! `RATE-12` Regulator input above its maximum Vin

use super::rate_11_supply::{is_regulator, supplies};
use crate::component::fitted_sorted;
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Rate12;

static META: CheckMeta = CheckMeta {
    id: "RATE-12",
    category: "RATE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

const FIX: &str = "a regulator rated for the whole input range, or a regulator or switch in front that limits its input";

impl Check for Rate12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The highest voltage of each supply net of a fitted regulator against its input rating. The low end of the
    /// range is `RAIL-25`'s, the supplies of other parts are `RATE-11`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in fitted_sorted(cx) {
            if !is_regulator(cx, part) {
                continue;
            }
            for supply in supplies(cx, part) {
                if let Some(miss) = supply.above() {
                    out.push(supply.finding(cx, &META, &miss, FIX));
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Rate12));

#[cfg(test)]
mod tests {
    use super::Rate12;
    use crate::Severity;
    use crate::testing::{fingerprints, report_with, with_project};

    const SCH: &str = "rate-12_regulator_input";

    #[test]
    fn inputs_above_the_rating() {
        // U3 by the range of VBUS in the project file; U4 makes -15 V, so it sees 63 V. Right or not judged: U2,
        // U5, and the flash U6, which is no regulator
        let found = fingerprints(&Rate12, SCH);
        assert_eq!(
            found,
            [
                "RATE-12:net +12V|part U1",
                "RATE-12:net +48V|part U4",
                "RATE-12:net VBUS|part U3",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn within_the_absolute_maximum_is_a_warning() {
        let report = report_with(&Rate12, SCH, &with_project(SCH));
        let severity = |part: &str| {
            report
                .findings
                .iter()
                .find(|f| f.fingerprint.ends_with(part))
                .map(|f| f.severity)
        };
        assert_eq!(severity("part U1"), Some(Severity::Error));
        assert_eq!(severity("part U3"), Some(Severity::Error));
        assert_eq!(severity("part U4"), Some(Severity::Warning));
    }
}
