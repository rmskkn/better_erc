//! `ANA-9` Op-amp driving a capacitive load without an isolation resistor

use super::analog_path::{joined, series_ohms};
use super::connected;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::analog::{AmpPin, amp_pin};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ana9;

static META: CheckMeta = CheckMeta {
    id: "ANA-9",
    category: "ANA",
    severity: Severity::Warning,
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
    params: &[Param {
        name: "cable_capacitance",
        default: 100e-12,
        unit: "F/m",
        doc: "the capacitance of a metre of cable, for a connector whose cable length the project file states",
        choices: &[],
    }],
};

impl Check for Ana9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The outputs of the amplifiers with a stable load capacitance in the part data, against the capacitors and
    /// cables on them with no resistance between
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let Some(figure) = entry.data.figures.get("cap_load_max") else {
                continue;
            };
            for pin in &b.part(*part).pins {
                let p = b.pin(*pin);
                let is_output = amp_pin(&p.name, p.etype.get().copied())
                    .is_some_and(|(role, _)| role == AmpPin::Out);
                if is_output {
                    out.extend(overloaded(cx, *part, *pin, figure));
                }
            }
        }
        out
    }
}

/// The finding on an output with more capacitance on it than the part is stable with
fn overloaded(cx: &Ctx, part: PartId, output: PinId, figure: &Figure) -> Option<Finding> {
    let limit = figure.max?;
    let net = connected(cx, Some(output))?;
    let region = joined(cx, net, 0.0, true, &series_ohms);
    // A regulator beside the amplifier holds the net, and its output capacitors are the regulator's
    let held = |n: &NetId| cx.power().is_ground(*n) || cx.power_tree().made_by(*n).is_some();
    if region.keys().any(held) {
        return None;
    }
    let capacitors = capacitors(cx, &region);
    let cables = cables(cx, &region);
    let per_metre = cx.param(&META, "cable_capacitance");
    let total = capacitors.values().sum::<f64>() + cables.values().sum::<f64>() * per_metre;
    if total <= limit {
        return None;
    }
    let b = cx.board();
    let farads = |f: f64| format_si(f, Unit::Farad);
    let mut loads = Vec::new();
    if !capacitors.is_empty() {
        loads.push(designators(cx, capacitors.keys().copied()));
    }
    for connector in cables.keys() {
        loads.push(format!("the cable at {}", b.part(*connector).designator));
    }
    let mut f = cx
        .finding(&META)
        .part(part)
        .pin(output)
        .related_parts(capacitors.keys().chain(cables.keys()).copied())
        .message(format!(
            "{} drives {} with no resistor between, {} in all: the part is stable with up to {}, so the output may ring or oscillate",
            pin_list(cx, &[output]),
            and_list(&loads),
            farads(total),
            farads(limit),
        ))
        .fact(
            format!("{} stable load", b.part(part).designator),
            farads(limit),
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        )
        .input("cap_load_max", limit)
        .input("load", total);
    for (capacitor, value) in &capacitors {
        let source = cx.values().get(*capacitor).source.clone();
        f = f.fact(
            &b.part(*capacitor).designator,
            farads(*value),
            source.unwrap_or_else(|| Provenance::Derived {
                rule: "the capacitor's value".to_owned(),
            }),
        );
    }
    for (connector, metres) in &cables {
        // A typical figure of cables, not one of this cable
        let source = match cx.param_source(&META, "cable_capacitance") {
            stated @ Provenance::ProjectFile { .. } => stated,
            _ => Provenance::Assumed {
                rule: "the param `cable_capacitance`".to_owned(),
            },
        };
        f = f.fact(
            format!("cable at {}", b.part(*connector).designator),
            format!("{metres} m, {}", farads(metres * per_metre)),
            source,
        );
    }
    Some(
        f.fix("a resistor of 10 Ω to 100 Ω between the output and the capacitance, with the feedback taken before it, or an amplifier made for capacitive loads")
            .build(),
    )
}

/// The capacitance of each capacitor from the nets to a rail or ground. One with a polarity is left out: its series
/// resistance isolates it.
fn capacitors(cx: &Ctx, region: &BTreeMap<NetId, f64>) -> BTreeMap<PartId, f64> {
    let mut out = BTreeMap::new();
    for net in region.keys() {
        for edge in cx.conduction().edges_at(*net) {
            let far = edge.far(*net);
            let Element::Capacitor(Some(farads)) = edge.element else {
                continue;
            };
            let polarized = cx.classes().get(edge.part) == PartClass::Capacitor { polarized: true };
            if polarized || region.contains_key(&far) || !cx.power().is_power_net(far) {
                continue;
            }
            *out.entry(edge.part).or_insert(0.0) += farads;
        }
    }
    out
}

/// The connectors on the nets whose cable the project file gives a length, in metres
fn cables(cx: &Ctx, region: &BTreeMap<NetId, f64>) -> BTreeMap<PartId, f64> {
    let b = cx.board();
    region
        .keys()
        .flat_map(|n| net_pins(b, *n))
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p) && matches!(cx.classes().get(*p), PartClass::Connector { .. }))
        .filter_map(|p| {
            let stated = cx.config().connectors.get(&b.part(p).designator)?;
            Some((p, stated.cable_length.filter(|metres| *metres > 0.0)?))
        })
        .collect()
}

inventory::submit!(Registered(&Ana9));

#[cfg(test)]
mod tests {
    #[test]
    fn capacitors_on_outputs() {
        // U1 with C1 on its output; U2 with C2 behind the 0 Ω R2; U3 with 10 m of cable at J1. Right: U4 with 47 Ω before
        // C3, U5 with 100 pF, U6 with 1 m of cable at J2, U7 with a tantalum, U8 with its capacitor in the feedback
        let found = crate::testing::fingerprints(&super::Ana9, "ana-9_capacitive_loads");
        assert_eq!(
            found,
            [
                "ANA-9:part U1|pin U1.1",
                "ANA-9:part U2|pin U2.1",
                "ANA-9:part U3|pin U3.1"
            ],
            "{found:?}"
        );
    }
}
