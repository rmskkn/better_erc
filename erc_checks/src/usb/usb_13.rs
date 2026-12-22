//! `USB-13` VBUS straight into a sense pin above its rating

use super::usb_vbus::joined;
use super::usb_vbus_ports::{PD_VBUS_MAX, PortVbus, VBUS_MAX, clamped, port_vbus, usb_kind};
use super::vbus_nets;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode, Path};
use erc_analysis::divider::Divider;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::part_data::Level;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Usb13;

static META: CheckMeta = CheckMeta {
    id: "USB-13",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Mid,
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
    params: &[
        VBUS_MAX,
        PD_VBUS_MAX,
        Param {
            name: "off_current_max",
            default: 1e-3,
            unit: "A",
            doc: "the current VBUS may push into a pin of an unpowered part, limited by the resistors in front of it",
            choices: &[],
        },
    ],
};

/// Parts between VBUS and a tap: a divider of several resistors on each side
const TAP_PARTS_MAX: usize = 4;

/// A net that VBUS reaches, with the voltage it puts there and the resistance in front
struct Tap {
    net: NetId,
    volts: f64,
    /// The resistance VBUS drives the net through, ohms
    ohms: f64,
    /// The divider, or the series resistors; empty on VBUS itself
    resistors: Vec<PartId>,
    divided: bool,
}

/// The nets on VBUS (`own`) and those behind resistors from it, with the voltage each sees at `vbus` volts. A net
/// that a diode holds down, or that something else could drive, is left out.
fn taps(cx: &Ctx, own: &BTreeSet<NetId>, vbus: f64) -> Vec<Tap> {
    let mut out: Vec<Tap> = own
        .iter()
        .map(|net| Tap {
            net: *net,
            volts: vbus,
            ohms: 0.0,
            resistors: Vec::new(),
            divided: false,
        })
        .collect();
    let mut seen = own.clone();
    let limits = Limits {
        parts_max: TAP_PARTS_MAX,
        stop_at_power: true,
    };
    for start in own {
        for path in cx.conduction().reach(cx.power(), *start, Mode::Dc, limits) {
            if cx.power().is_power_net(path.end) || !seen.insert(path.end) {
                continue;
            }
            if !clamped(cx, path.end)
                && let Some(tap) =
                    divided(cx, own, path.end, vbus).or_else(|| series(cx, &path, vbus))
            {
                out.push(tap);
            }
        }
    }
    out
}

/// The tap of a divider from VBUS to a ground, with nothing else on it that moves its voltage
fn divided(cx: &Ctx, own: &BTreeSet<NetId>, net: NetId, vbus: f64) -> Option<Tap> {
    let d = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net)?;
    (own.contains(&d.top.end) && d.branches.is_empty()).then(|| Tap {
        net,
        volts: d.tap_volts(vbus),
        ohms: d.source_ohms(),
        resistors: d.parts(),
        divided: true,
    })
}

/// The far end of one resistor from VBUS, with no other path for a direct current on it
fn series(cx: &Ctx, path: &Path, vbus: f64) -> Option<Tap> {
    let graph = cx.conduction();
    let [only] = path.edges.as_slice() else {
        return None;
    };
    let edge = &graph.edges[*only];
    let Element::Resistor(Some(ohms)) = edge.element else {
        return None;
    };
    let alone = graph
        .edges_at(path.end)
        .all(|e| e.part == edge.part || matches!(e.element, Element::Capacitor(_)));
    alone.then(|| Tap {
        net: path.end,
        volts: vbus,
        ohms,
        resistors: vec![edge.part],
        divided: false,
    })
}

/// A limit that VBUS exceeds at a pin
struct Exceeded<'p> {
    volts: f64,
    rating: &'p Fact<Level>,
    /// The limit holds with the part's supply off; else at its highest supply
    unpowered: bool,
}

/// The absolute maximum of `pin` that the tap goes over: with the part supplied, or without its supply when the
/// resistors let more than `off_current_max` in. A part supplied from this VBUS is never off beside it.
fn exceeded<'p>(cx: &'p Ctx, own: &BTreeSet<NetId>, pin: PinId, tap: &Tap) -> Option<Exceeded<'p>> {
    let model = cx.pins().get(pin)?;
    if model.what.as_ref().map(|f| f.value) == Some(PinUse::Supply) {
        return None;
    }
    let rating = model.abs_max.as_ref()?;
    let rail = model.supply.as_ref().map(|s| s.value);
    let tree = cx.power_tree();
    if let Some(volts) = rating.value.volts(rail.and_then(|r| tree.volts_max(r)))
        && tap.volts > volts
    {
        return Some(Exceeded {
            volts,
            rating,
            unpowered: false,
        });
    }
    let rail = rail?;
    let from_vbus = own.contains(&rail)
        || tree
            .made_by(rail)
            .is_some_and(|c| !c.inputs.is_disjoint(own));
    let safe = model.fail_safe.as_ref().is_some_and(|f| f.value);
    if from_vbus || safe || matches!(rating.value, Level::Volts(_)) {
        return None;
    }
    let volts = rating.value.volts(Some(0.0))?;
    let over = tap.volts - volts;
    (over > 0.0 && over > cx.param(&META, "off_current_max") * tap.ohms).then_some(Exceeded {
        volts,
        rating,
        unpowered: true,
    })
}

