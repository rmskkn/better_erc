//! `BAT-2` Charger thermistor pin floating or tied in a way that disables charging

use super::pin_net::held;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::class::RegulatorKind;
use erc_model::part_data::{Figure, WhenOpen};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::ops::RangeInclusive;

pub struct Bat2;

static META: CheckMeta = CheckMeta {
    id: "BAT-2",
    category: "BAT",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "resistor_tolerance",
        default: 0.5,
        unit: "",
        doc: "how far a fixed resistor may differ from the datasheet's value, as a fraction of it, where the part data gives no limits",
        choices: &[],
    }],
};

impl Check for Bat2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The thermistor pins of the chargers whose part data gives the resistor that stands in for a thermistor
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let charger = PartClass::Regulator {
            kind: Some(RegulatorKind::Charger),
        };
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if cx.classes().get(part) != charger {
                continue;
            }
            let figure = cx
                .part_data()
                .get(part)
                .and_then(|entry| entry.data.figures.get("ts_resistor"));
            let Some((figure, wanted)) = figure.and_then(|f| Some((f, f.typ?))) else {
                continue;
            };
            let pins = cx
                .pins()
                .of_part(cx.view(), part, |u| u == PinUse::Thermistor);
            for pin in pins {
                if let Some(fault) = fault(cx, pin, &allowed(cx, figure, wanted)) {
                    out.push(finding(cx, pin, &fault, figure, wanted));
                }
            }
        }
        out
    }
}

/// The resistances to ground that read as a battery in its temperature range: the datasheet's limits, else the
/// tolerance around its value
fn allowed(cx: &Ctx, figure: &Figure, wanted: f64) -> RangeInclusive<f64> {
    let off = wanted * cx.param(&META, "resistor_tolerance");
    figure.min.unwrap_or(wanted - off)..=figure.max.unwrap_or(wanted + off)
}

/// What is wrong at a thermistor pin
enum Fault {
    Open,
    /// On a ground or a rail
    Tied(NetId),
    /// Resistors to ground outside what the charger takes
    Resistor(Vec<PartId>, f64),
}

/// The fault of a pin that wants a thermistor or a resistor of `allowed` ohms to ground; `None` when a thermistor, a
/// connector or any other part is on it
fn fault(cx: &Ctx, pin: PinId, allowed: &RangeInclusive<f64>) -> Option<Fault> {
    let power = cx.power();
    let held = held(cx, pin, &|n| power.is_power_net(n))?;
    if let Some(net) = held.nets.iter().find(|n| power.is_power_net(**n)) {
        return Some(Fault::Tied(*net));
    }
    if held.resistors.is_empty() {
        let open = cx
            .pins()
            .get(pin)
            .and_then(|p| p.when_open.as_ref())
            .map(|f| f.value);
        return (open != Some(WhenOpen::Allowed)).then_some(Fault::Open);
    }
    if !held
        .resistors
        .iter()
        .all(|(_, _, far)| power.is_ground(*far))
    {
        return None;
    }
    let ohms = held.ohms_to(|n| power.is_ground(n))?;
    (!allowed.contains(&ohms)).then(|| {
        let parts = held.resistors.iter().map(|(part, _, _)| *part).collect();
        Fault::Resistor(parts, ohms)
    })
}

fn finding(cx: &Ctx, pin: PinId, fault: &Fault, figure: &Figure, wanted: f64) -> Finding {
    let b = cx.board();
    let who = &b.part(b.pin(pin).part).designator;
    let asked = format_si(wanted, Unit::Ohm);
    let mut f = cx.finding(&META).pin(pin);
    let state = match fault {
        Fault::Open => "is not connected".to_owned(),
        Fault::Tied(net) => {
            f = f.related_nets([*net]);
            format!("is tied to {}", b.net(*net).name)
        }
        Fault::Resistor(parts, ohms) => {
            let value = format_si(*ohms, Unit::Ohm);
            f = f.related_parts(parts.iter().copied()).fact(
                "resistance to ground",
                &value,
                derived(),
            );
            if figure.min.is_none() || figure.max.is_none() {
                f = f.fact(
                    "resistor_tolerance",
                    cx.param(&META, "resistor_tolerance"),
                    cx.param_source(&META, "resistor_tolerance"),
                );
            }
            format!(
                "has {value} to ground ({})",
                designators(cx, parts.iter().copied())
            )
        }
    };
    f.message(format!(
        "{} {state}, where {who} needs a battery thermistor or {asked} to ground: it reads a battery outside its temperature range and does not charge",
        pin_list(cx, &[pin])
    ))
    .fact(
        format!("{who} resistor in place of a thermistor"),
        &asked,
        Provenance::Datasheet {
            doc: figure.doc.clone(),
        },
    )
    .input("state", &state)
    .input("ts_resistor", wanted)
    .fix(format!(
        "the thermistor of the battery pack, or {asked} from the pin to ground when the pack has none"
    ))
    .build()
}

fn derived() -> Provenance {
    Provenance::Derived {
        rule: "the Value fields of the resistors on the pin, in parallel".into(),
    }
}

inventory::submit!(Registered(&Bat2));

#[cfg(test)]
mod tests {
    #[test]
    fn thermistor_pins() {
        // U1 open, U2 on ground, U3 on the input rail, U4 with 1 kΩ, U10 with 47 kΩ. Right: U5 (10 kΩ), U6 (a
        // thermistor), U7 (the pack's thermistor over a connector), U8 (no part data), U9 (20 kΩ, in the window)
        let found = crate::testing::fingerprints(&super::Bat2, "bat-2_thermistor_pins");
        assert_eq!(
            found,
            [
                "BAT-2:pin U1.5",
                "BAT-2:pin U10.5",
                "BAT-2:pin U2.5",
                "BAT-2:pin U3.5",
                "BAT-2:pin U4.5",
            ],
            "{found:?}"
        );
    }
}
