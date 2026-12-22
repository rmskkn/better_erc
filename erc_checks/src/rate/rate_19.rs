//! `RATE-19` Parts on a PD-capable VBUS rated below 22 V

use super::diode_source::rating;
use super::rate_1::Rate1;
use super::rate_11_supply::pin_limits;
use super::rate_17_capacitors::{rated_voltage, reported, volts};
use crate::component::SAME_REL;
use crate::conn::conn_12_rating::connector_voltage;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::usb::usb_vbus::joined;
use crate::usb::usb_vbus_ports::{PD_VBUS_MAX, PortVbus, VBUS_MAX, cc_lines, port_vbus, usb_kind};
use crate::usb::{cc_path, port_role, vbus_nets};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_parts;
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::VoltageBy;
use erc_model::class::ConnectorKind;
use erc_model::part_data::Level;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, natural_cmp};
use std::collections::BTreeSet;

pub struct Rate19;

static META: CheckMeta = CheckMeta {
    id: "RATE-19",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        VBUS_MAX,
        PD_VBUS_MAX,
        Param {
            name: "margin",
            default: 1.1,
            unit: "",
            doc: "the least rating of a part on VBUS over the highest VBUS: 22 V for 20 V",
            choices: &[],
        },
    ],
};

impl Check for Rate19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts straight on the VBUS of each Type-C port that a Power Delivery controller or the project file takes
    /// above 5 V, against that voltage with a margin. Where the project states the voltage of VBUS, the other
    /// `RATE` checks judge every part but the capacitors with it; a capacitor `RATE-1` reports is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut ports = Vec::new();
        let mut done: BTreeSet<NetId> = BTreeSet::new();
        for connector in cx.view().fitted_components() {
            if usb_kind(cx, connector) != Some(ConnectorKind::UsbC) {
                continue;
            }
            let own = joined(cx, vbus_nets(cx, connector), false);
            if own.is_disjoint(&done)
                && let Some(port) = port(cx, connector, own)
            {
                done.extend(port.own.iter().copied());
                ports.push(port);
            }
        }
        if ports.is_empty() {
            return Vec::new();
        }
        let already = reported(cx, &Rate1);
        ports
            .iter()
            .filter_map(|p| {
                let weak = weak_parts(cx, p, &already);
                (!weak.is_empty()).then(|| finding(cx, p, weak))
            })
            .collect()
    }
}

/// A Type-C port whose VBUS goes above 5 V
struct Port {
    connector: PartId,
    /// VBUS and the nets joined to it
    own: BTreeSet<NetId>,
    vbus: PortVbus,
    /// The project file states the voltage
    stated: bool,
}

/// The port of a Type-C connector, when something says that its VBUS goes above 5 V: the project file, or a Power
/// Delivery controller on a port that takes power
fn port(cx: &Ctx, connector: PartId, own: BTreeSet<NetId>) -> Option<Port> {
    let vbus = port_vbus(cx, connector, &META);
    let stated = own.iter().any(|n| {
        cx.power_tree()
            .voltage(*n)
            .is_some_and(|v| v.value.1 == VoltageBy::Project)
    });
    // A statement behind a fuse that the port's own nets do not carry, and a voltage only a name gives
    if vbus.volts <= cx.param(&META, VBUS_MAX.name) || stated != vbus.controllers.is_empty() {
        return None;
    }
    if !stated {
        let cc: BTreeSet<NetId> = cc_lines(cx, connector)
            .into_iter()
            .flat_map(|(_, net)| cc_path(cx, net))
            .collect();
        let role = port_role(cx, connector, &cc);
        if role.sources && !role.sinks {
            return None;
        }
    }
    Some(Port {
        connector,
        own,
        vbus,
        stated,
    })
}

/// A part with too low a rating
struct Weak {
    part: PartId,
    pin: Option<PinId>,
    volts: f64,
    /// What the rating is, after its value: `standoff`, `at VIN`; empty for a rated voltage
    what: String,
    /// The rating with its place in the datasheet
    shown: String,
    source: Provenance,
}

