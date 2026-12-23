//! `CONN-1` No protection on lines going to connectors

use super::protect::{bus_of, guarded, joined, net_names};
use super::{connectors, contacts};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::class::{ConnectorKind, TransceiverKind};
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Conn1;

static META: CheckMeta = CheckMeta {
    id: "CONN-1",
    category: "CONN",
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
    params: &[Param {
        name: "series_min",
        default: 1000.0,
        unit: "ohm",
        doc: "the series resistance between a contact and an IC that counts as protection without a clamp",
        choices: &[],
    }],
};

/// Whether a cable, card or plug from outside the board's enclosure goes into a connector: what the project states,
/// else its kind. A header, a flat cable or a coaxial connector may be internal and is left out.
pub(crate) fn external(cx: &Ctx, connector: PartId) -> bool {
    let designator = &cx.board().part(connector).designator;
    if let Some(facts) = cx.config().connectors.get(designator) {
        if facts.hot_plug == Some(true) {
            return true;
        }
        if let Some(metres) = facts.cable_length {
            return metres > 0.0;
        }
    }
    let PartClass::Connector { kind: Some(kind) } = cx.classes().get(connector) else {
        return false;
    };
    matches!(
        kind,
        ConnectorKind::UsbA
            | ConnectorKind::UsbB
            | ConnectorKind::UsbMicro
            | ConnectorKind::UsbC
            | ConnectorKind::Hdmi
            | ConnectorKind::MicroHdmi
            | ConnectorKind::Rj45
            | ConnectorKind::Barrel
            | ConnectorKind::TerminalBlock
            | ConnectorKind::Card
    )
}

/// Whether a connector has the transformers of its lines inside: a centre tap among its pins
fn has_magnetics(cx: &Ctx, connector: PartId) -> bool {
    let b = cx.board();
    b.part(connector).pins.iter().any(|p| {
        let name = b.pin(*p).name.to_uppercase();
        name.split(|c: char| !c.is_ascii_alphabetic())
            .any(|word| matches!(word, "CT" | "TCT" | "RCT" | "TDCT" | "RDCT"))
    })
}

/// A signal pin of an IC that a strike on the line reaches. The bus pins of CAN, LIN, RS-485 and RS-232 transceivers
/// are left out: they are made for a cable.
fn exposed(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    let is_lin = matches!(
        class,
        PartClass::Transceiver {
            kind: Some(TransceiverKind::Lin)
        }
    );
    cx.fitted(p.part)
        && class.is_ic()
        && !is_lin
        && bus_of(cx, pin).is_none()
        && !p.no_connect
        && match p.etype.get() {
            Some(
                EcadPinType::Input
                | EcadPinType::Output
                | EcadPinType::Bidirectional
                | EcadPinType::TriState
                | EcadPinType::OpenCollector
                | EcadPinType::OpenEmitter,
            ) => true,
            Some(EcadPinType::PowerIn | EcadPinType::PowerOut | EcadPinType::NoConnect) => false,
            // The contacts of a relay or a module's mains input are typed like this too
            _ => class.is_programmable(),
        }
        && !matches!(
            cx.pins().what(pin),
            Some(PinUse::Supply | PinUse::Ground | PinUse::PowerOutput)
        )
}

/// A contact with the IC pins its line reaches unprotected
struct Bare {
    contact: PinId,
    net: NetId,
    ics: Vec<PinId>,
}

/// The contacts of a connector whose line reaches an IC with neither a clamp nor enough resistance on the way
fn bare(cx: &Ctx, connector: PartId) -> Vec<Bare> {
    let b = cx.board();
    let series_min = cx.param(&META, "series_min");
    // The ends of a part inside the connector, such as an LED of a jack
    let inside: BTreeSet<NetId> = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| e.part == connector)
        .flat_map(|e| [e.a, e.b])
        .collect();
    contacts(cx, connector)
        .into_iter()
        .filter(|(_, net)| !cx.power().is_power_net(*net) && !inside.contains(net))
        .filter_map(|(contact, net)| {
            let line = joined(cx, net, series_min);
            if line.keys().any(|n| guarded(cx, *n)) {
                return None;
            }
            let ics: Vec<PinId> = line
                .keys()
                .flat_map(|n| net_pins(b, *n))
                .filter(|p| exposed(cx, *p))
                .collect();
            (!ics.is_empty()).then_some(Bare { contact, net, ics })
        })
        .collect()
}

fn finding(cx: &Ctx, connector: PartId, lines: &[Bare]) -> Finding {
    let b = cx.board();
    let reference = &b.part(connector).designator;
    let nets: BTreeSet<NetId> = lines.iter().map(|l| l.net).collect();
    let parts: BTreeSet<PartId> = lines
        .iter()
        .flat_map(|l| &l.ics)
        .map(|p| b.pin(*p).part)
        .collect();
    let verb = if nets.len() == 1 { "goes" } else { "go" };
    let mut f = cx
        .finding(&META)
        .part(connector)
        .related_nets(nets.iter().copied())
        .related_parts(parts.iter().copied())
        .related_pins(lines.iter().map(|l| l.contact))
        .related_pins(lines.iter().flat_map(|l| l.ics.iter().copied()))
        .message(format!(
            "{} {verb} from {reference} to {} with no TVS, ESD array or clamp diode: a discharge into the connector \
             goes into the IC",
            net_names(cx, &nets),
            designators(cx, parts.iter().copied()),
        ));
    for line in lines {
        f = f.input(b.pin_name(line.contact), &b.net(line.net).name);
    }
    f.fix(format!(
        "a TVS or ESD array on each line at the connector, with a low enough capacitance for the signal. If \
         {reference} is only reached inside the enclosure, set `cable_length = 0` under `[connectors.{reference}]` \
         in the project file"
    ))
    .build()
}

impl Check for Conn1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every connector that takes a cable, card or plug from outside, by its kind or the project file: the signal
    /// contacts that reach an IC pin with no clamp on the way and less series resistance than `series_min`, in one
    /// finding per connector
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        connectors(cx)
            .into_iter()
            .filter(|c| external(cx, *c) && !has_magnetics(cx, *c))
            .filter_map(|c| {
                let lines = bare(cx, c);
                (!lines.is_empty()).then(|| finding(cx, c, &lines))
            })
            .collect()
    }
}

inventory::submit!(Registered(&Conn1));

#[cfg(test)]
mod tests {
    #[test]
    fn bare_lines() {
        // J1 (USB) straight to U1, J2 (a header with a cable in the project file) over 100 Ω. Quiet: J3 (USB with a
        // TVS per line), J4 (a header), J5 (10 kΩ in series), J6 (a CAN bus), J7 (a terminal block the project file
        // calls internal). J8's diode only leads to another signal; J9 has diodes to a rail and ground, J10 a diode to
        // a net with a TVS
        let found = crate::testing::fingerprints(&super::Conn1, "conn-1_bare_lines");
        assert_eq!(
            found,
            ["CONN-1:part J1", "CONN-1:part J2", "CONN-1:part J8"],
            "{found:?}"
        );
    }
}
