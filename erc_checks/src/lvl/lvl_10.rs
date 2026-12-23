//! `LVL-10` An output's high level above the absolute maximum of the input it drives

use super::level_links::{Fault, Limit, Link, Relief, faults, links, too_high};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Lvl10;

static META: CheckMeta = CheckMeta {
    id: "LVL-10",
    category: "LVL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "own_clamp_current",
            default: 1e-3,
            unit: "A",
            doc: "the current through a series resistor or divider that an input's own clamp diode takes without a finding",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 100.0,
            unit: "ohm",
            doc: "the least series resistance in front of a clamp diode on the board",
            choices: &[],
        },
    ],
};

impl Check for Lvl10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The inputs with an absolute maximum in the part data whose level goes above it, with no resistor that keeps
    /// the current small. A transceiver beside an MCU is `SER-17`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let relief = Relief {
            own_clamp: cx.param(&META, "own_clamp_current"),
            clamp_ohms: cx.param(&META, "clamp_resistor"),
        };
        let judged: Vec<(Link, Limit)> = links(cx)
            .into_iter()
            .filter(|link| link.transceiver_side(cx).is_none())
            .filter_map(|link| {
                let limit = too_high(cx, &link, relief)?;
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
            .describe(cx, cx.finding(&META), "absolute maximum")
            .message(format!(
                "{} puts {} on {}, above the absolute maximum of {}",
                fault.driver_text(cx),
                format_si(link.volts, Unit::Volt),
                fault.receivers_text(cx),
                format_si(limit.volts, Unit::Volt)
            ))
            .fix("a level translator, a divider, an input that takes the voltage, or both parts on one I/O voltage")
            .build(),
    )
}

inventory::submit!(Registered(&Lvl10));

#[cfg(test)]
mod tests {
    #[test]
    fn high_levels_into_lower_limits() {
        // On 5 V, U1 drives U2 on 3.3 V, U9 does so over 33 Ω, and the open drain U11 is pulled up to 5 V; U15 on
        // 3.3 V drives U16 on 1.8 V. Right: the tolerant input U4, the divider before U6, 22 kΩ before U8, U13
        // pulled up to 3.3 V, and 1 kΩ with a clamp diode before U18.
        // Clamps: a 5.1 V Zener before U24 and 10 Ω before the clamp of U26 hold nothing. Right: 100 Ω between the clamp
        // and U20, and a 3.3 V Zener before U22
        let found = crate::testing::fingerprints(&super::Lvl10, "lvl-10_high_output_levels");
        assert_eq!(
            found,
            [
                "LVL-10:net /DAMPED_IN|part U10|part U9",
                "LVL-10:net /DIRECT|part U1|part U2",
                "LVL-10:net /LOWEST|part U15|part U16",
                "LVL-10:net /LO_3|part U25|part U26",
                "LVL-10:net /OD_HIGH|part U12",
                "LVL-10:net /ZH_2|part U23|part U24"
            ],
            "{found:?}"
        );
    }
}
