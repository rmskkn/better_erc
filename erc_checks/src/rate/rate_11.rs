//! `RATE-11` Supply pin voltage outside the part's operating range or above its absolute maximum

use super::rate_11_supply::{is_regulator, supplies};
use crate::component::fitted_sorted;
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Rate11;

static META: CheckMeta = CheckMeta {
    id: "RATE-11",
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

const FIX: &str = "a part made for this rail, or the rail the part is made for; where the rail stays within the part's range, state its voltage under `[nets]` in the project file";

impl Check for Rate11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each supply net of a fitted part that is no regulator (those are `RATE-12`'s), against the range and the
    /// absolute maximum in the part database
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in fitted_sorted(cx) {
            if is_regulator(cx, part) {
                continue;
            }
            for supply in supplies(cx, part) {
                if let Some(miss) = supply.above().or_else(|| supply.below()) {
                    out.push(supply.finding(cx, &META, &miss, FIX));
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Rate11));

#[cfg(test)]
mod tests {
    use super::Rate11;
    use crate::Severity;
    use crate::testing::{fingerprints, report_with, with_project};

    const SCH: &str = "rate-11_supply_range";

    #[test]
    fn supplies_outside_the_range() {
        // Right or not judged: U2 on +3V3, the regulators U6 and U7, U8 on a rail named +1V8_LDO that U7 makes
        // 3.3 V, U9 not fitted
        let found = fingerprints(&Rate11, SCH);
        assert_eq!(
            found,
            [
                "RATE-11:net +1V8|part U3",
                "RATE-11:net +5V|part U1",
                "RATE-11:net +6V|part U5",
                "RATE-11:net +VBAT|part U4",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn within_the_absolute_maximum_is_a_warning() {
        let report = report_with(&Rate11, SCH, &with_project(SCH));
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
        assert_eq!(severity("part U5"), Some(Severity::Warning));
    }
}
