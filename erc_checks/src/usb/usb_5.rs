//! `USB-5` USB device with more than 10 µF on VBUS

use super::usb_vbus::{power_inputs, regulators};
use super::usb_vbus_ports::device_port;
use super::vbus_nets;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::supply::caps_to_ground;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Unit};
use std::collections::BTreeSet;

pub struct Usb5;

static META: CheckMeta = CheckMeta {
    id: "USB-5",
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
    overlaps: &[],
    params: &[
        Param {
            name: "capacitance_max",
            default: 10e-6,
            unit: "F",
            doc: "the most capacitance a device may show on VBUS at attach",
            choices: &[],
        },
        Param {
            name: "tolerance",
            default: 0.2,
            unit: "",
            doc: "how far the marked values may add up to more than `capacitance_max`, as a fraction: the \
                  tolerance of the capacitors",
            choices: &[],
        },
        Param {
            name: "limiter_min",
            default: 1.0,
            unit: "ohm",
            doc: "the series resistance from which a resistor counts as an inrush limiter",
            choices: &[],
        },
    ],
};

/// The nets a host charges at attach: VBUS and what it feeds through ferrites, filter inductors, fuses, small
/// resistors, diodes and the body diodes of transistors. A switch, a transistor whose body diode blocks, a jumper
/// or a regulator ends them, and so does a diode to a rail that has a supply of its own.
fn charged(cx: &Ctx, vbus: Vec<NetId>) -> BTreeSet<NetId> {
    let feeds = cx.feeds();
    let nodes = &cx.power().switching_nodes;
    let limiter = cx.param(&META, "limiter_min");
    let supplied = |net: NetId| {
        feeds
            .sources_on(net)
            .iter()
            .any(|s| s.kind != SourceKind::Connector)
            || feeds
                .links_at(net)
                .filter(|l| l.kind == LinkKind::Diode && l.forward == Some(net))
                .count()
                > 1
    };
    let pass = |l: &Link| match l.kind {
        LinkKind::Ferrite | LinkKind::Fuse | LinkKind::NetTie | LinkKind::Internal => true,
        LinkKind::Inductor => !nodes.contains(&l.a) && !nodes.contains(&l.b),
        LinkKind::Resistor => l.ohms.is_some_and(|o| o < limiter),
        LinkKind::Diode => l.forward.is_some_and(|cathode| !supplied(cathode)),
        LinkKind::Jumper | LinkKind::Switch | LinkKind::Transistor => false,
    };
    let mut nets: BTreeSet<NetId> = vbus.into_iter().collect();
    loop {
        nets = feeds.reach(nets, &pass).into_keys().collect();
        let behind: BTreeSet<NetId> = nets
            .iter()
            .flat_map(|net| cx.conduction().edges_at(*net).map(move |e| (net, e)))
            .filter(|(net, e)| e.element == Element::BodyDiode && e.a == **net)
            .map(|(_, e)| e.b)
            .filter(|far| !nets.contains(far) && !cx.power().is_ground(*far) && !supplied(*far))
            .collect();
        if behind.is_empty() {
            return nets;
        }
        nets.extend(behind);
    }
}

impl Check for Usb5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The capacitors to ground on the nets that a device port's VBUS charges at attach, added up: more than
    /// `capacitance_max` and its tolerance is a finding. A VBUS joined to a supply of the board (`BKF-11`) is left
    /// out. A capacitor whose value does not read counts as nothing.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let max = cx.param(&META, "capacitance_max");
        let tolerance = cx.param(&META, "tolerance");
        let mut out = Vec::new();
        for port in cx.view().fitted_components() {
            if !device_port(cx, port) {
                continue;
            }
            let vbus = vbus_nets(cx, port);
            let nets = charged(cx, vbus.clone());
            if !regulators(cx, &nets).is_empty() || !power_inputs(cx, &nets).is_empty() {
                continue;
            }
            let caps: BTreeSet<PartId> = nets
                .iter()
                .flat_map(|n| caps_to_ground(cx.view(), cx.classes(), cx.power(), *n))
                .collect();
            let values: Vec<(PartId, f64)> = caps
                .into_iter()
                .filter_map(|c| Some((c, cx.values().get(c).value?)))
                .collect();
            let total: f64 = values.iter().map(|(_, v)| v).sum();
            if total <= max * (1.0 + tolerance) {
                continue;
            }
            // The largest ones that make it too much; the small bypass capacitors only make the list long
            let bulk: Vec<PartId> = values
                .iter()
                .filter(|(_, v)| *v >= max * 0.1)
                .map(|(c, _)| *c)
                .collect();
            let of = if bulk.is_empty() {
                String::new()
            } else {
                format!(" ({})", designators(cx, bulk))
            };
            let mut f = cx
                .finding(&META)
                .part(port)
                .nets(vbus)
                .related_nets(nets.iter().copied())
                .related_parts(values.iter().map(|(c, _)| *c))
                .message(format!(
                    "USB device port {} has {} on VBUS{of} with no inrush limiter in front, more than {}: the \
                     host's VBUS droops at attach, and other devices on its hub may reset",
                    b.part(port).designator,
                    format_si(total, Unit::Farad),
                    format_si(max, Unit::Farad)
                ));
            for (cap, value) in &values {
                if let Some(source) = &cx.values().get(*cap).source {
                    f = f.fact(
                        &b.part(*cap).designator,
                        format_si(*value, Unit::Farad),
                        source.clone(),
                    );
                }
            }
            out.push(
                f.fact(
                    "capacitance_max",
                    format_si(max, Unit::Farad),
                    cx.param_source(&META, "capacitance_max"),
                )
                .fact(
                    "tolerance",
                    tolerance,
                    cx.param_source(&META, "tolerance"),
                )
                .fix("10 µF or less on VBUS, the rest behind a load switch with a controlled rise time")
                .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Usb5));

#[cfg(test)]
mod tests {
    #[test]
    fn much_capacitance() {
        // J1 has 57 µF on VBUS, J2 (Micro-B) 22 µF behind a ferrite, J3 47 µF behind a diode, J8 47 µF behind
        // a P-MOSFET against reverse polarity; J4 (10 µF and 100 nF), J5 (47 µF behind a load switch), J6 (47 µF
        // behind 10 Ω), J7 (a source with Rp) and J9 (47 µF behind a P-MOSFET that switches) quiet
        let found = crate::testing::fingerprints(&super::Usb5, "usb-5_device_bulk");
        assert_eq!(
            found,
            [
                "USB-5:net /VBUS_1|part J1",
                "USB-5:net /VBUS_2|part J2",
                "USB-5:net /VBUS_3|part J3",
                "USB-5:net /VBUS_8|part J8"
            ],
            "{found:?}"
        );
    }
}
