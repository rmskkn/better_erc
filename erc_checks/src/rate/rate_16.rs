//! `RATE-16` Ceramic capacitor DC-bias derating ignored

use crate::meta::*;
use crate::pas::pasdiel::bodies;
use crate::required::joined;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::calc::bias::{Bias, Left};
use erc_analysis::conduction::Element;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::passive::DielectricClass;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate16;

static META: CheckMeta = CheckMeta {
    id: "RATE-16",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[],
};

/// What the converters on one input rail need there, with the one that needs the most
struct Demand<'c> {
    converters: BTreeSet<PartId>,
    most: PartId,
    farads: f64,
    figure: &'c Figure,
}

impl Check for Rate16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The input rails of converters that state the effective capacitance they need: the ceramics of the rail, by the
    /// bias curves of their order codes at its voltage, against that. A capacitor without a curve counts with its
    /// nominal value, so the sum is no less than what is there.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let bias = Bias::of(cx.view(), cx.passive_tech(), &cx.config().part_files);
        demands(cx)
            .iter()
            .filter_map(|(net, demand)| judge(cx, &bias, *net, demand))
            .collect()
    }
}

/// The demands by the net of the input
fn demands<'c>(cx: &'c Ctx) -> BTreeMap<NetId, Demand<'c>> {
    let mut out: BTreeMap<NetId, Demand> = BTreeMap::new();
    for converter in &cx.power_tree().converters {
        let input = converter.power_input.or_else(|| {
            let mut inputs = converter.inputs.iter();
            inputs.next().copied().filter(|_| inputs.next().is_none())
        });
        let figure = cx
            .part_data()
            .get(converter.part)
            .and_then(|e| e.data.figures.get("input_cap_effective"));
        let (Some(net), Some(figure)) = (input, figure) else {
            continue;
        };
        let Some(farads) = figure.min else {
            continue;
        };
        let demand = out.entry(net).or_insert_with(|| Demand {
            converters: BTreeSet::new(),
            most: converter.part,
            farads,
            figure,
        });
        demand.converters.insert(converter.part);
        if farads > demand.farads {
            demand.most = converter.part;
            demand.farads = farads;
            demand.figure = figure;
        }
    }
    out
}

fn judge(cx: &Ctx, bias: &Bias, net: NetId, demand: &Demand) -> Option<Finding> {
    let voltage = cx.power_tree().voltage(net)?;
    let volts = voltage.value.0.nominal;
    let bank = bank(cx, net)?;
    let left: BTreeMap<PartId, Left> = bank
        .keys()
        .filter_map(|part| Some((*part, bias.left(*part, volts)?)))
        .collect();
    let nominal: f64 = bank.values().sum();
    let most: f64 = bank
        .iter()
        .map(|(part, farads)| left.get(part).map_or(*farads, |l| l.farads))
        .sum();
    let known = || left.iter().filter(|(_, l)| l.curve.is_some());
    // Too little by the nominal values already is another fault
    if nominal < demand.farads || most >= demand.farads || known().next().is_none() {
        return None;
    }
    // PAS-11 has the class 3 ones, whatever the voltage
    let class3 = |part: &PartId| {
        bodies(cx, *part)
            .iter()
            .any(|b| b.class() == Some(DielectricClass::Class3))
    };
    if bank.keys().any(class3) {
        return None;
    }
    Some(report(
        cx,
        net,
        demand,
        &bank,
        most,
        known(),
        (volts, &voltage.source),
    ))
}

fn report<'l>(
    cx: &Ctx,
    net: NetId,
    demand: &Demand,
    bank: &BTreeMap<PartId, f64>,
    most: f64,
    known: impl Iterator<Item = (&'l PartId, &'l Left)>,
    (volts, source): (f64, &Provenance),
) -> Finding {
    let b = cx.board();
    let rail = &b.net(net).name;
    let who = &b.part(demand.most).designator;
    let farads = |f: f64| format_si(f, Unit::Farad);
    let mut f = cx
        .finding(&META)
        .net(net)
        .parts(demand.converters.iter().copied())
        .related_parts(bank.keys().copied());
    let mut losses = Vec::new();
    for (part, left) in known {
        let name = &b.part(*part).designator;
        losses.push(format!(
            "{name} keeps {} of {}",
            farads(left.farads),
            farads(left.nominal)
        ));
        if let Some((curve, doc)) = &left.curve {
            f = f
                .fact(
                    format!("{name} at {volts:.1} V"),
                    format!("{} ({doc})", farads(left.farads)),
                    curve.clone(),
                )
                .input(format!("{name}.left"), left.farads);
        }
    }
    let sum: f64 = bank.values().sum();
    let have = if bank.len() == 1 { "has" } else { "have" };
    f.message(format!(
        "{who} needs {} of effective capacitance at its input {rail}, where {} {have} at most {} at {volts:.1} V and {} without bias: {}",
        farads(demand.farads),
        designators(cx, bank.keys().copied()),
        farads(most),
        farads(sum),
        and_list(&losses),
    ))
    .fact(
        format!("{who} least effective input capacitance"),
        format!("{} ({})", farads(demand.farads), demand.figure.doc),
        entry_of(cx, demand.most),
    )
    .fact(format!("{rail} voltage"), format!("{volts:.1} V"), source.clone())
    .input("least", demand.farads)
    .input("volts", volts)
    .fix("capacitors of a higher rated voltage or a larger case by their bias curve, or more of them")
    .build()
}

fn entry_of(cx: &Ctx, part: PartId) -> Provenance {
    match cx.part_data().get(part) {
        Some(entry) => Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
        None => Provenance::Derived {
            rule: "part data".to_owned(),
        },
    }
}

/// The capacitors from a rail to ground with their values, F; `None` when one does not read or is an array
fn bank(cx: &Ctx, net: NetId) -> Option<BTreeMap<PartId, f64>> {
    let mut out = BTreeMap::new();
    for net in joined(cx, [net], false) {
        for edge in cx.conduction().edges_at(net) {
            let Element::Capacitor(farads) = edge.element else {
                continue;
            };
            if !cx.power().is_ground(edge.far(net)) {
                continue;
            }
            if cx.board().part(edge.part).pins.len() != 2 {
                return None;
            }
            out.insert(edge.part, farads?);
        }
    }
    Some(out)
}

inventory::submit!(Registered(&Rate16));

#[cfg(test)]
mod tests {
    #[test]
    fn input_capacitors() {
        // U1 needs 4.7 µF: C1 keeps 4 µF of 10 µF at 12 V. Right: C2 and C3 together; C4 has no curve
        let found = crate::testing::fingerprints(&super::Rate16, "rate-16_dc_bias");
        assert_eq!(found, ["RATE-16:net +12V_A|part U1"], "{found:?}");
    }
}
