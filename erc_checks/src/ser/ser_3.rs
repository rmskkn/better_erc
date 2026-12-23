//! `SER-3` CAN or RS-485 terminator based on MOSFETs or SSRs

use super::bus_termination::{Bus, Ohms, SWITCHED, Way, buses, is_connector, unread, ways};
use super::bus_transceiver::{can_lines, can_transceivers, rs485_lines, rs485_transceivers};
use super::termination_contact::{Contact, contact_text, says};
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
            doc: "the least resistance between the two lines that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_termination",
            default: 130.0,
            unit: "ohm",
            doc: "the largest resistance between the two lines that counts as a termination",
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

    /// The ways from CANH to CANL, or from A to B, over a termination resistance that lead through a transistor, an analog switch or a
    /// solid-state relay. A way over a connector or an IC of unknown function is left alone: it may be another bus.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        let can = buses(cx, can_transceivers(cx), can_lines, ohms);
        let rs485 = buses(cx, rs485_transceivers(cx), rs485_lines, ohms);
        let can = can
            .iter()
            .filter_map(|bus| judge(cx, bus, "CAN", "must block the bus fault voltage", ohms));
        let rs485 = rs485.iter().filter_map(|bus| {
            judge(
                cx,
                bus,
                "RS-485",
                "must block the −7 V to +12 V of the bus",
                ohms,
            )
        });
        can.chain(rs485).collect()
    }
}

/// How a part of a termination opens it
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Opens {
    /// A semiconductor channel
    Semiconductor,
    /// A contact, or not at all
    No,
    /// Not known
    Unclear,
}

pub(super) fn opens(cx: &Ctx, part: PartId) -> Opens {
    match cx.classes().get(part) {
        PartClass::Mosfet { .. }
        | PartClass::Bjt { .. }
        | PartClass::Transistor
        | PartClass::AnalogSwitch
        | PartClass::LoadSwitch
        | PartClass::Isolator
        | PartClass::SolidStateRelay => Opens::Semiconductor,
        PartClass::Ic | PartClass::Unknown => Opens::Unclear,
        _ if is_connector(cx, part) => Opens::Unclear,
        _ => Opens::No,
    }
}

/// Whether a semiconductor opens a termination while the board has no power. A photorelay with a break contact and a
/// depletion-mode transistor conduct then.
fn off_without_power(cx: &Ctx, part: PartId) -> bool {
    contact_text(cx, part) != Some(Contact::Closed) && !says(cx, part, "depletion")
}

fn judge(cx: &Ctx, bus: &Bus, bus_name: &str, blocks: &str, ohms: Ohms) -> Option<Finding> {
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
    let unpowered =
        if !bus.connectors.is_empty() && switches.iter().any(|p| off_without_power(cx, *p)) {
            "; the termination is absent until the board has power"
        } else {
            ""
        };
    Some(
        cx.finding(&META)
            .parts(switches.iter().copied())
            .related_parts(resistors.iter().copied())
            .related_parts(bus.transceivers.iter().copied())
            .related_nets(bus.lines.iter().flatten().copied())
            .message(format!(
                "{bus_name} bus of {}: {} {verb} the termination {}: a semiconductor there {blocks} in both directions, and its on-resistance adds to the termination{unpowered}",
                designators(cx, bus.transceivers.iter().copied()),
                designators(cx, switches.iter().copied()),
                designators(cx, resistors.iter().copied()),
            ))
            .fix(SWITCHED)
            .build(),
    )
}

inventory::submit!(Registered(&Ser3));

#[cfg(test)]
mod tests {
    #[test]
    fn switched_terminations() {
        // CAN: one MOSFET, one in each half of a split termination, a solid-state relay. RS-485: a MOSFET, a
        // solid-state relay and one with a break contact. Right: the relay on U4, the jumper on U5, the fixed
        // resistor on U6 and the termination inside U14
        let found = crate::testing::fingerprints(&super::Ser3, "ser-3_can_termination_switch");
        assert_eq!(
            found,
            [
                "SER-3:part K12",
                "SER-3:part K13",
                "SER-3:part K3",
                "SER-3:part Q1",
                "SER-3:part Q11",
                "SER-3:part Q2|part Q3",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn without_power() {
        // Only the break contact of K13 stays closed
        let found = crate::testing::report_with(
            &super::Ser3,
            "ser-3_can_termination_switch",
            &crate::testing::with_project("ser-3_can_termination_switch"),
        )
        .findings;
        let closed: Vec<&str> = found
            .iter()
            .filter(|f| !f.message.contains("absent until the board has power"))
            .map(|f| f.message.as_str())
            .collect();
        assert_eq!(closed.len(), 1, "{closed:?}");
        assert!(closed[0].contains("K13 switches"), "{closed:?}");
    }
}