fn weak_parts(cx: &Ctx, port: &Port, already: &BTreeSet<PartId>) -> Vec<Weak> {
    let b = cx.board();
    let nets: Vec<NetId> = port.own.iter().copied().collect();
    let mut parts: Vec<PartId> = net_parts(b, &nets)
        .into_iter()
        .filter(|p| *p != port.connector && cx.fitted(*p))
        .collect();
    parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
    let least = port.vbus.volts * cx.param(&META, "margin");
    let mut out = Vec::new();
    for part in parts {
        let class = cx.classes().get(part);
        let weak = if class.is_capacitor() {
            if already.contains(&part) {
                continue;
            }
            capacitor(cx, port, part)
        } else if port.stated {
            None
        } else if class.is_mosfet() {
            mosfet(cx, port, part)
        } else if class.is_diode() {
            tvs(cx, port, part)
        } else if class.is_connector() {
            connector(cx, part)
        } else if class.is_ic() {
            supply_pin(cx, port, part, least)
        } else {
            None
        };
        // A TVS has to stay off at VBUS, not to hold a margin over it; an IC's limits are compared pin by pin
        let floor = if class.is_diode() {
            port.vbus.volts
        } else {
            least
        };
        out.extend(weak.filter(|w| class.is_ic() || w.volts < floor * (1.0 - SAME_REL)));
    }
    out
}

/// A capacitor from VBUS to a ground
fn capacitor(cx: &Ctx, port: &Port, part: PartId) -> Option<Weak> {
    let to_ground = cx.conduction().edges.iter().any(|e| {
        e.part == part
            && matches!(e.element, Element::Capacitor(_))
            && ((port.own.contains(&e.a) && cx.power().is_ground(e.b))
                || (port.own.contains(&e.b) && cx.power().is_ground(e.a)))
    });
    let rated = rated_voltage(cx, part).filter(|_| to_ground)?;
    Some(Weak {
        part,
        pin: None,
        volts: rated.volts,
        what: String::new(),
        shown: format!("{} ({})", volts(rated.volts), rated.name),
        source: rated.source,
    })
}

/// A MOSFET whose channel joins VBUS to another net: it blocks VBUS when it is off
fn mosfet(cx: &Ctx, port: &Port, part: PartId) -> Option<Weak> {
    let b = cx.board();
    let on_vbus = |pins: &[PinId]| {
        pins.iter()
            .any(|p| b.pin(*p).net.is_some_and(|n| port.own.contains(&n)))
    };
    let blocks = cx
        .pins()
        .transistors(cx.view(), part)
        .iter()
        .any(|t| on_vbus(&t.source) != on_vbus(&t.drain));
    let limit = rating(cx, part, "vds_max").filter(|_| blocks)?;
    Some(Weak {
        part,
        pin: None,
        volts: limit.value,
        what: "drain-source".to_owned(),
        shown: format!("{} ({})", volts(limit.value), limit.doc),
        source: limit.source,
    })
}

/// A TVS from VBUS to a ground, by its standoff voltage in the part database
fn tvs(cx: &Ctx, port: &Port, part: PartId) -> Option<Weak> {
    let clamps = cx.conduction().edges.iter().any(|e| {
        e.part == part
            && match e.element {
                Element::Zener => port.own.contains(&e.b) && cx.power().is_ground(e.a),
                Element::Clamp => {
                    (port.own.contains(&e.b) && cx.power().is_ground(e.a))
                        || (port.own.contains(&e.a) && cx.power().is_ground(e.b))
                }
                _ => false,
            }
    });
    let limit = rating(cx, part, "standoff").filter(|_| clamps)?;
    Some(Weak {
        part,
        pin: None,
        volts: limit.value,
        what: "standoff".to_owned(),
        shown: format!("{} ({})", volts(limit.value), limit.doc),
        source: limit.source,
    })
}

/// Another connector that hands VBUS on
fn connector(cx: &Ctx, part: PartId) -> Option<Weak> {
    let rated = connector_voltage(cx, part)?;
    Some(Weak {
        part,
        pin: None,
        volts: rated.volts,
        what: String::new(),
        shown: format!("{} ({})", volts(rated.volts), rated.name),
        source: rated.source,
    })
}

