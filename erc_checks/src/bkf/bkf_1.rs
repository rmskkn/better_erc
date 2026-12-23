//! `BKF-1` An output drives inputs of a part whose supply is off, and feeds it through their clamp diodes

use super::bkf_lines::{
    Crossing, by_holder, crossings, current_text, describe, fed_text, pins_text, reason,
};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};

pub struct Bkf1;

/// The current that counts as no backfeed (SZZA036 section 4.6.20)
pub(super) const OFF_CURRENT_MAX: Param = Param {
    name: "off_current_max",
    default: 100e-6,
    unit: "A",
    doc: "the current a line may push into a rail that is off: the leakage that logic with Ioff is allowed",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "BKF-1",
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
    overlaps: &["LEAK-2"],
    params: &[OFF_CURRENT_MAX],
};

impl Check for Bkf1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts on a rail that is on with an output into a pin that clamps to a rail that is off: one finding for
    /// each such part and rail, with every line between them
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limit = cx.param(&META, OFF_CURRENT_MAX.name);
        let mut out = Vec::new();
        for ((part, off), lines) in by_holder(cx, crossings(cx)) {
            let (strong, weak) = split(&lines, limit);
            if !strong.iter().any(|c| c.directed) {
                continue;
            }
            let rail = &cx.board().net(off).name;
            out.push(
                pair(cx, &META, part, off, &strong, &weak)
                    .message(format!(
                        "{} feeds {rail}, which is off when {}: {} drive {}, whose pins have clamp diodes to {rail}, {}",
                        designators(cx, [part]),
                        reason(cx, &strong),
                        pins_text(cx, strong.iter().filter_map(|c| c.holder)),
                        fed_text(cx, &strong),
                        current_text(&strong),
                    ))
                    .fix("a buffer with Ioff on the lines, or firmware that drives them low before the rail goes off")
                    .build(),
            );
        }
        out
    }
}

/// The lines that push more than `limit` amperes into the rail, and the rest
pub(super) fn split(lines: &[Crossing], limit: f64) -> (Vec<&Crossing>, Vec<&Crossing>) {
    lines.iter().partition(|c| c.amps() > limit)
}

/// The finding on one part that feeds one rail, without its message: `strong` are the lines over the limit, `weak`
/// the others, which `LEAK-2` lists too
pub(super) fn pair<'c, 'a>(
    cx: &'c Ctx<'a>,
    meta: &'static CheckMeta,
    part: PartId,
    off: NetId,
    strong: &[&Crossing],
    weak: &[&Crossing],
) -> FindingBuilder<'c, 'a> {
    let mut f = describe(cx, cx.finding(meta).part(part).net(off), strong);
    if !weak.is_empty() {
        f = f.related_pins(weak.iter().filter_map(|c| c.holder)).fact(
            format!("more lines to {}", cx.board().net(off).name),
            pins_text(cx, weak.iter().filter_map(|c| c.holder)),
            Provenance::Derived {
                rule: format!("their resistors keep them below {}", OFF_CURRENT_MAX.name),
            },
        );
    }
    f.fact(
        OFF_CURRENT_MAX.name,
        format_si(cx.param(meta, OFF_CURRENT_MAX.name), Unit::Ampere),
        cx.param_source(meta, OFF_CURRENT_MAX.name),
    )
}

inventory::submit!(Registered(&Bkf1));

#[cfg(test)]
mod tests {
    #[test]
    fn outputs_into_a_rail_that_is_off() {
        // U2 drives the flash U5, whose rail it can switch off. Right: U6 behind 47 kΩ, U7 with Ioff inputs, U8 on
        // the rail of U2
        let found = crate::testing::fingerprints(&super::Bkf1, "bkf-1_switched_domain");
        assert_eq!(found, ["BKF-1:net +3V3_A|part U2"], "{found:?}");
        // Every line goes one way
        let found = crate::testing::fingerprints(&super::Bkf1, "bkf-2_lines_across_domains");
        assert!(found.is_empty(), "{found:?}");
    }
}
