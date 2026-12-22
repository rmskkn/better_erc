//! `LVL-2` An output's high level below what the input it drives reads as high

use super::level_links::{Fault, Limit, Link, faults, links, too_low};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Lvl2;

static META: CheckMeta = CheckMeta {
    id: "LVL-2",
    category: "LVL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinThresholds,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "ttl_high",
        default: 2.0,
        unit: "V",
        doc: "the high threshold of an input with TTL levels: the most a part without data is taken to need, unless it is of a CMOS logic family",
        choices: &[],
    }],
};

impl Check for Lvl2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The inputs whose highest level, that of the unloaded driver through its resistors, stays below their high
    /// threshold. A transceiver beside an MCU is `SER-17`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ttl_high = cx.param(&META, "ttl_high");
        let judged: Vec<(Link, Limit)> = links(cx)
            .into_iter()
            .filter(|link| link.transceiver_side(cx).is_none())
            .filter_map(|link| {
                let limit = too_low(cx, &link, ttl_high)?;
                Some((link, limit))
            })
            .collect();
        faults(cx, judged)
            .iter()
            .filter_map(|fault| finding(cx, fault))
            .collect()
    }
}

fn finding(cx: &Ctx, fault: &Fault) -> Option<Finding> {
    let (link, limit) = fault.links.first()?;
    Some(
        fault
            .describe(cx, cx.finding(&META), "high threshold")
            .message(format!(
                "{} gives {} at most {}, below the {} that reads as high",
                fault.driver_text(cx),
                fault.receivers_text(cx),
                format_si(link.volts, Unit::Volt),
                format_si(limit.volts, Unit::Volt)
            ))
            .fix("a level translator, a receiver with TTL thresholds, or both parts on one I/O voltage")
            .build(),
    )
}

inventory::submit!(Registered(&Lvl2));

#[cfg(test)]
mod tests {
    #[test]
    fn low_levels_into_higher_thresholds() {
        // U1 on 1.8 V into U2 on 3.3 V, U3 on 3.3 V over 33 Ω into U4 on 5 V, U7's halved output into U8, and the
        // open drain U11 pulled up to 1.8 V into U12. Right: U5 into the TTL input U6, U9 pulled up to 3.3 V, U13
        // into U14 on another 3.3 V rail.
        let found = crate::testing::fingerprints(&super::Lvl2, "lvl-2_low_output_levels");
        assert_eq!(
            found,
            [
                "LVL-2:net /HALVED|part U7|part U8",
                "LVL-2:net /LOW_DATA|part U1|part U2",
                "LVL-2:net /OD_LOW|part U12",
                "LVL-2:net /SERIES_IN|part U3|part U4"
            ],
            "{found:?}"
        );
    }
}
