//! `PIN-15` Fuse voltage rating below the supply voltage

use super::pin_8_standoff::{RailRange, rail_range};
use crate::component::{self, Judged, SAME_REL, Stated};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Subject, Unit};
use std::collections::BTreeSet;

pub struct Pin15;

static META: CheckMeta = CheckMeta {
    id: "PIN-15",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[],
};

/// How to fix a miss
const FIX: &str =
    "a fuse rated at or above the highest supply voltage, with a DC rating on a DC rail";

/// The parts snapshot's key of a voltage rating
const RATED_VOLTAGE: &str = "rated_voltage";

/// The rail of a fuse with the higher voltage, and its range
fn supply(cx: &Ctx, p: PartId) -> Option<(NetId, RailRange)> {
    let b = cx.board();
    let nets: BTreeSet<NetId> = b
        .part(p)
        .pins
        .iter()
        .filter_map(|pin| b.pin(*pin).net)
        .collect();
    nets.into_iter()
        .filter_map(|n| Some((n, rail_range(cx, n)?)))
        .max_by(|a, b| a.1.peak().total_cmp(&b.1.peak()))
}

/// The voltage rating a fuse states itself: its `Voltage` field, else the rating in its value (`5A 32V`)
fn stated(cx: &Ctx, p: PartId) -> Option<(f64, Stated)> {
    if let Some(f) = component::field(cx, p, "Voltage")
        && let Some(v) = component::quantity(&f.text, Unit::Volt)
    {
        return Some((v, f));
    }
    let value = cx.values().get(p);
    let rated = value.ratings.iter().find(|r| r.unit == Unit::Volt)?;
    Some((
        rated.value,
        Stated {
            text: value.text.clone(),
            from: value.field.clone()?,
            source: value.source.clone()?,
        },
    ))
}

impl Check for Pin15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted fuse on a rail of known voltage: the rated voltage of each of its MPNs in the parts snapshot,
    /// else the rating its `Voltage` field or value states, against the rail's highest voltage
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for p in component::fitted_sorted(cx) {
            if !cx.classes().get(p).is_fuse() {
                continue;
            }
            let Some((net, range)) = supply(cx, p) else {
                continue;
            };
            let highest = range.peak();
            let below = |rated: f64| rated * (1.0 + SAME_REL) < highest;
            let rail = &b.net(net).name;
            let reaches = format!("{rail} reaches {}", format_si(highest, Unit::Volt));
            let input = (
                format!("net {rail}"),
                format!("{}..{}", range.min, range.max),
            );
            let candidates = component::candidates(cx, p);
            let known = candidates.iter().any(|c| c.number(RATED_VOLTAGE).is_some());
            let own = if known { None } else { stated(cx, p) };
            let Some((rated, own)) = own else {
                let judged = candidates
                    .iter()
                    .map(|c| {
                        let mut j = Judged::new(c);
                        let Some(rated) = c.number(RATED_VOLTAGE) else {
                            j.lacks(RATED_VOLTAGE);
                            return j;
                        };
                        j.input(input.0.clone(), input.1.clone(), range.source.clone());
                        j.nets(&[net]);
                        j.input(
                            format!("{}.{RATED_VOLTAGE}", c.field),
                            rated.to_string(),
                            c.source(RATED_VOLTAGE),
                        );
                        if below(rated) {
                            j.miss(format!("rated {}, {reaches}", format_si(rated, Unit::Volt)));
                        }
                        j
                    })
                    .collect();
                out.extend(component::report(cx, &META, p, judged, FIX));
                continue;
            };
            if !below(rated) {
                continue;
            }
            let reference = &b.part(p).designator;
            let name = format!("{reference} {}", own.from);
            out.push(
                cx.finding(&META)
                    .part(p)
                    .item(Subject::Part(cx.board_id, p), name)
                    .message(format!(
                        "{reference} ({}) is rated {}, {reaches}: it may not break a fault there",
                        own.text,
                        format_si(rated, Unit::Volt)
                    ))
                    .related_nets([net])
                    .fact(&own.from, &own.text, own.source.clone())
                    .fact(rail, format_si(highest, Unit::Volt), range.source.clone())
                    .input(format!("{reference}.{}", own.from), &own.text)
                    .input(input.0, input.1)
                    .fix(FIX)
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Pin15));

#[cfg(test)]
mod tests {
    use super::Pin15;
    use crate::testing::{fingerprints, fingerprints_with, with_lock};

    const SCH: &str = "pin-15_fuse_voltage";

    #[test]
    fn rated_below_the_supply() {
        let found = fingerprints_with(&Pin15, SCH, &with_lock(SCH));
        assert_eq!(
            found,
            [
                "PIN-15:item F1 Value|part F1",
                "PIN-15:item F2 Voltage|part F2",
                "PIN-15:item F5 Mpn1|part F5",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn fields_alone_without_a_snapshot() {
        let found = fingerprints(&Pin15, SCH);
        assert_eq!(
            found,
            [
                "PIN-15:item F1 Value|part F1",
                "PIN-15:item F2 Voltage|part F2",
            ],
            "{found:?}"
        );
    }
}
