//! `PIN-14` No bulk capacitance where a supply arrives through a long cable or is hot-plugged

use super::pin_5::{is_varistor, overvoltage_controller};
use super::power_input::{InputKind, PowerInput, loads, power_inputs};
use super::{designators, pin_list};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_parts;
use erc_analysis::supply::caps_to_ground;
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pin14;

pub(crate) static META: CheckMeta = CheckMeta {
    id: "PIN-14",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "cable_min",
            default: 1.0,
            unit: "m",
            doc: "the cable length from which its inductance makes the input ring",
            choices: &[],
        },
        Param {
            name: "overshoot",
            default: 2.0,
            unit: "",
            doc: "the peak of an undamped input, as a multiple of its supply voltage",
            choices: &[],
        },
        Param {
            name: "bulk_min",
            default: 47e-6,
            unit: "F",
            doc: "the capacitance from which any capacitor counts as bulk, whatever its type",
            choices: &[],
        },
        Param {
            name: "damping_max",
            default: 10.0,
            unit: "Ω",
            doc: "the largest resistor in series with a capacitor that counts as a snubber",
            choices: &[],
        },
    ],
};

impl Check for Pin14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each power input on a long cable or plugged in live, with ceramic capacitors only, whose overshoot passes
    /// the absolute maximum of a part behind it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        power_inputs(cx)
            .iter()
            .filter_map(|input| {
                let rings = rings(cx, input)?;
                let volts = cx.power_tree().volts_max(input.port.net)?;
                let caps = undamped(cx, input)?;
                let peak = volts * cx.param(&META, "overshoot");
                let weakest = weakest(cx, input).filter(|w| w.limit.value < peak)?;
                Some(finding(cx, input, &rings, &caps, volts, &weakest))
            })
            .collect()
    }
}

/// The length the project gives the cable on a connector, metres
pub(super) fn cable_length(cx: &Ctx, part: PartId) -> Option<f64> {
    let facts = cx
        .config()
        .connectors
        .get(&cx.board().part(part).designator)?;
    facts.cable_length
}

/// Where the project file states `key` of a connector
pub(super) fn stated(cx: &Ctx, part: PartId, key: &str) -> Provenance {
    Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: format!("connectors.{}.{key}", cx.board().part(part).designator),
    }
}

/// Whether a switch, a clamp or a part of no known kind on the nets of an input may keep its voltage in bounds
pub(crate) fn guarded(cx: &Ctx, input: &PowerInput) -> bool {
    let nets: Vec<NetId> = input.reached.keys().copied().collect();
    net_parts(cx.board(), &nets)
        .into_iter()
        .filter(|p| cx.fitted(*p))
        .any(|p| {
            is_varistor(cx, p)
                || overvoltage_controller(cx, p)
                || matches!(
                    cx.classes().get(p),
                    PartClass::LoadSwitch
                        | PartClass::Unknown
                        | PartClass::Diode {
                            kind: None | Some(DiodeKind::Zener | DiodeKind::Tvs { .. })
                        }
                )
        })
}

