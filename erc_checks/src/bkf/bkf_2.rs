//! `BKF-2` Lines across two power domains feed the one that is off, whichever side drives

use super::bkf_1::{OFF_CURRENT_MAX, pair, split};
use super::bkf_lines::{
    Crossing, by_holder, crossings, current_text, describe, fed_text, pins_text, reason,
};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, Unit};
use std::collections::BTreeMap;

pub struct Bkf2;

static META: CheckMeta = CheckMeta {
    id: "BKF-2",
    category: "BKF",
    severity: Severity::Error,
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
    overlaps: &["BKF-1", "LEAK-2"],
    params: &[OFF_CURRENT_MAX],
};

impl Check for Bkf2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// What `BKF-1` leaves: the parts whose lines into the rail that is off all go both ways, and the pull-ups to a
    /// rail that is on, one finding for each pair of rails
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limit = cx.param(&META, OFF_CURRENT_MAX.name);
        let all = crossings(cx);
        let mut out = pull_ups(cx, &all, limit);
        for ((part, off), lines) in by_holder(cx, all) {
            let (strong, weak) = split(&lines, limit);
            if strong.is_empty() || strong.iter().any(|c| c.directed) {
                continue;
            }
            let rail = &cx.board().net(off).name;
            out.push(
                pair(cx, &META, part, off, &strong, &weak)
                    .message(format!(
                        "{} can feed {rail}, which is off when {}: {} share lines with {}, whose pins have clamp diodes to {rail}, {}",
                        designators(cx, [part]),
                        reason(cx, &strong),
                        pins_text(cx, strong.iter().filter_map(|c| c.holder)),
                        fed_text(cx, &strong),
                        current_text(&strong),
                    ))
                    .fix("both parts on supplies that go off together, a bus switch with Ioff on the lines, or firmware that holds them low while the rail is off")
                    .build(),
            );
        }
        out
    }
}

/// The findings on lines that only pull-ups hold high
fn pull_ups(cx: &Ctx, all: &[Crossing], limit: f64) -> Vec<Finding> {
    let b = cx.board();
    let mut pairs: BTreeMap<(NetId, NetId), Vec<&Crossing>> = BTreeMap::new();
    for crossing in all {
        if crossing.holder.is_none() && crossing.amps() > limit {
            pairs
                .entry((crossing.on, crossing.off))
                .or_default()
                .push(crossing);
        }
    }
    pairs
        .into_iter()
        .map(|((on, off), lines)| {
            let (from, rail) = (&b.net(on).name, &b.net(off).name);
            describe(cx, cx.finding(&META).nets([on, off]), &lines)
                .fact(
                    OFF_CURRENT_MAX.name,
                    format_si(limit, Unit::Ampere),
                    cx.param_source(&META, OFF_CURRENT_MAX.name),
                )
                .message(format!(
                    "resistors to {from} feed {rail}, which is off when {}: they hold {} high, which have clamp diodes to {rail}, {}",
                    reason(cx, &lines),
                    pins_text(cx, lines.iter().map(|c| c.clamp)),
                    current_text(&lines),
                ))
                .fix("pull-ups to the rail that is switched, or resistors large enough to keep the current below the leakage of that rail")
                .build()
        })
        .collect()
}

inventory::submit!(Registered(&Bkf2));

#[cfg(test)]
mod tests {
    #[test]
    fn lines_that_go_both_ways_and_pull_ups() {
        // The controllers U2 and U5 share two lines, and R1 pulls an input of U6 up to the rail that stays on. Right:
        // R2 (100 kΩ), R3 (pulls to the rail of its input), R4 (the input stays on too), R6 (100 kΩ). R5 pulls up the
        // output of U10, which has a clamp diode as well
        let found = crate::testing::fingerprints(&super::Bkf2, "bkf-2_lines_across_domains");
        assert_eq!(
            found,
            [
                "BKF-2:net +3V3_A|part U2",
                "BKF-2:net +3V3|net +3V3_A",
                "BKF-2:net +3V3|net +3V3_C"
            ],
            "{found:?}"
        );
        // Outputs into inputs are BKF-1's
        let found = crate::testing::fingerprints(&super::Bkf2, "bkf-1_switched_domain");
        assert!(found.is_empty(), "{found:?}");
    }
}