/// The lowest limit of an IC's pins on VBUS that VBUS breaks: an absolute maximum below `least`, or an operating
/// maximum below VBUS itself. Every pin of a regulator or load switch counts, of other ICs the supply pins: `USB-13` has
/// their signal pins.
fn supply_pin(cx: &Ctx, port: &Port, part: PartId, least: f64) -> Option<Weak> {
    let b = cx.board();
    let class = cx.classes().get(part);
    let every_pin = class.is_regulator() || class == PartClass::LoadSwitch;
    // A limit that moves with a supply says nothing of a VBUS that is that supply
    let fixed = |pin: PinId| {
        cx.pins().get(pin).is_none_or(|model| {
            [&model.abs_max, &model.operating_max]
                .into_iter()
                .flatten()
                .all(|level| matches!(level.value, Level::Volts(_)))
        })
    };
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|p| b.pin(*p).net.is_some_and(|n| port.own.contains(&n)))
        .filter(|p| every_pin || cx.pins().what(*p) == Some(PinUse::Supply))
        .filter(|p| fixed(*p))
        .filter_map(|p| {
            let limits = pin_limits(cx, p);
            let below = |floor: f64| move |volts: f64| volts < floor * (1.0 - SAME_REL);
            let (kind, limit) = limits
                .abs_max
                .filter(|l| below(least)(l.volts))
                .map(|l| ("absolute maximum", l))
                .or_else(|| {
                    limits
                        .operating_max
                        .filter(|l| below(port.vbus.volts)(l.volts))
                        .map(|l| ("operating maximum", l))
                })?;
            Some(Weak {
                part,
                pin: Some(p),
                volts: limit.volts,
                what: format!("{kind} at {}", b.pin(p).name),
                shown: format!("{} ({})", volts(limit.volts), limit.doc),
                source: limit.source,
            })
        })
        .min_by(|x, y| x.volts.total_cmp(&y.volts))
}

fn finding(cx: &Ctx, port: &Port, weak: Vec<Weak>) -> Finding {
    let b = cx.board();
    let can = if port.stated {
        String::new()
    } else {
        format!(
            ", which {} can negotiate",
            designators(cx, port.vbus.controllers.iter().copied())
        )
    };
    let list: Vec<String> = weak
        .iter()
        .map(|w| {
            let gap = if w.what.is_empty() { "" } else { " " };
            format!(
                "{} ({}{gap}{})",
                b.part(w.part).designator,
                volts(w.volts),
                w.what
            )
        })
        .collect();
    let margin = cx.param(&META, "margin");
    let mut f = cx
        .finding(&META)
        .part(port.connector)
        .nets(vbus_nets(cx, port.connector))
        .related_parts(weak.iter().map(|w| w.part))
        .related_pins(weak.iter().filter_map(|w| w.pin))
        .related_parts(port.vbus.controllers.iter().copied())
        .message(format!(
            "VBUS of USB connector {} can reach {}{can}: too much for {}",
            b.part(port.connector).designator,
            volts(port.vbus.volts),
            and_list(&list)
        ))
        .fact(
            "highest VBUS",
            volts(port.vbus.volts),
            port.vbus.source.clone(),
        )
        .fact("margin", margin, cx.param_source(&META, "margin"))
        .input("vbus", port.vbus.volts)
        .input("margin", margin);
    for w in weak {
        let name = format!("{} rating", b.part(w.part).designator);
        f = f.input(&name, w.volts).fact(name, w.shown, w.source);
    }
    f.fix(format!(
        "parts rated for at least {}, or a switch that keeps VBUS off them above 5.5 V; a port that never negotiates \
         more than 5 V says so in the project file, as the voltage of its VBUS net",
        volts(port.vbus.volts * margin)
    ))
    .build()
}

inventory::submit!(Registered(&Rate19));

#[cfg(test)]
mod tests {
    #[test]
    fn parts_below_vbus() {
        // J1 with the UCPD of U1: a 16 V capacitor, a 12 V TVS, a 12 V MOSFET and a 6 V LDO; J3, up to 20 V by the
        // project file, with a 10 V capacitor. Right: J2 with parts for 20 V, J4 without Power Delivery, J5 with a
        // controller and 5 V in the project file
        let found = crate::testing::fingerprints(&super::Rate19, "rate-19_pd_vbus_ratings");
        assert_eq!(
            found,
            ["RATE-19:net /VBUS_1|part J1", "RATE-19:net /VBUS_3|part J3"],
            "{found:?}"
        );
    }
}
