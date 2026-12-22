//! `USB-17` Micro-B or Mini-B ID pin floating on an OTG port, or wired on a device-only port

use super::usb_vbus_ports::usb_kind;
use super::{connected, port_role, vbus_nets};
use crate::meta::*;
use crate::project_file::intent::UsbRole;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::connector::is_plug;
use erc_analysis::graph::net_pins;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Usb17;

static META: CheckMeta = CheckMeta {
    id: "USB-17",
    category: "USB",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// The texts a part is described by, lower case, as words
fn words(cx: &Ctx, part: PartId) -> Vec<String> {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        p.lib_id.as_str(),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
        p.field("Footprint").unwrap_or(""),
    ]
    .iter()
    .flat_map(|text| text.split(|c: char| !c.is_ascii_alphanumeric()))
    .filter(|word| !word.is_empty())
    .map(str::to_lowercase)
    .collect()
}

/// The ID pin of a Micro or Mini receptacle
fn id_pin(cx: &Ctx, connector: PartId) -> Option<PinId> {
    let b = cx.board();
    b.part(connector).pins.iter().copied().find(|p| {
        matches!(
            b.pin(*p).name.to_uppercase().as_str(),
            "ID" | "USB_ID" | "OTG_ID"
        )
    })
}

/// What an ID net leads to
#[derive(Default)]
struct Reached {
    /// IC pins that can read it
    pins: BTreeSet<PinId>,
    /// The parts on the way to a ground, none for the net itself on it
    ground: Option<BTreeSet<PartId>>,
    /// A rail, a connector or a part of unknown class
    unknown: bool,
}

impl Reached {
    fn is_open(&self) -> bool {
        self.pins.is_empty() && self.ground.is_none() && !self.unknown
    }
}

/// What the ID pin `id` leads to over resistors, switches and transistors
fn reached(cx: &Ctx, id: PinId) -> Reached {
    let mut out = Reached::default();
    let Some(start) = connected(cx, id) else {
        return out;
    };
    let b = cx.board();
    let power = cx.power();
    if power.is_ground(start) {
        out.ground = Some(BTreeSet::new());
        return out;
    }
    if power.is_power_net(start) {
        out.unknown = true;
        return out;
    }
    let mut nets: BTreeSet<NetId> = BTreeSet::from([start]);
    let graph = cx.conduction();
    for path in graph.reach(power, start, Mode::Logic, Limits::default()) {
        if power.is_ground(path.end) {
            // A transistor or a switch to ground may be off
            let fixed = path
                .edges
                .iter()
                .all(|i| graph.edges[*i].passes(graph.edges[*i].a, Mode::Dc));
            if fixed {
                out.ground = Some(graph.parts(&path).collect());
            }
        } else if !power.is_power_net(path.end) {
            nets.insert(path.end);
        }
    }
    let connector = b.pin(id).part;
    for pin in nets.iter().flat_map(|net| net_pins(b, *net)) {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        if part == connector || !cx.fitted(part) {
            continue;
        }
        if class.is_ic() {
            // A diode array on the ID line protects it, it does not read it
            let protects = words(cx, part)
                .iter()
                .any(|w| matches!(w.as_str(), "esd" | "tvs" | "protection" | "suppressor"));
            if !protects {
                out.pins.insert(pin);
            }
        } else if class.is_connector() || class == PartClass::Unknown {
            out.unknown = true;
        }
    }
    out
}

/// What a port is meant to be, and what says so
struct Meant {
    role: UsbRole,
    why: String,
    parts: Vec<PartId>,
    source: Option<Provenance>,
}