/// Why an input rings when power is applied
pub(crate) struct Rings {
    pub(crate) how: String,
    pub(crate) fact: (&'static str, String, Provenance),
}

/// What the project says of the connector, else what its kind says. A battery is not plugged in live without a
/// statement, and a USB cable's supply rises under the control of its host.
pub(crate) fn rings(cx: &Ctx, input: &PowerInput) -> Option<Rings> {
    if input.kind == InputKind::Battery {
        return None;
    }
    let part = input.port.part;
    let who = &cx.board().part(part).designator;
    let hot_plug = cx.config().connectors.get(who).and_then(|c| c.hot_plug);
    if hot_plug == Some(true) {
        return Some(Rings {
            how: "is plugged in live".into(),
            fact: ("hot plug", "yes".into(), stated(cx, part, "hot_plug")),
        });
    }
    let long = cable_length(cx, part).filter(|m| *m >= cx.param(&META, "cable_min"));
    if let Some(metres) = long {
        return Some(Rings {
            how: format!("comes over {metres} m of cable"),
            fact: (
                "cable length",
                format!("{metres} m"),
                stated(cx, part, "cable_length"),
            ),
        });
    }
    (input.kind == InputKind::Barrel && hot_plug.is_none()).then(|| Rings {
        how: "is plugged in live".into(),
        fact: (
            "hot plug",
            "yes".into(),
            Provenance::Assumed {
                rule: "an adapter is plugged into a barrel jack with its power on".into(),
            },
        ),
    })
}

/// The capacitors from the nets of an input to ground, when they are all small ceramics and nothing else damps or
/// limits the input. `None` as well without a capacitor, or with one whose value does not read.
fn undamped(cx: &Ctx, input: &PowerInput) -> Option<BTreeSet<PartId>> {
    if guarded(cx, input) || input.reached.keys().any(|n| snubbed(cx, *n)) {
        return None;
    }
    let caps: BTreeSet<PartId> = input
        .reached
        .keys()
        .flat_map(|n| caps_to_ground(cx.view(), cx.classes(), cx.power(), *n))
        .collect();
    let bulk_min = cx.param(&META, "bulk_min");
    let small = |p: PartId| {
        cx.classes().get(p) == PartClass::Capacitor { polarized: false }
            && cx.values().get(p).value.is_some_and(|c| c < bulk_min)
    };
    (!caps.is_empty() && caps.iter().all(|p| small(*p))).then_some(caps)
}

/// Whether a small resistor in series with a capacitor leads from `net` to ground
pub(crate) fn snubbed(cx: &Ctx, net: NetId) -> bool {
    let damping_max = cx.param(&META, "damping_max");
    cx.conduction().edges_at(net).any(|e| {
        let far = e.far(net);
        matches!(e.element, Element::Resistor(Some(r)) if r > 0.0 && r <= damping_max)
            && !cx.power().is_ground(far)
            && !caps_to_ground(cx.view(), cx.classes(), cx.power(), far).is_empty()
    })
}

/// The supply pin behind an input that stands the least
pub(crate) struct Weakest {
    pub(crate) pin: PinId,
    pub(crate) limit: Fact<f64>,
}

pub(crate) fn weakest(cx: &Ctx, input: &PowerInput) -> Option<Weakest> {
    let limits = input
        .reached
        .keys()
        .flat_map(|n| loads(cx, *n))
        .filter_map(|pin| {
            Some(Weakest {
                pin,
                limit: limit(cx, pin)?,
            })
        });
    limits.min_by(|a, b| a.limit.value.total_cmp(&b.limit.value))
}

/// The absolute maximum of a supply pin: its own, else the one of its converter's input
fn limit(cx: &Ctx, pin: PinId) -> Option<Fact<f64>> {
    let own = cx.pins().get(pin).and_then(|p| p.abs_max.as_ref());
    if let Some(fact) = own
        && let Some(volts) = fact.value.volts(None)
    {
        return Some(Fact::new(volts, fact.source.clone()));
    }
    let b = cx.board();
    let (part, net) = (b.pin(pin).part, b.pin(pin).net?);
    cx.power_tree()
        .of_part(part)
        .any(|c| c.power_input == Some(net))
        .then_some(())?;
    let figure = cx
        .part_data()
        .entries
        .get(&part)?
        .data
        .figures
        .get("vin_abs_max")?;
    Some(Fact::new(
        figure.max?,
        Provenance::Datasheet {
            doc: figure.doc.clone(),
        },
    ))
}

fn finding(
    cx: &Ctx,
    input: &PowerInput,
    rings: &Rings,
    caps: &BTreeSet<PartId>,
    volts: f64,
    weakest: &Weakest,
) -> Finding {
    let b = cx.board();
    let port = &input.port;
    let show = |v: f64| format_si(v, Unit::Volt);
    let overshoot = cx.param(&META, "overshoot");
    let limit = &weakest.limit;
    let load = pin_list(cx, &[weakest.pin]);
    let (name, value, source) = &rings.fact;
    let mut f = cx
        .finding(&META)
        .pins(port.pins.iter().copied())
        .net(port.net)
        .related_parts(caps.iter().copied())
        .related_pins([weakest.pin])
        .message(format!(
            "the supply at {} ({}) {} and meets only ceramic capacitors, {}: it can ring up to {}, above the {} that {load} stands",
            pin_list(cx, &port.pins),
            b.net(port.net).name,
            rings.how,
            designators(cx, caps.iter().copied()),
            show(volts * overshoot),
            show(limit.value),
        ))
        .fact(*name, value, source.clone())
        .fact(
            format!("{load} absolute maximum"),
            show(limit.value),
            limit.source.clone(),
        )
        .fact("overshoot", overshoot, cx.param_source(&META, "overshoot"))
        .input("supply.volts", volts)
        .input("overshoot", overshoot)
        .input("abs_max", limit.value);
    if let Some(voltage) = cx.power_tree().voltage(port.net) {
        f = f.fact(
            format!("{} voltage", b.net(port.net).name),
            show(volts),
            voltage.source.clone(),
        );
    }
    f.fix("an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)")
        .build()
}

inventory::submit!(Registered(&Pin14));

#[cfg(test)]
mod tests {
    #[test]
    fn ringing_inputs() {
        // J1 a header on 3 m of cable, J2 a barrel jack, J3 plugged in live. Right: J4 (an electrolytic), J5 (a
        // TVS), J6 (a snubber), J7 (12 V doubles to 24 V, but the project says it is never plugged in live), J8 (a
        // header of which nothing is said), J9 (5 V: the peak stays within the rating), J10
        // (a varistor)
        let found = crate::testing::fingerprints(&super::Pin14, "pin-14_ringing_inputs");
        assert_eq!(
            found,
            [
                "PIN-14:net +12V_A|pin J1.1",
                "PIN-14:net +12V_B|pin J2.1",
                "PIN-14:net +12V_C|pin J3.1",
            ],
            "{found:?}"
        );
    }
}
