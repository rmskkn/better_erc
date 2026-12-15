//! `DEC-7` Fewer decoupling capacitors than power pins

use super::{caps, designators, pin_list};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::supply::power_in_by_part;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Unit, natural_cmp};

pub struct Dec7;

static META: CheckMeta = CheckMeta {
    id: "DEC-7",
    category: "DEC",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::Values],
    overlaps: &[],
    params: &[Param {
        name: "max_decoupling",
        default: 1e-6,
        unit: "F",
        doc: "the largest capacitor counted as a pin's local decoupling",
        choices: &[],
    }],
};

impl Check for Dec7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per rail, the small capacitors on it are handed out one per power-input pin, the parts with the fewest
    /// pins first; a part left with fewer than it has pins is a finding. A part first counts the capacitors
    /// across two of its power pins ([`across_caps`]), and a regulator next the non-polarized capacitors above
    /// `max_decoupling`, which serve no other part. A rail with no capacitor at all is DEC-1's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let max = cx.param(&META, "max_decoupling");
        let mut out = Vec::new();
        for net in cx.power().rails.keys() {
            let all = caps(cx, *net);
            if all.is_empty() {
                continue;
            }
            // A capacitor whose value does not read counts as small (BOM-10 reports the value)
            let (small, large): (Vec<PartId>, Vec<PartId>) = all
                .into_iter()
                .partition(|c| cx.values().get(*c).value.is_none_or(|v| v <= max));
            let mut loads: Vec<(PartId, Vec<_>)> =
                power_in_by_part(cx.view(), *net).into_iter().collect();
            loads.sort_by(|(a, pa), (c, pc)| {
                pa.len()
                    .cmp(&pc.len())
                    .then_with(|| natural_cmp(&b.part(*a).designator, &b.part(*c).designator))
            });
            // Non-polarized capacitors above `max` serve only regulators (their ceramic input capacitors)
            let bulk: Vec<PartId> = large
                .iter()
                .copied()
                .filter(|c| non_polarized(cx, *c))
                .collect();
            let mut pool = small.len();
            let mut bulk_pool = bulk.len();
            let mut served: Vec<PartId> = Vec::new();
            let mut bulk_served: Vec<PartId> = Vec::new();
            for (part, pins) in &loads {
                let regulator = cx.classes().get(*part).is_regulator();
                let mut own = across_caps(cx, *part, *net, max);
                let mut need = pins.len().saturating_sub(own.len());
                if regulator {
                    let from_bulk = bulk_pool.min(need);
                    own.extend(&bulk[bulk.len() - bulk_pool..][..from_bulk]);
                    bulk_pool -= from_bulk;
                    need -= from_bulk;
                    if from_bulk > 0 {
                        bulk_served.push(*part);
                    }
                }
                let got = pool.min(need);
                pool -= got;
                if got < need {
                    let small_caps =
                        format!("capacitors of at most {}", format_si(max, Unit::Farad));
                    let (mut left, after) = if small.is_empty() {
                        (format!("there are no {small_caps} on it"), Vec::new())
                    } else if served.is_empty() {
                        (
                            format!("{got} of the {} {small_caps} serve it", small.len()),
                            Vec::new(),
                        )
                    } else {
                        (
                            format!(
                                "{got} of the {} {small_caps} are left for it after {}",
                                small.len(),
                                designators(cx, served.clone())
                            ),
                            served.clone(),
                        )
                    };
                    if !own.is_empty() {
                        left.push_str(&format!(
                            ", besides its own {}",
                            designators(cx, own.clone())
                        ));
                    }
                    // Capacitors on the rail that this part cannot count
                    let skipped: Vec<PartId> = large
                        .iter()
                        .copied()
                        .filter(|c| !regulator || !non_polarized(cx, *c))
                        .collect();
                    if !skipped.is_empty() {
                        let why = if regulator {
                            "polarized".to_owned()
                        } else {
                            format!("above {}", format_si(max, Unit::Farad))
                        };
                        left.push_str(&format!(
                            "; {} {} not counted: {why}",
                            designators(cx, skipped.clone()),
                            if skipped.len() == 1 { "is" } else { "are" },
                        ));
                    }
                    let taken: Vec<PartId> = if regulator {
                        bulk.iter().copied().filter(|c| !own.contains(c)).collect()
                    } else {
                        Vec::new()
                    };
                    let takers: Vec<PartId> = if taken.is_empty() {
                        Vec::new()
                    } else {
                        bulk_served.iter().copied().filter(|p| p != part).collect()
                    };
                    if !taken.is_empty() {
                        left.push_str(&format!(
                            "; {} {} counted for {}",
                            designators(cx, taken.clone()),
                            if taken.len() == 1 { "is" } else { "are" },
                            designators(cx, takers.clone()),
                        ));
                    }
                    out.push(
                        cx.finding(&META)
                            .part(*part)
                            .net(*net)
                            .related_pins(pins.iter().copied())
                            .related_parts(
                                after
                                    .into_iter()
                                    .chain(own)
                                    .chain(skipped)
                                    .chain(taken)
                                    .chain(takers),
                            )
                            .message(format!(
                                "{} has {} power pin{} on {} ({}) and {left}",
                                b.part(*part).designator,
                                pins.len(),
                                if pins.len() == 1 { "" } else { "s" },
                                b.net(*net).name,
                                pin_list(cx, pins),
                            ))
                            .fact(
                                "max_decoupling",
                                format_si(max, Unit::Farad),
                                cx.param_source(&META, "max_decoupling"),
                            )
                            .fix("one capacitor per power pin, placed at the pin")
                            .build(),
                    );
                }
                served.push(*part);
            }
        }
        out
    }
}

/// Whether a capacitor is not polarized: ceramic or film
fn non_polarized(cx: &Ctx, c: PartId) -> bool {
    matches!(
        cx.classes().get(c),
        PartClass::Capacitor { polarized: false }
    )
}

/// The capacitors on `net` that only `part` counts: those from `net` to another net that holds a power pin of
/// the part and is not a ground (the input capacitor of an inverting regulator, from VIN to its GND pin on the
/// negative output). Of at most `max`, or for a regulator not polarized.
fn across_caps(cx: &Ctx, part: PartId, net: NetId, max: f64) -> Vec<PartId> {
    let b = cx.board();
    let power = cx.power();
    let regulator = cx.classes().get(part).is_regulator();
    let others: Vec<NetId> = part_nets(b, part)
        .into_iter()
        .filter(|m| {
            *m != net && !power.is_ground(*m) && power_in_by_part(cx.view(), *m).contains_key(&part)
        })
        .collect();
    let mut out: Vec<PartId> = net_pins(b, net)
        .map(|q| b.pin(q).part)
        .filter(|c| {
            cx.fitted(*c)
                && cx.classes().get(*c).is_capacitor()
                && (cx.values().get(*c).value.is_none_or(|v| v <= max)
                    || (regulator && non_polarized(cx, *c)))
                && part_nets(b, *c).iter().any(|m| others.contains(m))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

inventory::submit!(Registered(&Dec7));

#[cfg(test)]
mod tests {
    #[test]
    fn too_few_per_pin() {
        let found = crate::testing::fingerprints(&super::Dec7, "dec-7_caps_per_pin");
        assert_eq!(found, ["DEC-7:net +3V3|part U1"], "{found:?}");
    }

    #[test]
    fn regulator_input_caps() {
        let found = crate::testing::fingerprints(&super::Dec7, "dec-7_regulator_caps");
        assert_eq!(
            found,
            ["DEC-7:net +12V|part U2", "DEC-7:net +3V3|part U3"],
            "{found:?}"
        );
    }
}
