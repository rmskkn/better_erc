//! `ETH-10` PoE powered device without isolation or without its classification or detection resistor

use super::eth_ports::{carries_supply, joined, may_be_driven};
use super::eth_straps::datasheet;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::part_data::{PoeResistor, PoweredDevice};
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Eth10;

static META: CheckMeta = CheckMeta {
    id: "ETH-10",
    category: "ETH",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Eth10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The PoE powered device controllers the part database describes: the classification and detection resistors
    /// that the datasheet asks for, and USB and HDMI connectors on the negative supply of the cable side
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let Some(device) = &entry.data.powered_device else {
                continue;
            };
            if !cx.fitted(*part) {
                continue;
            }
            let resistors = [
                ("detection", &device.detection),
                ("classification", &device.classification),
            ];
            for (what, resistor) in resistors {
                if let Some(resistor) = resistor {
                    out.extend(without_resistor(cx, *part, what, resistor));
                }
            }
            out.extend(not_isolated(cx, *part, device));
        }
        out
    }
}

/// The one pin of a part with this name
fn pin(cx: &Ctx, part: PartId, name: &str) -> Option<PinId> {
    match named_pins(cx.view(), part, &[name.to_owned()])[..] {
        [pin] => Some(pin),
        _ => None,
    }
}

/// The finding on a resistor that is not there, or whose value the datasheet does not allow
fn without_resistor(cx: &Ctx, part: PartId, what: &str, wanted: &PoeResistor) -> Option<Finding> {
    let b = cx.board();
    let from = pin(cx, part, &wanted.pin)?;
    let to = pin(cx, part, &wanted.to)?;
    let to_net = b.pin(to).net?;
    let effect = match what {
        "detection" => "the power source does not find the device and gives no power",
        _ => "the power source cannot tell how much power the device draws",
    };
    let (parts, message) = match connected(cx, from) {
        None => (
            Vec::new(),
            format!("{} is open: {effect}", pin_list(cx, &[from])),
        ),
        Some(net) => {
            let graph = cx.conduction();
            // Two resistors side by side make a value that no single path gives
            let beside = graph
                .edges_at(net)
                .filter(|e| matches!(e.element, Element::Resistor(_)))
                .count();
            if net == to_net || beside > 1 {
                return None;
            }
            let limits = Limits {
                parts_max: 3,
                ..Limits::default()
            };
            let paths = graph.reach(cx.power(), net, Mode::Dc, limits);
            match paths.into_iter().find(|p| p.end == to_net) {
                None if may_be_driven(cx, net, part) => return None,
                None => (
                    Vec::new(),
                    format!(
                        "no {what} resistor from {} to {}: {effect}",
                        pin_list(cx, &[from]),
                        pin_list(cx, &[to])
                    ),
                ),
                Some(path) => {
                    let only_resistors = path
                        .edges
                        .iter()
                        .all(|i| matches!(graph.edges[*i].element, Element::Resistor(_)));
                    let ohms = path.ohms.filter(|_| only_resistors)?;
                    let low = wanted.ohms.min.is_some_and(|min| ohms < min);
                    let high = wanted.ohms.max.is_some_and(|max| ohms > max);
                    if !low && !high {
                        return None;
                    }
                    let parts: Vec<PartId> = graph.parts(&path).collect();
                    let message = format!(
                        "the {what} resistor of {}, {}, is {}, outside {}",
                        pin_list(cx, &[from]),
                        designators(cx, parts.iter().copied()),
                        format_si(ohms, Unit::Ohm),
                        range(wanted)
                    );
                    (parts, message)
                }
            }
        }
    };
    let mut f = cx
        .finding(&META)
        .pin(from)
        .related_parts([part])
        .related_parts(parts.iter().copied())
        .related_pins([to])
        .message(format!(
            "PoE powered device {}: {message}",
            designators(cx, [part])
        ))
        .fact(
            format!("{what} resistor"),
            range(wanted),
            datasheet(&wanted.ohms.doc),
        );
    for resistor in parts {
        let value = cx.values().get(resistor);
        if let Some(source) = &value.source {
            f = f.fact(designators(cx, [resistor]), &value.text, source.clone());
        }
        f = f.input(designators(cx, [resistor]), &value.text);
    }
    Some(
        f.fix(format!(
            "a {what} resistor of {} from {} to {}",
            range(wanted),
            wanted.pin,
            wanted.to
        ))
        .build(),
    )
}