/// The role of a Micro or Mini port: what the project file states; else On-The-Go for an AB receptacle and for one
/// whose VBUS a load switch feeds from the board; else a device where VBUS only feeds the board. `None` where nothing
/// says.
fn meant(cx: &Ctx, connector: PartId) -> Option<Meant> {
    let b = cx.board();
    let reference = &b.part(connector).designator;
    let stated = cx
        .config()
        .connectors
        .get(reference)
        .and_then(|facts| facts.usb_role);
    if let Some(role) = stated {
        return Some(Meant {
            role,
            why: "by the project file".to_owned(),
            parts: Vec::new(),
            source: Some(Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("connectors.{reference}.usb_role"),
            }),
        });
    }
    if words(cx, connector)
        .iter()
        .any(|w| matches!(w.as_str(), "ab" | "microab" | "miniab"))
    {
        return Some(Meant {
            role: UsbRole::Otg,
            why: "an AB receptacle takes the A plug of a host cable".to_owned(),
            parts: Vec::new(),
            source: None,
        });
    }
    let port = port_role(cx, connector, &BTreeSet::new());
    let switches: Vec<PartId> = port
        .parts
        .iter()
        .copied()
        .filter(|p| cx.classes().get(*p) == PartClass::LoadSwitch)
        .collect();
    let role = match (port.sources, port.sinks) {
        (true, _) if !switches.is_empty() => UsbRole::Otg,
        (false, true) => UsbRole::Device,
        _ => return None,
    };
    Some(Meant {
        role,
        why: port.why.join("; "),
        parts: port.parts,
        source: None,
    })
}

/// The ID pin of an On-The-Go port that leads to nothing
fn open(id: &str) -> String {
    format!(
        "{id} leads to no controller: an On-The-Go adapter goes unnoticed and the port never becomes a host"
    )
}

/// The ID pin of a device port that leads somewhere
fn wired(cx: &Ctx, id: &str, reached: &Reached) -> String {
    let mut to = Vec::new();
    if !reached.pins.is_empty() {
        let pins: Vec<PinId> = reached.pins.iter().copied().collect();
        to.push(pin_list(cx, &pins));
    }
    if let Some(parts) = &reached.ground {
        let over = designators(cx, parts.iter().copied());
        to.push(if over.is_empty() {
            "ground".to_owned()
        } else {
            format!("ground over {over}")
        });
    }
    format!(
        "{id} goes to {}: the pin tells an On-The-Go port which plug is in, and does nothing here",
        and_list(&to)
    )
}

impl Check for Usb17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The ID pin of each Micro and Mini receptacle against what the port is meant to be: open on an On-The-Go port,
    /// or on an IC or a ground on a device port
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for connector in cx.view().fitted_components() {
            let small = matches!(
                usb_kind(cx, connector),
                Some(ConnectorKind::UsbMicro | ConnectorKind::UsbB)
            );
            if !small || is_plug(b, connector) {
                continue;
            }
            let Some(id) = id_pin(cx, connector) else {
                continue;
            };
            let Some(meant) = meant(cx, connector) else {
                continue;
            };
            let reached = reached(cx, id);
            let name = pin_list(cx, &[id]);
            let (port, what, fix) = match meant.role {
                UsbRole::Otg if reached.is_open() => (
                    "On-The-Go",
                    open(&name),
                    "ID to the controller's ID input with its pull-up, and a switch that feeds VBUS as a host",
                ),
                UsbRole::Device if !reached.pins.is_empty() || reached.ground.is_some() => (
                    "device",
                    wired(cx, &name, &reached),
                    "ID open on a Micro-B or Mini-B receptacle; or state `usb_role` for the connector in the project file",
                ),
                _ => continue,
            };
            let mut f = cx
                .finding(&META)
                .part(connector)
                .pin(id)
                .related_parts(meant.parts.iter().copied())
                .related_parts(reached.ground.into_iter().flatten())
                .related_pins(reached.pins.iter().copied())
                .related_nets(vbus_nets(cx, connector))
                .message(format!(
                    "USB {port} port {} ({}): {what}",
                    b.part(connector).designator,
                    meant.why
                ));
            if let Some(source) = meant.source {
                f = f.fact("USB role", port, source);
            }
            out.push(f.fix(fix).build());
        }
        out
    }
}

inventory::submit!(Registered(&Usb17));

#[cfg(test)]
mod tests {
    #[test]
    fn id_pins() {
        // Open on J1 (an AB receptacle), J2 (a load switch feeds VBUS) and J3 (On-The-Go by the project file); wired
        // on the device ports J4 (to U4) and J5 (to ground). J6 (device, open), J7 (AB, on U7) and J8 (a host with
        // its ID grounded) quiet
        let found = crate::testing::fingerprints(&super::Usb17, "usb-17_id_pin");
        assert_eq!(
            found,
            [
                "USB-17:part J1|pin J1.4",
                "USB-17:part J2|pin J2.4",
                "USB-17:part J3|pin J3.4",
                "USB-17:part J4|pin J4.4",
                "USB-17:part J5|pin J5.4"
            ],
            "{found:?}"
        );
    }
}
