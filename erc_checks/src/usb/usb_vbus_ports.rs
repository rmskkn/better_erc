//! What the VBUS and CC checks ask of a USB port: whether it is a device port, how high its VBUS can go, which IC
//! pins terminate its CC lines, and what holds a net below a limit. Shared by `USB-2`, `USB-5`, `USB-7` and `USB-13`.

use super::usb_vbus::cc_pulls;
use super::{cc_path, connected, pin, port_role, vbus_nets};
use crate::Ctx;
use crate::meta::{CheckMeta, Param};
use crate::mux::pin_names;
use crate::text::designators;
use erc_analysis::conduction::Element;
use erc_analysis::connector::{TypeCPin, is_plug};
use erc_analysis::graph::net_pins;
use erc_analysis::power_tree::VoltageBy;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub(crate) const VBUS_MAX: Param = Param {
    name: "vbus_max",
    default: 5.5,
    unit: "V",
    doc: "the highest VBUS of a port with no USB Power Delivery and no voltage in the project file",
    choices: &[],
};

pub(crate) const PD_VBUS_MAX: Param = Param {
    name: "pd_vbus_max",
    default: 20.0,
    unit: "V",
    doc: "the highest VBUS taken for a port with a USB Power Delivery controller on CC, unless the project file \
          states the net's voltage",
    choices: &[],
};

/// The kind of a fitted USB connector; `None` for any other part
pub(crate) fn usb_kind(cx: &Ctx, part: PartId) -> Option<ConnectorKind> {
    let PartClass::Connector { kind: Some(kind) } = cx.classes().get(part) else {
        return None;
    };
    matches!(
        kind,
        ConnectorKind::UsbA | ConnectorKind::UsbB | ConnectorKind::UsbMicro | ConnectorKind::UsbC
    )
    .then_some(kind)
}

/// The CC contacts of a Type-C connector with their nets: both of a receptacle, the one of a plug (its B5 is VCONN)
pub(crate) fn cc_lines(cx: &Ctx, connector: PartId) -> Vec<(PinId, NetId)> {
    let roles: &[TypeCPin] = if is_plug(cx.board(), connector) {
        &[TypeCPin::Cc1]
    } else {
        &[TypeCPin::Cc1, TypeCPin::Cc2]
    };
    roles
        .iter()
        .filter_map(|role| pin(cx, connector, *role))
        .filter_map(|p| Some((p, connected(cx, p)?)))
        .collect()
}

/// An IC pin that switches a termination of its own onto a CC line
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CcController {
    pub part: PartId,
    pub pin: PinId,
    /// A UCPD peripheral of an MCU; else a controller known by its pin name
    pub ucpd: bool,
}

/// The IC pins on a CC line that terminate it: `line` is every net the line runs over ([`cc_path`])
pub(crate) fn cc_controllers(cx: &Ctx, line: &BTreeSet<NetId>) -> Vec<CcController> {
    let b = cx.board();
    let mut out = Vec::new();
    for pin in line.iter().flat_map(|n| net_pins(b, *n)) {
        let p = b.pin(pin);
        let class = cx.classes().get(p.part);
        if !cx.fitted(p.part) || !class.is_ic() {
            continue;
        }
        let ucpd = is_ucpd_cc(cx, pin);
        let named = !class.is_programmable()
            && matches!(p.name.to_uppercase().as_str(), "CC" | "CC1" | "CC2")
            && !is_port_protector(cx, p.part);
        if ucpd || named {
            out.push(CcController {
                part: p.part,
                pin,
                ucpd,
            });
        }
    }
    out
}

/// Whether an MCU's pin is a CC pin of its UCPD, by the vendor's pin data, else by the symbol's pin names. A pin whose
/// chosen alternate is another function is not.
pub(super) fn is_ucpd_cc(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let by_name = |name: &str| {
        name.to_uppercase()
            .split('/')
            .any(|f| f.starts_with("UCPD") && (f.ends_with("_CC1") || f.ends_with("_CC2")))
    };
    if let Some(alternate) = b.pin(pin).alt.as_deref() {
        return by_name(alternate);
    }
    match cx.mcu_pins().pins.get(&pin) {
        Some(mcu) => mcu.signals.iter().any(|s| {
            s.peripheral.starts_with("UCPD") && matches!(s.signal.as_str(), "CC1" | "CC2")
        }),
        None => pin_names(b, pin).into_iter().any(by_name),
    }
}

/// A port protector: it has a connector side (`C_CC1`, `CC1c`) beside its system side (`CC1`)
fn is_port_protector(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .map(|p| b.pin(*p).name.to_uppercase())
        .any(|name| name.starts_with("C_CC") || matches!(name.as_str(), "CC1C" | "CC2C"))
}

