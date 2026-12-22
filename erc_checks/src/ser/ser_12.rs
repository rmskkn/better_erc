//! `SER-12` RS-485 A/B or CAN H/L swapped against the connector's documented pinout

use super::bus_termination::{Bus, Ohms, buses};
use super::bus_transceiver::{can_lines, can_transceivers, rs485_lines, rs485_transceivers};
use super::ser_20::is_de9;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::interface::can_line;
use erc_analysis::names::Half;
use erc_model::{Facts, PartId, PinId, Provenance};

pub struct Ser12;

static META: CheckMeta = CheckMeta {
    id: "SER-12",
    category: "SER",
    severity: Severity::Error,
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
    params: &[Param {
        name: "max_series",
        default: 47.0,
        unit: "ohm",
        doc: "the largest resistor in series with a line that the line is followed through",
        choices: &[],
    }],
};

/// CAN on a 9-pin D-sub: the pins of CAN_L and CAN_H
const DE9_CAN: [(&str, Half); 2] = [("2", Half::Neg), ("7", Half::Pos)];
/// Where that pinout is written
const DE9_DOC: &str = "CiA 106 (before: CiA 303-1) table 2, D-sub 9-pin connector";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Can,
    Rs485,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Can => "CAN",
            Kind::Rs485 => "RS-485",
        }
    }

    fn line(self, half: Half) -> &'static str {
        match (self, half) {
            (Kind::Can, Half::Pos) => "CANH",
            (Kind::Can, Half::Neg) => "CANL",
            (Kind::Rs485, Half::Pos) => "A",
            (Kind::Rs485, Half::Neg) => "B",
        }
    }

    /// The line a pinout's signal name states
    fn half(self, signal: &str) -> Option<Half> {
        match self {
            Kind::Can => can_line(signal),
            Kind::Rs485 => rs485_half(signal),
        }
    }
}

/// `A`, `RS485_A`, `RS-485 B`, `485B`
fn rs485_half(signal: &str) -> Option<Half> {
    let text: String = signal
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let line = text.strip_prefix("RS").unwrap_or(&text);
    match line.strip_prefix("485").unwrap_or(line) {
        "A" => Some(Half::Pos),
        "B" => Some(Half::Neg),
        _ => None,
    }
}

/// A contact on a line of the bus whose pinout names a line
struct Contact {
    pin: PinId,
    carries: Half,
    stated: Half,
    source: Provenance,
}

impl Check for Ser12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The contacts of a connector on the lines of a CAN or RS-485 transceiver, against the line the connector's
    /// internals name for the contact, or for CAN on a 9-pin D-sub without them against the pinout of CiA. A D-sub
    /// counts only with both lines exchanged: one line elsewhere is another pinout.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        // The range of a termination plays no part here
        let ohms = Ohms {
            min: 0.0,
            max: 0.0,
            series_max: cx.param(&META, "max_series"),
        };
        let can = buses(cx, can_transceivers(cx), can_lines, ohms);
        let rs485 = buses(cx, rs485_transceivers(cx), rs485_lines, ohms);
        let can = can.iter().map(|bus| (Kind::Can, bus));
        let rs485 = rs485.iter().map(|bus| (Kind::Rs485, bus));
        can.chain(rs485)
            .flat_map(|(kind, bus)| {
                bus.connectors
                    .iter()
                    .filter_map(move |connector| judge(cx, kind, bus, *connector))
            })
            .collect()
    }
}

/// The line of the bus a contact carries
fn carried(cx: &Ctx, bus: &Bus, pin: PinId) -> Option<Half> {
    let net = cx.board().pin(pin).net?;
    let [high, low] = &bus.lines;
    if high.contains(&net) {
        Some(Half::Pos)
    } else {
        low.contains(&net).then_some(Half::Neg)
    }
}

fn judge(cx: &Ctx, kind: Kind, bus: &Bus, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let pins = &b.part(connector).pins;
    let by_internals = |pin: PinId| {
        let role = b.internals.roles.get(&pin).and_then(Facts::resolve)?;
        Some((kind.half(&role.value.signal)?, role.source.clone()))
    };
    // A pinout that names a line on any pin speaks for the whole connector
    let described = pins.iter().any(|p| by_internals(*p).is_some());
    let standard = !described && kind == Kind::Can && is_de9(cx, connector);
    let by_standard = |pin: PinId| {
        let number = b.pin(pin).number.as_str();
        let (_, half) = DE9_CAN.iter().find(|(n, _)| *n == number)?;
        let doc = DE9_DOC.to_owned();
        Some((*half, Provenance::Datasheet { doc }))
    };
    let wrong: Vec<Contact> = pins
        .iter()
        .filter_map(|pin| {
            let carries = carried(cx, bus, *pin)?;
            let (stated, source) = if standard {
                by_standard(*pin)?
            } else {
                by_internals(*pin)?
            };
            (carries != stated).then_some(Contact {
                pin: *pin,
                carries,
                stated,
                source,
            })
        })
        .collect();
    if wrong.is_empty() || standard && wrong.len() < DE9_CAN.len() {
        return None;
    }
    Some(finding(cx, kind, bus, connector, wrong))
}

fn finding(cx: &Ctx, kind: Kind, bus: &Bus, connector: PartId, wrong: Vec<Contact>) -> Finding {
    let b = cx.board();
    let contacts: Vec<String> = wrong
        .iter()
        .map(|c| {
            format!(
                "{} carries {}, where the pinout has {}",
                b.pin_name(c.pin),
                kind.line(c.carries),
                kind.line(c.stated)
            )
        })
        .collect();
    let transceivers = || bus.transceivers.iter().copied();
    let mut finding = cx
        .finding(&META)
        .part(connector)
        .parts(transceivers())
        .related_pins(wrong.iter().map(|c| c.pin))
        .related_nets(bus.lines.iter().flatten().copied())
        .message(format!(
            "{} bus of {} on {}: {}",
            kind.name(),
            designators(cx, transceivers()),
            b.part(connector).designator,
            and_list(&contacts)
        ));
    for c in wrong {
        finding = finding.fact(
            format!("{} by the pinout", b.pin_name(c.pin)),
            kind.line(c.stated),
            c.source,
        );
    }
    finding
        .fix("exchange the two lines at the connector, or correct the stated pinout")
        .build()
}

inventory::submit!(Registered(&Ser12));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rs485_signal_names() {
        for (name, half) in [
            ("A", Some(Half::Pos)),
            ("RS485_A", Some(Half::Pos)),
            ("RS-485 B", Some(Half::Neg)),
            ("485b", Some(Half::Neg)),
            ("GND", None),
            ("D+", None),
        ] {
            assert_eq!(rs485_half(name), half, "{name}");
        }
    }

    #[test]
    fn swapped_connectors() {
        // Swapped: the D-sub J1, the terminals J3 (CAN) and J5 (RS-485) against the project's pinout. Right: the D-sub
        // J2, J4 and J6, J7 without a pinout, and the D-sub J8, whose own pinout the project states
        let found = crate::testing::fingerprints(&Ser12, "ser-12_swapped_bus_lines");
        assert_eq!(
            found,
            [
                "SER-12:part J1|part U1",
                "SER-12:part J3|part U3",
                "SER-12:part J5|part U5",
            ],
            "{found:?}"
        );
    }
}
