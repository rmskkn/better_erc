//! What the checks on differential lines share: the parts at the two ends of a line, the way between them through
//! series parts, and the USB 2.0 ports of the board

use crate::Ctx;
use crate::meta::Param;
use crate::usb::connected;
use erc_analysis::conduction::{Element, Limits, Mode, Path};
use erc_analysis::connector::{TypeCPin, type_c_pin};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::usb_data;
use erc_analysis::names::Half;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The setting that limits the way between two ends of a line
pub(super) const MAX_HOPS: Param = Param {
    name: "max_hops",
    default: 4.0,
    unit: "parts",
    doc: "how many parts in series (resistors, chokes, switches, capacitors) a line may pass between its two ends",
    choices: &[],
};

/// A USB connector, plug or receptacle
pub(super) fn is_usb_connector(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Connector {
            kind: Some(
                ConnectorKind::UsbA
                    | ConnectorKind::UsbB
                    | ConnectorKind::UsbMicro
                    | ConnectorKind::UsbC
            )
        }
    )
}

/// Whether a line can end at the part: an IC that sends or receives, or a part of unknown class such as a compute
/// module. Switches and translators pass a line on.
pub(super) fn is_endpoint(class: PartClass) -> bool {
    class == PartClass::Unknown
        || (class.is_ic()
            && !matches!(
                class,
                PartClass::AnalogSwitch | PartClass::Translator { .. } | PartClass::Isolator
            ))
}

/// The net of a pin that ends a line: connected, no rail, and not passed on by a channel of the pin's own part
pub(super) fn end_net(cx: &Ctx, pin: PinId) -> Option<NetId> {
    let part = cx.board().pin(pin).part;
    let net = connected(cx, pin).filter(|n| !cx.power().is_power_net(*n))?;
    let passed_on = cx.conduction().edges_at(net).any(|e| e.part == part);
    (!passed_on).then_some(net)
}

/// The USB 2.0 data line a USB connector's or an IC's pin is: by a Type-C contact's number, by its name, or by the
/// MCU vendor's pin data (`PA12`)
pub(crate) fn usb_half(cx: &Ctx, pin: PinId) -> Option<Half> {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    if is_usb_connector(class) {
        return match type_c_pin(p) {
            Some(TypeCPin::Dp { .. }) => Some(Half::Pos),
            Some(TypeCPin::Dn { .. }) => Some(Half::Neg),
            _ => usb_data(&p.name),
        };
    }
    if !is_endpoint(class) {
        return None;
    }
    usb_data(&p.name)
        .or_else(|| plain_half(cx, pin))
        .or_else(|| {
            let functions = cx.mcu_pins().pins.get(&pin)?;
            functions
                .signals
                .iter()
                .filter(|s| s.peripheral.starts_with("USB"))
                .find_map(|s| match s.signal.as_str() {
                    "DP" => Some(Half::Pos),
                    "DM" => Some(Half::Neg),
                    _ => None,
                })
        })
}

/// The line of an IC's pin named `DP` or `DM` alone: USB when the part has both, as `DP` is DisplayPort's name too
fn plain_half(cx: &Ctx, pin: PinId) -> Option<Half> {
    let b = cx.board();
    let p = b.pin(pin);
    let (half, other) = match p.name.as_str() {
        "DP" => (Half::Pos, "DM"),
        "DM" => (Half::Neg, "DP"),
        _ => return None,
    };
    let mut pins = b.part(p.part).pins.iter();
    pins.any(|q| b.pin(*q).name == other).then_some(half)
}

/// Whether an element leaves the line it is in one line of the pair, neither driven anew nor rectified
fn keeps_line(element: Element) -> bool {
    matches!(
        element,
        Element::Resistor(_)
            | Element::Capacitor(_)
            | Element::Inductor
            | Element::Ferrite
            | Element::Short
            | Element::Fuse
            | Element::Switch
            | Element::PassGate
    )
}

/// The way from `from` to each net a signal on it reaches as the same line, `from` itself first
pub(super) fn line_paths(cx: &Ctx, from: NetId, modes: &[Mode], max_hops: usize) -> Vec<Path> {
    let graph = cx.conduction();
    let limits = Limits {
        parts_max: max_hops,
        ..Limits::default()
    };
    let mut out = vec![Path {
        end: from,
        edges: Vec::new(),
        ohms: Some(0.0),
    }];
    let mut seen = BTreeSet::from([from]);
    for mode in modes {
        for path in graph.reach(cx.power(), from, *mode, limits) {
            let same_line = path
                .edges
                .iter()
                .all(|i| keeps_line(graph.edges[*i].element));
            if same_line && !cx.power().is_power_net(path.end) && seen.insert(path.end) {
                out.push(path);
            }
        }
    }
    out
}

/// One data line of a USB 2.0 port
pub(super) struct UsbLine {
    pub half: Half,
    /// The transceiver's pin and its net
    pub pin: PinId,
    pub net: NetId,
    /// The way to the far end
    pub path: Path,
}

/// D+ and D- of a transceiver on their way to a USB connector or another transceiver
pub(super) struct UsbPort {
    pub phy: PartId,
    pub far: PartId,
    pub lines: Vec<UsbLine>,
}

/// The USB 2.0 ports of the board, each seen from its transceiver, those at a connector first. Lines that reach the
/// other line's pins are left out: `HS-7` and `HS-10` judge them.
pub(super) fn usb_ports(cx: &Ctx, max_hops: usize) -> Vec<UsbPort> {
    let b = cx.board();
    let mut found: BTreeMap<(PartId, PartId), Vec<UsbLine>> = BTreeMap::new();
    for phy in cx.view().fitted_components() {
        if cx.classes().get(phy).is_connector() {
            continue;
        }
        for &pin in &b.part(phy).pins {
            let (Some(half), Some(net)) = (usb_half(cx, pin), end_net(cx, pin)) else {
                continue;
            };
            for path in line_paths(cx, net, &[Mode::Logic], max_hops) {
                let fars: BTreeSet<PartId> = net_pins(b, path.end)
                    .filter(|p| usb_half(cx, *p) == Some(half) && end_net(cx, *p).is_some())
                    .map(|p| b.pin(p).part)
                    .filter(|p| *p != phy && cx.fitted(*p))
                    .collect();
                for far in fars {
                    let lines = found.entry((phy, far)).or_default();
                    // The nearest contact of a connector that has the line twice
                    if lines.iter().all(|l| l.pin != pin) {
                        lines.push(UsbLine {
                            half,
                            pin,
                            net,
                            path: path.clone(),
                        });
                    }
                }
            }
        }
    }
    let mut ports: Vec<UsbPort> = found
        .into_iter()
        .filter(|(_, lines)| {
            [Half::Pos, Half::Neg]
                .iter()
                .all(|h| lines.iter().any(|l| l.half == *h))
        })
        .map(|((phy, far), lines)| UsbPort { phy, far, lines })
        .collect();
    ports.sort_by_key(|p| !cx.classes().get(p.far).is_connector());
    ports
}