/// Whether a CC controller negotiates USB Power Delivery: a UCPD, or a part whose symbol or description says so
fn negotiates_pd(cx: &Ctx, controller: &CcController) -> bool {
    if controller.ucpd {
        return true;
    }
    let b = cx.board();
    let p = b.part(controller.part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ]
    .iter()
    .any(|text| {
        let text = text.to_lowercase();
        text.contains("power delivery")
            || text
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| word == "pd")
    })
}

/// The highest voltage a port's VBUS can take
#[derive(Clone, Debug)]
pub(crate) struct PortVbus {
    pub volts: f64,
    pub source: Provenance,
    /// The parts that negotiate it, when a Power Delivery controller is the reason
    pub controllers: BTreeSet<PartId>,
}

/// The highest VBUS of the USB connector `connector`: what the project states, a net name's voltage above 5 V, 20 V
/// behind a Power Delivery controller, else what USB allows without one. `meta` declares [`VBUS_MAX`] and
/// [`PD_VBUS_MAX`].
pub(crate) fn port_vbus(cx: &Ctx, connector: PartId, meta: &'static CheckMeta) -> PortVbus {
    let plain = cx.param(meta, VBUS_MAX.name);
    let known = |accept: &dyn Fn(f64, VoltageBy) -> bool| {
        vbus_nets(cx, connector)
            .into_iter()
            .filter_map(|net| cx.power_tree().voltage(net))
            .filter(|fact| accept(fact.value.0.max, fact.value.1))
            .max_by(|a, b| a.value.0.max.total_cmp(&b.value.0.max))
            .map(|fact| PortVbus {
                volts: fact.value.0.max,
                source: fact.source.clone(),
                controllers: BTreeSet::new(),
            })
    };
    if let Some(stated) =
        known(&|_, by| by == VoltageBy::Project).or_else(|| known(&|volts, _| volts > plain))
    {
        return stated;
    }
    let controllers: BTreeSet<PartId> = if usb_kind(cx, connector) == Some(ConnectorKind::UsbC) {
        cc_lines(cx, connector)
            .into_iter()
            .flat_map(|(_, net)| cc_controllers(cx, &cc_path(cx, net)))
            .filter(|c| negotiates_pd(cx, c))
            .map(|c| c.part)
            .collect()
    } else {
        BTreeSet::new()
    };
    if controllers.is_empty() {
        return PortVbus {
            volts: plain,
            source: cx.param_source(meta, VBUS_MAX.name),
            controllers,
        };
    }
    PortVbus {
        volts: cx.param(meta, PD_VBUS_MAX.name),
        source: Provenance::Assumed {
            rule: format!(
                "{} can negotiate Power Delivery: VBUS up to `{}` unless the project file states less",
                designators(cx, controllers.iter().copied()),
                PD_VBUS_MAX.name
            ),
        },
        controllers,
    }
}

/// Whether a connector is a device port, which draws from the VBUS of a host: a Type-B, Mini-B or Micro-B receptacle
/// whose ID pin is not grounded (a grounded one is a host), a Type-A plug, or a Type-C connector with no pull-up on
/// CC and either a pull-down (Rd) there, or a CC controller and a VBUS that only feeds the board
pub(crate) fn device_port(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    match usb_kind(cx, part) {
        Some(ConnectorKind::UsbB | ConnectorKind::UsbMicro) => {
            !b.part(part).pins.iter().map(|p| b.pin(*p)).any(|p| {
                p.name.eq_ignore_ascii_case("ID") && p.net.is_some_and(|n| cx.power().is_ground(n))
            })
        }
        Some(ConnectorKind::UsbA) => is_plug(b, part),
        Some(ConnectorKind::UsbC) => {
            let pulls = cc_pulls(cx, part);
            if !pulls.up.is_empty() {
                return false;
            }
            if !pulls.down.is_empty() {
                return true;
            }
            let controlled = cc_lines(cx, part)
                .into_iter()
                .any(|(_, net)| !cc_controllers(cx, &cc_path(cx, net)).is_empty());
            let role = port_role(cx, part, &BTreeSet::new());
            controlled && role.sinks && !role.sources
        }
        _ => false,
    }
}

/// Whether a diode on `net` holds it down: a Zener or TVS to a ground, or a diode to a rail
pub(crate) fn clamped(cx: &Ctx, net: NetId) -> bool {
    let power = cx.power();
    cx.conduction()
        .edges_at(net)
        .any(|edge| match edge.element {
            Element::Zener | Element::Clamp => power.is_ground(edge.far(net)),
            Element::Diode => edge.a == net && power.is_rail(edge.b),
            _ => false,
        })
}