/// The finding on `pin`, which sees more than its rating at the tap
fn finding(
    cx: &Ctx,
    connector: PartId,
    vbus: &PortVbus,
    pin: PinId,
    tap: &Tap,
    limit: &Exceeded,
) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let through = designators(cx, tap.resistors.iter().copied());
    let way = match (tap.resistors.is_empty(), tap.divided) {
        (true, _) => "directly".to_owned(),
        (false, true) => format!("through the divider {through}"),
        (false, false) => format!("through {through} with no divider"),
    };
    let when = if limit.unpowered {
        " while the part has no supply"
    } else {
        ""
    };
    let can = if vbus.controllers.is_empty() {
        String::new()
    } else {
        format!(
            ", which {} can negotiate",
            designators(cx, vbus.controllers.iter().copied())
        )
    };
    let name = b.pin_name(pin);
    let mut f = cx
        .finding(&META)
        .net(tap.net)
        .pin(pin)
        .related_parts([connector])
        .related_nets(vbus_nets(cx, connector))
        .related_parts(tap.resistors.iter().copied())
        .related_parts(vbus.controllers.iter().copied())
        .message(format!(
            "VBUS of USB connector {} reaches {} {way}: {} at a VBUS of {}{can}, above the absolute maximum of \
             {}{when}",
            b.part(connector).designator,
            pin_list(cx, &[pin]),
            volts(tap.volts),
            volts(vbus.volts),
            volts(limit.volts),
        ))
        .fact("highest VBUS", volts(vbus.volts), vbus.source.clone())
        .fact(
            format!("{name} absolute maximum"),
            format!(
                "{} ({})",
                volts(limit.volts),
                limit.rating.note.as_deref().unwrap_or_default()
            ),
            limit.rating.source.clone(),
        )
        .input("vbus", vbus.volts)
        .input(format!("{name}.volts"), tap.volts)
        .input(format!("{name}.abs_max"), limit.volts);
    if tap.divided {
        f = f.fact(
            "divided voltage",
            volts(tap.volts),
            Provenance::Derived {
                rule: "USB-13: highest VBUS × Rbottom / (Rtop + Rbottom)".into(),
            },
        );
    }
    for part in &tap.resistors {
        let value = cx.values().get(*part);
        if let (Some(ohms), Some(source)) = (value.value, &value.source) {
            f = f.fact(
                &b.part(*part).designator,
                format_si(ohms, Unit::Ohm),
                source.clone(),
            );
        }
    }
    if limit.unpowered {
        f = f.fact(
            "off_current_max",
            format_si(cx.param(&META, "off_current_max"), Unit::Ampere),
            cx.param_source(&META, "off_current_max"),
        );
    }
    f.fix(
        "a divider sized for the highest VBUS, large enough to limit the current into an unpowered part, or a \
         sense input rated for VBUS",
    )
    .build()
}

impl Check for Usb13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The IC pins on each USB connector's VBUS, on a divider from it or behind one resistor, against their absolute
    /// maximum at the highest VBUS the port can see. Supply pins, regulators and load switches are left out (the
    /// `RATE` checks judge them), and so is a pin without a rating in the part database.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        let mut done: BTreeSet<PinId> = BTreeSet::new();
        for connector in cx.view().fitted_components() {
            if usb_kind(cx, connector).is_none() {
                continue;
            }
            let own = joined(cx, vbus_nets(cx, connector), false);
            if own.is_empty() {
                continue;
            }
            let vbus = port_vbus(cx, connector, &META);
            for tap in taps(cx, &own, vbus.volts) {
                for pin in net_pins(b, tap.net) {
                    let part = b.pin(pin).part;
                    let class = cx.classes().get(part);
                    if !cx.fitted(part)
                        || !class.is_ic()
                        || class.is_regulator()
                        || class == PartClass::LoadSwitch
                    {
                        continue;
                    }
                    if let Some(limit) = exceeded(cx, &own, pin, &tap)
                        && done.insert(pin)
                    {
                        out.push(finding(cx, connector, &vbus, pin, &tap, &limit));
                    }
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Usb13));

#[cfg(test)]
mod tests {
    #[test]
    fn sense_pins_above_rating() {
        // U1 directly on a 20 V VBUS, U2 behind a divider made for 5 V, U3 (5 V VBUS, on a supply of its own) while
        // it is off; U4 (a divider for 20 V), U5 (5 V within the rating), U6 (held by a Zener) and U7 (10 kΩ in
        // front) quiet
        let found = crate::testing::fingerprints(&super::Usb13, "usb-13_vbus_sense");
        assert_eq!(
            found,
            [
                "USB-13:net /SENSE_2|pin U2.2",
                "USB-13:net /VBUS_1|pin U1.2",
                "USB-13:net /VBUS_3|pin U3.14"
            ],
            "{found:?}"
        );
    }
}
