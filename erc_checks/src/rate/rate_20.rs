//! `RATE-20` Bus termination resistors not rated for a bus fault

use super::diode_source::{Rating, Toward, rail_facts, rating};
use super::rate_3_rating::RatedPower;
use super::rate_11_supply::part_number;
use crate::component::SAME_REL;
use crate::losses::{about, assumed};
use crate::meta::*;
use crate::ser::rate_20_terminations::{BusKind, Termination, terminations};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, NetKind, PartId, Unit};
use std::collections::BTreeSet;

pub struct Rate20;

static META: CheckMeta = CheckMeta {
    id: "RATE-20",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_termination",
            default: 100.0,
            unit: "ohm",
            doc: "the least resistance between the lines of a bus that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_termination",
            default: 130.0,
            unit: "ohm",
            doc: "the largest resistance between the lines of a bus that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 47.0,
            unit: "ohm",
            doc: "the largest resistor in series with a line that the line is followed through",
            choices: &[],
        },
        Param {
            name: "can_dominant_share",
            default: 0.5,
            unit: "",
            doc: "the share of the time a CAN transceiver holds the bus dominant, when a fault current flows through the termination",
            choices: &[],
        },
    ],
};

impl Check for Rate20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each termination of a CAN or RS-485 bus on a connector that carries a supply too: one line shorted to that
    /// supply while the transceiver drives the other one, with the current its short-circuit limit lets through. The
    /// power of each resistor is compared with its rating as it stands, for a fault is no working state.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        terminations(
            cx,
            cx.param(&META, "min_termination"),
            cx.param(&META, "max_termination"),
            cx.param(&META, "max_series"),
        )
        .iter()
        .filter_map(|t| judge(cx, t))
        .collect()
    }
}

/// The highest supply on a connector of the bus
struct Supply {
    connector: PartId,
    net: NetId,
    volts: f64,
}

fn supply(cx: &Ctx, t: &Termination) -> Option<Supply> {
    let b = cx.board();
    let mut known: Option<Supply> = None;
    for connector in &t.connectors {
        let nets: BTreeSet<NetId> = b
            .part(*connector)
            .pins
            .iter()
            .filter_map(|p| b.pin(*p).net)
            .filter(|n| b.net(*n).kind != NetKind::Unconnected)
            .filter(|n| cx.power().is_rail(*n) && !cx.power().is_ground(*n))
            .collect();
        for net in nets {
            let Some(volts) = cx.power_tree().volts_max(net) else {
                cx.note(format!(
                    "RATE-20: the voltage of {0} on {1} is not known, so the termination of its bus is not checked against a short to it: set its voltage in the project file",
                    b.net(net).name,
                    b.part(*connector).designator
                ));
                continue;
            };
            if known.as_ref().is_none_or(|k| k.volts < volts) {
                known = Some(Supply {
                    connector: *connector,
                    net,
                    volts,
                });
            }
        }
    }
    known.filter(|k| k.volts > 0.0)
}

/// The highest short-circuit current among the bus's transceivers, `None` when one has no figure
fn limit(cx: &Ctx, t: &Termination) -> Option<(PartId, Rating)> {
    let all: Option<Vec<(PartId, Rating)>> = t
        .transceivers
        .iter()
        .map(|p| Some((*p, rating(cx, *p, "bus_short_current")?)))
        .collect();
    all?.into_iter()
        .max_by(|a, b| a.1.value.total_cmp(&b.1.value))
}

fn judge(cx: &Ctx, t: &Termination) -> Option<Finding> {
    let (transceiver, limit) = limit(cx, t)?;
    let supply = supply(cx, t)?;
    let amperes = (supply.volts / t.ohms).min(limit.value);
    let share = match t.kind {
        BusKind::Can => cx.param(&META, "can_dominant_share"),
        BusKind::Rs485 => 1.0,
    };
    // The resistor furthest above its rating, and all that are above theirs
    let mut over: Vec<(PartId, f64, RatedPower)> = t
        .resistors
        .iter()
        .filter_map(|p| {
            let ohms = cx.values().get(*p).value?;
            Some((
                *p,
                amperes * amperes * ohms * share,
                RatedPower::of(cx, *p)?,
            ))
        })
        .filter(|(_, watts, rated)| *watts > rated.watts * (1.0 + SAME_REL))
        .collect();
    over.sort_by(|a, b| (b.1 / b.2.watts).total_cmp(&(a.1 / a.2.watts)));
    let (worst, watts, rated) = over.first()?;
    let b = cx.board();
    let name = |part: PartId| b.part(part).designator.as_str();
    let bus = match t.kind {
        BusKind::Can => "CAN",
        BusKind::Rs485 => "RS-485",
    };
    let supply_name = &b.net(supply.net).name;
    let finding = cx
        .finding(&META)
        .parts(over.iter().map(|(p, ..)| *p))
        .related_parts([supply.connector, transceiver])
        .related_nets([supply.net])
        .message(format!(
            "{bus} termination {} on {}: a bus line shorted to {supply_name} on the same connector puts {} through it, and {} takes {} where it is rated for {}",
            designators(cx, over.iter().map(|(p, ..)| *p)),
            name(supply.connector),
            about(amperes, Unit::Ampere),
            name(*worst),
            about(*watts, Unit::Watt),
            format_si(rated.watts, Unit::Watt),
        ));
    let mut finding = rail_facts(cx, finding, [(supply.net, Toward::High)])
        .fact(
            format!("{} short-circuit current", part_number(cx, transceiver)),
            format!("{} ({})", format_si(limit.value, Unit::Ampere), limit.doc),
            limit.source,
        )
        .input("bus_short_current", limit.value)
        .input("ohms", t.ohms);
    for (_, _, rated) in &over {
        finding = rated.state(finding);
    }
    if t.kind == BusKind::Can {
        finding = finding
            .fact(
                "RATE-20.can_dominant_share",
                share,
                assumed(cx, &META, "can_dominant_share"),
            )
            .input("can_dominant_share", share);
    }
    Some(
        finding
            .fix("resistors in a larger package or two sharing the power, or a supply in another cable")
            .build(),
    )
}

inventory::submit!(Registered(&Rate20));

#[cfg(test)]
mod tests {
    use super::Rate20;

    #[test]
    fn terminations_beside_a_supply() {
        // R1 120 Ω, 0.25 W on an RS-485 bus with +24V on its connector; R2 and R3 60 Ω, 0.125 W on a CAN bus with
        // +24V. Right or not judged: R4 (120 Ω, 5 W beside +24V), R5 (no supply on the connector), R6 (a supply of
        // no known voltage), R7 (a transceiver without a short-circuit current)
        let found = crate::testing::fingerprints(&Rate20, "rate-20_termination_fault");
        assert_eq!(
            found,
            ["RATE-20:part R1", "RATE-20:part R2|part R3"],
            "{found:?}"
        );
    }
}
