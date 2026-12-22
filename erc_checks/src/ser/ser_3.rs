//! `SER-3` CAN terminator based on MOSFETs or SSRs

use super::bus_termination::{Bus, Ohms, Way, buses, is_connector, unread, ways};
use super::bus_transceiver::{can_lines, can_transceivers};
use crate::drv::drv_9::solid_state;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::{PartClass, PartId};
use std::collections::BTreeSet;

pub struct Ser3;

static META: CheckMeta = CheckMeta {
    id: "SER-3",
    category: "SER",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_termination",
            default: 100.0,
            unit: "ohm",
            doc: "the least resistance between CANH and CANL that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_termination",
            default: 130.0,
            unit: "ohm",
            doc: "the largest resistance between CANH and CANL that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 47.0,
            unit: "ohm",
            doc: "the largest resistor in series with a line that the line is followed through",
            choices: &[],
        },
    ],
};

impl Check for Ser3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The ways from CANH to CANL over a termination resistance that lead through a transistor, an analog switch or a
    /// solid-state relay. A way over a connector or an IC of unknown function is left alone: it may be another bus.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        buses(cx, can_transceivers(cx), can_lines, ohms)
            .iter()
            .filter_map(|bus| judge(cx, bus, ohms))
            .collect()
    }
}

/// How a part of a termination opens it
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opens {
    /// A semiconductor channel
    Semiconductor,
    /// A contact, or not at all
    No,
    /// Not known
    Unclear,
}

fn opens(cx: &Ctx, part: PartId) -> Opens {
    match cx.classes().get(part) {
        PartClass::Mosfet { .. }
        | PartClass::Bjt { .. }
        | PartClass::Transistor
        | PartClass::AnalogSwitch
        | PartClass::LoadSwitch
        | PartClass::Isolator => Opens::Semiconductor,
        _ if solid_state(cx, part) => Opens::Semiconductor,
        PartClass::Ic | PartClass::Unknown => Opens::Unclear,
        _ if is_connector(cx, part) => Opens::Unclear,
        _ => Opens::No,
    }
}

fn judge(cx: &Ctx, bus: &Bus, ohms: Ohms) -> Option<Finding> {
    let switched = |way: &Way| {
        let kinds: Vec<Opens> = way.parts.iter().map(|p| opens(cx, *p)).collect();
        way.ohms >= ohms.min
            && !unread(cx, &way.parts)
            && kinds.contains(&Opens::Semiconductor)
            && !kinds.contains(&Opens::Unclear)
    };
    let parts: BTreeSet<PartId> = ways(cx, &bus.lines, ohms)
        .into_iter()
        .filter(switched)
        .flat_map(|way| way.parts)
        .collect();
    let (switches, others): (Vec<PartId>, Vec<PartId>) = parts
        .into_iter()
        .partition(|p| opens(cx, *p) == Opens::Semiconductor);
    if switches.is_empty() {
        return None;
    }
    let resistors: Vec<PartId> = others
        .into_iter()
        .filter(|p| cx.classes().get(*p).is_resistor())
        .collect();
    let verb = if switches.len() == 1 {
        "switches"
    } else {
        "switch"
    };
    Some(
        cx.finding(&META)
            .parts(switches.iter().copied())
            .related_parts(resistors.iter().copied())
            .related_parts(bus.transceivers.iter().copied())
            .related_nets(bus.lines.iter().flatten().copied())
            .message(format!(
                "CAN bus of {}: {} {verb} the termination {}: a semiconductor there must block the bus fault voltage in both directions, and its capacitance and leakage load the bus",
                designators(cx, bus.transceivers.iter().copied()),
                designators(cx, switches.iter().copied()),
                designators(cx, resistors.iter().copied()),
            ))
            .fix("a signal relay, a jumper or a DIP switch in its place, or a transceiver with a switchable termination inside")
            .build(),
    )
}

inventory::submit!(Registered(&Ser3));

#[cfg(test)]
mod tests {
    #[test]
    fn switched_terminations() {
        // One MOSFET, one in each half of a split termination, a solid-state relay. Right: the relay on U4, the jumper
        // on U5 and the fixed resistor on U6
        let found = crate::testing::fingerprints(&super::Ser3, "ser-3_can_termination_switch");
        assert_eq!(
            found,
            ["SER-3:part K3", "SER-3:part Q1", "SER-3:part Q2|part Q3"],
            "{found:?}"
        );
    }
}
