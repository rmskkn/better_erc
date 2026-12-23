//! `LEAK-2` The pins that must not be high while another power domain is off

use crate::bkf::bkf_lines::{by_holder, crossings, describe, fed_text, pins_text, reason};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};

pub struct Leak2;

static META: CheckMeta = CheckMeta {
    id: "LEAK-2",
    category: "LEAK",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PowerStates,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Leak2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each part and each rail that can be off while the part runs, the part's pins that would feed that rail
    /// through a clamp diode when high, whatever the resistance. `BKF-1` and `BKF-2` take the list in on the same
    /// part and rail.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        by_holder(cx, crossings(cx))
            .into_iter()
            .map(|((part, off), lines)| {
                let lines: Vec<_> = lines.iter().collect();
                let rail = &cx.board().net(off).name;
                describe(cx, cx.finding(&META).part(part).net(off), &lines)
                    .message(format!(
                        "{} must hold {} low or high-impedance while {rail} is off, which is when {}: they lead to {}, whose pins have clamp diodes to {rail}",
                        designators(cx, [part]),
                        pins_text(cx, lines.iter().filter_map(|c| c.holder)),
                        reason(cx, &lines),
                        fed_text(cx, &lines),
                    ))
                    .fix("the level of each pin in that power state written into the firmware's pin map, or buffers with Ioff on the lines")
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Leak2));

#[cfg(test)]
mod tests {
    #[test]
    fn pins_into_rails_that_are_off() {
        // U2 leads to U5 behind 47 kΩ and to U6 behind 100 kΩ, each on a rail it can switch off. Right: U7 (Ioff
        // inputs), U8 (on the rail of U2)
        let found = crate::testing::fingerprints(&super::Leak2, "leak-2_pins_into_other_domains");
        assert_eq!(
            found,
            ["LEAK-2:net +3V3_A|part U2", "LEAK-2:net +3V3_C|part U2"],
            "{found:?}"
        );
    }

    #[test]
    fn folded_into_the_backfeed() {
        // BKF-1 lists the pins into the flash; the ones behind 47 kΩ are left to this check
        let backfeed = crate::check("BKF-1").expect("BKF-1 is registered");
        let checks: [&'static dyn crate::Check; 2] = [&super::Leak2, backfeed];
        let design = crate::testing::design("bkf-1_switched_domain");
        let report = crate::run_with(&checks, &design, &crate::RunOptions::default()).unwrap();
        let mut found: Vec<&str> = report
            .findings
            .iter()
            .map(crate::Finding::fingerprint_names)
            .collect();
        found.sort_unstable();
        assert_eq!(
            found,
            ["BKF-1:net +3V3_A|part U2", "LEAK-2:net +3V3_C|part U2"],
            "{found:?}"
        );
    }
}
