//! `USB-2` No overvoltage protection on Type-C CC and SBU

use super::usb_vbus_ports::{PD_VBUS_MAX, PortVbus, VBUS_MAX, clamped, port_vbus};
use super::{connected, type_c, vbus_nets};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode, Path};
use erc_analysis::connector::{TypeCPin, type_c_pins};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Usb2;

static META: CheckMeta = CheckMeta {
    id: "USB-2",
    category: "USB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        VBUS_MAX,
        PD_VBUS_MAX,
        Param {
            name: "clamp_series_min",
            default: 100.0,
            unit: "ohm",
            doc: "the least series resistance in front of a clamp that counts the pair as protection",
            choices: &[],
        },
        Param {
            name: "series_min",
            default: 10e3,
            unit: "ohm",
            doc: "the series resistance that counts as protection without a clamp",
            choices: &[],
        },
    ],
};

/// An IC pin that a CC or SBU contact reaches, with an absolute maximum below the highest VBUS
struct Exposed {
    contact: PinId,
    pin: PinId,
    /// The net the pin is on
    net: NetId,
    limit: f64,
    /// Document, table and page of the limit
    doc: String,
    source: Provenance,
}

/// Whether a clamp holds a net of `path`, its end included, behind at least `series` ohms from `start`
fn held_on_the_way(cx: &Ctx, start: NetId, path: &Path, series: f64) -> bool {
    let (mut net, mut ohms) = (start, 0.0);
    path.edges.iter().any(|i| {
        let edge = &cx.conduction().edges[*i];
        if let Element::Resistor(Some(value)) = edge.element {
            ohms += value;
        }
        net = edge.far(net);
        ohms >= series && clamped(cx, net)
    })
}

/// The IC pins that `contact` reaches over resistors, ferrites and other parts that pass a direct current, rated
/// below `volts`. A series resistor in front of a clamp, or a large one alone, protects what is behind it.
fn exposed(cx: &Ctx, contact: PinId, volts: f64) -> Vec<Exposed> {
    let Some(start) = connected(cx, contact) else {
        return Vec::new();
    };
    let power = cx.power();
    if power.is_power_net(start) {
        return Vec::new();
    }
    let (clamp_series, series) = (
        cx.param(&META, "clamp_series_min"),
        cx.param(&META, "series_min"),
    );
    let mut nets = vec![start];
    for path in cx
        .conduction()
        .reach(power, start, Mode::Dc, Limits::default())
    {
        // A resistor whose value does not read may be large enough
        let Some(ohms) = path.ohms else { continue };
        let held = ohms >= series || held_on_the_way(cx, start, &path, clamp_series);
        if !held && !power.is_power_net(path.end) {
            nets.push(path.end);
        }
    }
    let b = cx.board();
    let mut out = Vec::new();
    for net in nets {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if !cx.fitted(part) || !cx.classes().get(part).is_ic() {
                continue;
            }
            let Some(model) = cx.pins().get(pin) else {
                continue;
            };
            let supply = model
                .supply
                .as_ref()
                .and_then(|s| cx.power_tree().volts_max(s.value));
            if let Some(rating) = &model.abs_max
                && let Some(limit) = rating.value.volts(supply)
                && limit < volts
            {
                out.push(Exposed {
                    contact,
                    pin,
                    net,
                    limit,
                    doc: rating.note.clone().unwrap_or_default(),
                    source: rating.source.clone(),
                });
            }
        }
    }
    out
}

/// The finding on the pins of one IC that the contacts of one connector reach
fn finding(
    cx: &Ctx,
    connector: PartId,
    part: PartId,
    vbus: &PortVbus,
    pins: &[Exposed],
) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let list = |of: fn(&Exposed) -> PinId| {
        let mut all: Vec<PinId> = pins.iter().map(of).collect();
        all.sort();
        all.dedup();
        pin_list(cx, &all)
    };
    let lowest = pins.iter().map(|e| e.limit).fold(f64::INFINITY, f64::min);
    let why = if vbus.controllers.is_empty() {
        String::new()
    } else {
        format!(
            " ({} negotiates Power Delivery)",
            designators(cx, vbus.controllers.iter().copied())
        )
    };
    let mut f = cx
        .finding(&META)
        .part(connector)
        .part(part)
        .pins(pins.iter().map(|e| e.contact))
        .related_pins(pins.iter().map(|e| e.pin))
        .related_nets(pins.iter().map(|e| e.net))
        .related_nets(vbus_nets(cx, connector))
        .related_parts(vbus.controllers.iter().copied())
        .message(format!(
            "Type-C {}: {} with no overvoltage protection to {}, rated for {} at most, while VBUS can reach {}{why}: \
             a contact shorted to the VBUS contact beside it destroys the part",
            b.part(connector).designator,
            list(|e| e.contact),
            list(|e| e.pin),
            volts(lowest),
            volts(vbus.volts),
        ))
        .fact("highest VBUS", volts(vbus.volts), vbus.source.clone())
        .input("vbus", vbus.volts);
    for e in pins {
        let name = format!("{} absolute maximum", b.pin_name(e.pin));
        f = f
            .fact(
                &name,
                format!("{} ({})", volts(e.limit), e.doc),
                e.source.clone(),
            )
            .input(name, e.limit);
    }
    f.fix("a Type-C port protector on CC and SBU, whose connector side stands the highest VBUS")
        .build()
}

impl Check for Usb2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The CC and SBU contacts of each Type-C connector whose VBUS can go above what USB allows without Power
    /// Delivery: an IC pin they reach unprotected, with an absolute maximum below that VBUS, is a finding, one per
    /// connector and IC. A pin without a rating in the part database is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            let vbus = port_vbus(cx, connector, &META);
            if vbus.volts <= cx.param(&META, VBUS_MAX.name) {
                continue;
            }
            let mut by_part: BTreeMap<PartId, Vec<Exposed>> = BTreeMap::new();
            for role in [
                TypeCPin::Cc1,
                TypeCPin::Cc2,
                TypeCPin::Sbu { row_b: false },
                TypeCPin::Sbu { row_b: true },
            ] {
                for contact in type_c_pins(b, connector, role) {
                    for e in exposed(cx, contact, vbus.volts) {
                        by_part.entry(b.pin(e.pin).part).or_default().push(e);
                    }
                }
            }
            out.extend(
                by_part
                    .iter()
                    .map(|(part, pins)| finding(cx, connector, *part, &vbus, pins)),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Usb2));

#[cfg(test)]
mod tests {
    #[test]
    fn unprotected_side_contacts() {
        // J1 (20 V by the project file) and J2 (U21 has a UCPD on CC) lead SBU straight to a switch rated for 7 V;
        // J3 (behind a port protector), J4 (5 V only), J5 (resistors and Zeners) and J6 (the same with 22 Ω behind
        // the Zeners) quiet
        let found = crate::testing::fingerprints(&super::Usb2, "usb-2_side_contacts");
        assert_eq!(
            found,
            [
                "USB-2:part J1|part U1|pin J1.A8|pin J1.B8",
                "USB-2:part J2|part U2|pin J2.A8|pin J2.B8"
            ],
            "{found:?}"
        );
    }
}
