//! `RATE-22` Zener power at the maximum current its series resistor allows

use super::diode_source::{
    Beside, Channels, Toward, Worst, about, behind, beside, rail_facts, rail_names, rails_of,
    rating,
};
use super::rate_11_supply::{database, part_number};
use crate::component::SAME_REL;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::{PartClass, Unit};

pub struct Rate22;

static META: CheckMeta = CheckMeta {
    id: "RATE-22",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

const ZENER: PartClass = PartClass::Diode {
    kind: Some(DiodeKind::Zener),
};

impl Check for Rate22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each zener with its voltage and power rating in the part database, behind series resistors from rails of known
    /// voltage: the power it takes at the rails' highest voltage with no load beside it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut worst = Worst::default();
        for zener in &cx.conduction().edges {
            if zener.element != Element::Zener || !cx.classes().is(zener.part, ZENER) {
                continue;
            }
            if let Some((share, finding)) = judge(cx, zener) {
                worst.add(zener.part, share, finding);
            }
        }
        worst.findings()
    }
}

/// The zener's power over its rating with the finding on it, when it is above
fn judge(cx: &Ctx, zener: &Edge) -> Option<(f64, Finding)> {
    let limit = rating(cx, zener.part, "power_max")?;
    let entry = cx.part_data().get(zener.part)?;
    let figure = entry.data.figures.get("zener_voltage")?;
    let lowest = figure.min.or(figure.typ).or(figure.max)?;
    let highest = figure.max.or(figure.typ).or(figure.min)?;
    let Beside {
        siemens,
        same_way: false,
        other_way: false,
    } = beside(cx, zener)?
    else {
        return None;
    };
    let high = behind(cx, zener, zener.b, Toward::High, Channels::Conducting)?;
    let low = behind(cx, zener, zener.a, Toward::Low, Channels::Conducting)?;
    let ohms = high.ohms + low.ohms;
    if ohms <= 0.0 {
        return None;
    }
    let across = high.volts - low.volts;
    // Of the voltages its tolerance allows, the one that takes the most power: the nearest to half the open voltage
    let volts = (across / (2.0 * (1.0 + ohms * siemens))).clamp(lowest, highest);
    let amperes = (across - volts) / ohms - volts * siemens;
    let watts = volts * amperes;
    if amperes <= 0.0 || watts <= limit.value * (1.0 + SAME_REL) {
        return None;
    }
    let reference = &cx.board().part(zener.part).designator;
    let resistors: Vec<_> = high
        .resistors
        .iter()
        .chain(&low.resistors)
        .copied()
        .collect();
    let finding = cx
        .finding(&META)
        .part(zener.part)
        .related_parts(resistors.iter().copied())
        .related_nets(high.rails.iter().copied())
        .message(format!(
            "{reference} ({}) takes about {} from {} through {} and dissipates {}, above its power rating of {}",
            part_number(cx, zener.part),
            about(amperes, Unit::Ampere),
            rail_names(cx, &high.rails),
            designators(cx, resistors),
            about(watts, Unit::Watt),
            format_si(limit.value, Unit::Watt)
        ));
    let finding = rail_facts(cx, finding, rails_of(&high, &low))
        .fact(
            "zener voltage",
            format!("{} ({})", about(volts, Unit::Volt), figure.doc),
            database(entry),
        )
        .fact(
            "power rating",
            format!("{} ({})", format_si(limit.value, Unit::Watt), limit.doc),
            limit.source,
        )
        .input(format!("{reference}.zener_voltage"), volts)
        .input(format!("{reference}.power_max"), limit.value)
        .input("ohms", ohms)
        .fix("a larger series resistor, or a zener in a package with a higher power rating")
        .build();
    Some((watts / limit.value, finding))
}

inventory::submit!(Registered(&Rate22));

#[cfg(test)]
mod tests {
    use super::Rate22;

    #[test]
    fn zeners_above_their_power() {
        // D1 5.1 V behind 100 Ω from +24V; D4 between the gate and +24V of a P-channel MOSFET whose gate a transistor
        // pulls down through 220 Ω. Right or not judged: D2 (1 kΩ from +12V), D3 (two resistors divide +24V), D5 (no part
        // data), D6 (behind an input of no known voltage)
        let found = crate::testing::fingerprints(&Rate22, "rate-22_zener_power");
        assert_eq!(found, ["RATE-22:part D1", "RATE-22:part D4"], "{found:?}");
    }
}