/// `23.75 kΩ to 26.25 kΩ`, or the one value the datasheet gives
fn range(wanted: &PoeResistor) -> String {
    let ohms = |v: f64| format_si(v, Unit::Ohm);
    match (wanted.ohms.min, wanted.ohms.max, wanted.ohms.typ) {
        (Some(min), Some(max), _) => format!("{} to {}", ohms(min), ohms(max)),
        (_, _, Some(typ)) => ohms(typ),
        (Some(min), None, None) => format!("{} or more", ohms(min)),
        (None, Some(max), None) => format!("{} or less", ohms(max)),
        (None, None, None) => String::new(),
    }
}

/// A connector by which another device's ground comes onto the board
fn brings_ground(class: PartClass) -> bool {
    use ConnectorKind as K;
    matches!(
        class,
        PartClass::Connector {
            kind: Some(K::UsbA | K::UsbB | K::UsbMicro | K::UsbC | K::Hdmi | K::MicroHdmi)
        }
    )
}

/// The finding on USB and HDMI connectors whose ground is the negative supply of the cable
fn not_isolated(cx: &Ctx, part: PartId, device: &PoweredDevice) -> Option<Finding> {
    let b = cx.board();
    let [_, negative] = &device.inputs;
    let cable_side: BTreeSet<NetId> = [negative, &device.output]
        .into_iter()
        .filter_map(|name| b.pin(pin(cx, part, name)?).net)
        .flat_map(|net| joined(cx, net, carries_supply, |_| false))
        .collect();
    let mut connectors: BTreeSet<PartId> = BTreeSet::new();
    let mut shared: BTreeSet<NetId> = BTreeSet::new();
    for connector in cx.view().fitted_components() {
        if !brings_ground(cx.classes().get(connector)) {
            continue;
        }
        for net in b.part(connector).pins.iter().filter_map(|p| b.pin(*p).net) {
            if cable_side.contains(&net) && cx.power().is_ground(net) {
                connectors.insert(connector);
                shared.insert(net);
            }
        }
    }
    if connectors.is_empty() {
        return None;
    }
    let names: Vec<&str> = shared.iter().map(|n| b.net(*n).name.as_str()).collect();
    Some(
        cx.finding(&META)
            .part(part)
            .parts(connectors.iter().copied())
            .related_nets(shared.iter().copied())
            .message(format!(
                "PoE powered device {}: its cable side is not isolated from {} (both on {}), so a device plugged in there grounds the network cable",
                designators(cx, [part]),
                designators(cx, connectors.iter().copied()),
                names.join(", ")
            ))
            .fact(
                "cable side",
                format!("{negative} and {}", device.output),
                datasheet(&device.doc),
            )
            .fix("an isolated converter (flyback, active clamp forward) between the powered device and the rest of the board")
            .build(),
    )
}

inventory::submit!(Registered(&Eth10));

#[cfg(test)]
mod tests {
    #[test]
    fn powered_devices() {
        // Right: U1 with both resistors on an isolated supply; U4, whose interface has them inside or needs none
        let found = crate::testing::fingerprints(&super::Eth10, "eth-10_powered_device");
        assert_eq!(
            found,
            [
                "ETH-10:part J1|part U2",
                "ETH-10:pin U2.3",
                "ETH-10:pin U3.2",
            ],
            "{found:?}"
        );
    }
}
