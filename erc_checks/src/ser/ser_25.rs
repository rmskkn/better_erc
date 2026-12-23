//! `SER-25` CAN or RS-485 termination absent while the board has no power

use super::bus_termination::{Bus, Ohms, Termination, Way, buses, resistors, unread, ways};
use super::bus_transceiver::{can_lines, can_transceivers, rs485_lines, rs485_transceivers};
use super::ser_3::{Opens, opens};
use super::termination_contact::{Contact, contact, latches};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::{PartClass, PartId};
use std::collections::BTreeSet;

pub struct Ser25;

static META: CheckMeta = CheckMeta {
    id: "SER-25",
    category: "SER",
    severity: Severity::Info,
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

impl Check for Ser25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The buses that leave the board and whose only terminations lead over a relay with a coil. A latching relay and
    /// a break contact keep the termination without power. A termination over a semiconductor belongs to `SER-3`.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        let can = buses(cx, can_transceivers(cx), can_lines, ohms);
        let rs485 = buses(cx, rs485_transceivers(cx), rs485_lines, ohms);
        let can = can.iter().filter_map(|bus| judge(cx, bus, "CAN", ohms));
        let rs485 = rs485
            .iter()
            .filter_map(|bus| judge(cx, bus, "RS-485", ohms));
        can.chain(rs485).collect()
    }
}

/// What the relays on a way do without power
#[derive(Default)]
struct Relays {
    parts: BTreeSet<PartId>,
    latching_unknown: BTreeSet<PartId>,
    contact_unknown: BTreeSet<PartId>,
}

/// The relays on a way that can open it without power; `None` where every relay keeps it closed
fn opening(cx: &Ctx, way: &Way) -> Option<Relays> {
    let mut out = Relays::default();
    for (i, part) in way.parts.iter().enumerate() {
        if cx.classes().get(*part) != PartClass::Relay {
            continue;
        }
        let latching = latches(cx, *part);
        let contact = contact(cx, *part, [way.nets[i], way.nets[i + 1]]);
        if latching == Some(true) || contact == Some(Contact::Closed) {
            continue;
        }
        out.parts.insert(*part);
        if latching.is_none() {
            out.latching_unknown.insert(*part);
        }
        if contact.is_none() {
            out.contact_unknown.insert(*part);
        }
    }
    (!out.parts.is_empty()).then_some(out)
}

fn judge(cx: &Ctx, bus: &Bus, bus_name: &str, ohms: Ohms) -> Option<Finding> {
    let connector = *bus.connectors.first()?;
    if bus.stated_place(cx).is_some_and(|p| !p.end)
        || !matches!(bus.termination(cx, ohms), Termination::Selectable)
    {
        return None;
    }
    let ways: Vec<Way> = ways(cx, &bus.lines, ohms)
        .into_iter()
        .filter(|way| way.ohms >= ohms.min && !unread(cx, &way.parts))
        .filter(|way| way.parts.iter().all(|p| opens(cx, *p) == Opens::No))
        .collect();
    // A way that adds a net to another one leads through the coil of a relay
    let detour = |way: &Way| {
        ways.iter().any(|other| {
            other.nets.len() < way.nets.len() && other.nets.iter().all(|n| way.nets.contains(n))
        })
    };
    let mut relays = Relays::default();
    for way in ways.iter().filter(|way| !detour(way)) {
        // One way that stays closed is a termination without power
        let opening = opening(cx, way)?;
        relays.parts.extend(opening.parts);
        relays.latching_unknown.extend(opening.latching_unknown);
        relays.contact_unknown.extend(opening.contact_unknown);
    }
    if relays.parts.is_empty() {
        return None;
    }
    let resistors = resistors(cx, ways.iter().flat_map(|way| &way.parts));
    let start = format!(
        "{bus_name} bus of {} on {}: {}",
        designators(cx, bus.transceivers.iter().copied()),
        cx.board().part(connector).designator,
        designators(cx, relays.parts.iter().copied()),
    );
    let verb = if relays.parts.len() == 1 {
        "switches"
    } else {
        "switch"
    };
    let start = format!(
        "{start} {verb} the termination {}",
        designators(cx, resistors.iter().copied())
    );
    let mut unknown = Vec::new();
    if !relays.contact_unknown.is_empty() {
        let names = designators(cx, relays.contact_unknown.iter().copied());
        unknown.push(format!("which contact of {names} it uses"));
    }
    if !relays.latching_unknown.is_empty() {
        let names = designators(cx, relays.latching_unknown.iter().copied());
        unknown.push(format!("whether {names} latches"));
    }
    let message = if unknown.is_empty() {
        format!(
            "{start} with its open contact: the termination is absent until the board has power"
        )
    } else {
        format!(
            "{start}, and the schematic does not say {}: with an open contact that does not latch, the termination is absent until the board has power",
            unknown.join(" and ")
        )
    };
    Some(
        cx.finding(&META)
            .parts(relays.parts.iter().copied())
            .related_parts(resistors)
            .related_parts([connector])
            .related_parts(bus.transceivers.iter().copied())
            .related_nets(bus.lines.iter().flatten().copied())
            .message(message)
            .fix("where the bus must work while this board is off: a latching relay, the normally closed contact, a DIP switch or a solder jumper")
            .build(),
    )
}

inventory::submit!(Registered(&Ser25));

#[cfg(test)]
mod tests {
    #[test]
    fn terminations_without_power() {
        // K1 make contact, K4 nothing known, K5 contact unknown, K6 RS-485, K8 latching unknown. Quiet: K2 break
        // contact, K3 latching, K7 on a node in the middle, JP9 a jumper, K10 on a bus that stays on the board
        let found = crate::testing::report_with(
            &super::Ser25,
            "ser-25_termination_without_power",
            &crate::testing::with_project("ser-25_termination_without_power"),
        )
        .findings;
        let mut told: Vec<(String, bool, bool)> = found
            .iter()
            .map(|f| {
                let m = &f.message;
                let relay = m.split(": ").nth(1).and_then(|s| s.split(' ').next());
                (
                    relay.unwrap_or_default().to_string(),
                    m.contains("which contact"),
                    m.contains("latches"),
                )
            })
            .collect();
        told.sort();
        let want = [
            ("K1", false, false),
            ("K4", true, true),
            ("K5", true, false),
            ("K6", false, false),
            ("K8", false, true),
        ];
        let want: Vec<(String, bool, bool)> = want
            .iter()
            .map(|(k, contact, latching)| (k.to_string(), *contact, *latching))
            .collect();
        assert_eq!(told, want);
    }
}
