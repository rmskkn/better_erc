//! `USB-18` CC or SBU protection that clamps in range or adds too much capacitance

use super::usb_vbus_ports::{PD_VBUS_MAX, PortVbus, VBUS_MAX, cc_controllers, port_vbus};
use super::{cc_path, connected, type_c, vbus_nets};
use crate::component::SAME_REL;
use crate::conn::protect::{NO_OHMS, Stated, clamps_on, joined, named, net_names, stays_off};
use crate::meta::*;
use crate::rate::rate_11_supply::part_number;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::connector::{TypeCPin, is_plug, type_c_pins};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Usb18;

static META: CheckMeta = CheckMeta {
    id: "USB-18",
    category: "USB",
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
    overlaps: &["USB-2"],
    params: &[
        VBUS_MAX,
        PD_VBUS_MAX,
        Param {
            name: "vconn_max",
            default: 5.5,
            unit: "V",
            doc: "the highest VCONN that a CC contact carries (USB Type-C)",
            choices: &[],
        },
        Param {
            name: "cc_capacitance_max",
            default: 600e-12,
            unit: "F",
            doc: "the most capacitance on a CC line for Power Delivery signalling (cReceiver)",
            choices: &[],
        },
    ],
};

/// What a clamp right on a contact has to stay off at
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Seen {
    /// VCONN, in normal operation
    Vconn,
    /// VBUS, through a short to the contact beside it
    VbusShort,
}

/// Whether VCONN can be on a CC contact: the VCONN contact of a plug, or a controller with a connected VCONN pin on
/// the line
fn carries_vconn(cx: &Ctx, connector: PartId, role: TypeCPin, net: NetId) -> bool {
    let b = cx.board();
    if is_plug(b, connector) {
        return role == TypeCPin::Cc2;
    }
    matches!(role, TypeCPin::Cc1 | TypeCPin::Cc2)
        && cc_controllers(cx, &cc_path(cx, net)).iter().any(|c| {
            b.part(c.part).pins.iter().any(|p| {
                b.pin(*p).name.to_uppercase().starts_with("VCONN") && connected(cx, *p).is_some()
            })
        })
}

/// The clamps of one part number on the contacts of a connector that conduct below a voltage the contact sees
struct Low {
    floor: Stated,
    seen: BTreeSet<Seen>,
    parts: BTreeSet<PartId>,
    contacts: BTreeSet<PinId>,
}

/// The clamps with no resistor between them and a CC or SBU contact, by part number, that conduct in range
fn low_clamps<'a>(cx: &Ctx<'a>, connector: PartId, vbus: &PortVbus) -> BTreeMap<&'a str, Low> {
    let vconn = cx.param(&META, "vconn_max");
    // Without a higher VBUS a short puts no more than 5 V on the contact
    let short = (vbus.volts > cx.param(&META, VBUS_MAX.name)).then_some(vbus.volts);
    let mut out: BTreeMap<&str, Low> = BTreeMap::new();
    for role in [
        TypeCPin::Cc1,
        TypeCPin::Cc2,
        TypeCPin::Sbu { row_b: false },
        TypeCPin::Sbu { row_b: true },
    ] {
        for contact in type_c_pins(cx.board(), connector, role) {
            let Some(net) = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n)) else {
                continue;
            };
            let vconn = carries_vconn(cx, connector, role, net).then_some(vconn);
            for clamp in joined(cx, net, NO_OHMS)
                .into_keys()
                .flat_map(|n| clamps_on(cx, n))
            {
                let Some(floor) = stays_off(cx, clamp.part).filter(|_| !clamp.reversed) else {
                    continue;
                };
                let seen: BTreeSet<Seen> = [(Seen::Vconn, vconn), (Seen::VbusShort, short)]
                    .into_iter()
                    .filter(|(_, volts)| volts.is_some_and(|v| floor.volts < v * (1.0 - SAME_REL)))
                    .map(|(seen, _)| seen)
                    .collect();
                if seen.is_empty() {
                    continue;
                }
                let low = out
                    .entry(part_number(cx, clamp.part))
                    .or_insert_with(|| Low {
                        floor,
                        seen: BTreeSet::new(),
                        parts: BTreeSet::new(),
                        contacts: BTreeSet::new(),
                    });
                low.seen.extend(seen);
                low.parts.insert(clamp.part);
                low.contacts.insert(contact);
            }
        }
    }
    out
}

fn low_finding(cx: &Ctx, connector: PartId, vbus: &PortVbus, low: &Low) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let vconn = cx.param(&META, "vconn_max");
    let contacts: Vec<PinId> = low.contacts.iter().copied().collect();
    let mut why = Vec::new();
    let mut f = cx
        .finding(&META)
        .part(connector)
        .parts(low.parts.iter().copied())
        .related_pins(contacts.iter().copied())
        .fact(
            "standoff voltage",
            low.floor.shown(),
            low.floor.source.clone(),
        )
        .input("standoff", low.floor.volts);
    if low.seen.contains(&Seen::Vconn) {
        why.push(format!("VCONN goes up to {}", volts(vconn)));
        f = f
            .fact(
                "highest VCONN",
                volts(vconn),
                cx.param_source(&META, "vconn_max"),
            )
            .input("vconn", vconn);
    }
    if low.seen.contains(&Seen::VbusShort) {
        why.push(format!(
            "a short to the VBUS contact beside it puts up to {} there, which drives the clamp until it fails",
            volts(vbus.volts)
        ));
        f = f
            .related_nets(vbus_nets(cx, connector))
            .related_parts(vbus.controllers.iter().copied())
            .fact("highest VBUS", volts(vbus.volts), vbus.source.clone())
            .input("vbus", vbus.volts);
    }
    let verb = if low.parts.len() == 1 {
        "stays"
    } else {
        "stay"
    };
    f.message(format!(
        "Type-C {}: {} on {} {verb} off only up to {}, but {}",
        b.part(connector).designator,
        named(cx, &low.parts),
        pin_list(cx, &contacts),
        volts(low.floor.volts),
        why.join(", and "),
    ))
    .fix("protection with a standoff voltage above the highest VBUS on CC and SBU, or a Type-C port protector")
    .build()
}

/// What loads one CC line
#[derive(Default)]
struct Load {
    farads: f64,
    parts: BTreeSet<PartId>,
}

/// The capacitors to ground on a CC line, and the clamps whose capacitance the part database has
fn load(cx: &Ctx, line: &BTreeSet<NetId>) -> Load {
    let mut out = Load::default();
    for net in line {
        for edge in cx.conduction().edges_at(*net) {
            if let Element::Capacitor(Some(farads)) = edge.element
                && cx.power().is_ground(edge.far(*net))
            {
                out.farads += farads;
                out.parts.insert(edge.part);
            }
        }
        for clamp in clamps_on(cx, *net) {
            let farads = cx
                .part_data()
                .get(clamp.part)
                .and_then(|entry| entry.data.figures.get("line_capacitance"))
                .and_then(|f| f.typ.or(f.max));
            if let Some(farads) = farads {
                out.farads += farads;
                out.parts.insert(clamp.part);
            }
        }
    }
    out
}

/// The finding on the CC lines of a connector with a controller that carry too much capacitance, if any
fn capacitance(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let max = cx.param(&META, "cc_capacitance_max");
    let farads = |v: f64| format_si(v, Unit::Farad);
    let mut over: BTreeMap<NetId, Load> = BTreeMap::new();
    let is_plug = is_plug(b, connector);
    for role in [TypeCPin::Cc1, TypeCPin::Cc2] {
        // A plug signals on its one CC contact
        if is_plug && role == TypeCPin::Cc2 {
            continue;
        }
        for contact in type_c_pins(b, connector, role) {
            if let Some(net) = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n)) {
                let line = cc_path(cx, net);
                // Without a controller nothing signals on the line
                if cc_controllers(cx, &line).is_empty() {
                    continue;
                }
                let load = load(cx, &line);
                if load.farads > max * (1.0 + SAME_REL) {
                    over.insert(net, load);
                }
            }
        }
    }
    let highest = over.values().map(|l| l.farads).fold(0.0, f64::max);
    if over.is_empty() {
        return None;
    }
    let nets: BTreeSet<NetId> = over.keys().copied().collect();
    let parts: BTreeSet<PartId> = over.values().flat_map(|l| &l.parts).copied().collect();
    let mut f = cx
        .finding(&META)
        .part(connector)
        .nets(nets.iter().copied())
        .related_parts(parts.iter().copied())
        .message(format!(
            "Type-C {}: {} put {} on {}, more than the {} that Power Delivery signalling allows on a CC line",
            b.part(connector).designator,
            designators(cx, parts),
            farads(highest),
            net_names(cx, &nets),
            farads(max),
        ))
        .fact(
            "most capacitance on a CC line",
            farads(max),
            cx.param_source(&META, "cc_capacitance_max"),
        );
    for (net, load) in &over {
        f = f.input(&b.net(*net).name, load.farads);
    }
    Some(
        f.fix("less capacitance on CC, 200 pF to 600 pF in all: one capacitor per line, and protection with a few picofarads")
            .build(),
    )
}

impl Check for Usb18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The protection on the CC and SBU contacts of each Type-C connector: a TVS or zener right on a contact that
    /// conducts below VCONN or below the highest VBUS, one finding per connector and part number, and the capacitance
    /// to ground of the CC lines, one finding per connector
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            let vbus = port_vbus(cx, connector, &META);
            out.extend(
                low_clamps(cx, connector, &vbus)
                    .values()
                    .map(|low| low_finding(cx, connector, &vbus, low)),
            );
            out.extend(capacitance(cx, connector));
        }
        out
    }
}

inventory::submit!(Registered(&Usb18));

#[cfg(test)]
mod tests {
    #[test]
    fn low_clamps_and_capacitance() {
        // J1 (20 V by the project file) with 5 V clamps on CC and SBU; J2 (5 V, a plug) with one on VCONN; J3 with
        // a controller, 470 pF and a 152 pF clamp per CC line. Quiet: J4 (20 V, 24 V clamps, a controller, 330 pF), J5
        // (5 V, 5 V clamps)
        let found = crate::testing::fingerprints(&super::Usb18, "usb-18_cc_protection");
        assert_eq!(
            found,
            [
                "USB-18:net /CC1_3|net /CC2_3|part J3",
                "USB-18:part D1|part D2|part D3|part D4|part J1",
                "USB-18:part D5|part J2",
            ],
            "{found:?}"
        );
    }
}
