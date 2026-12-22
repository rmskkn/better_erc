//! `SHORT-9` Power to ground through a forward-biased diode or a MOSFET body diode

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::{NetId, Provenance, Unit};

pub struct Short9;

static META: CheckMeta = CheckMeta {
    id: "SHORT-9",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "forward_voltage",
        default: 1.0,
        unit: "V",
        doc: "the voltage across a diode, anode over cathode, above which it counts as a short; a diode in series with a supply on purpose drops less",
        choices: &[],
    }],
};

/// The voltage of a net and what states it; a ground's is 0 and needs no source
pub(crate) struct Level {
    min: f64,
    nominal: f64,
    max: f64,
    source: Option<Provenance>,
}

fn level(cx: &Ctx, net: NetId) -> Option<Level> {
    if cx.power().is_ground(net) {
        return Some(Level {
            min: 0.0,
            nominal: 0.0,
            max: 0.0,
            source: None,
        });
    }
    let fact = cx.power_tree().voltage(net)?;
    let span = fact.value.0;
    Some(Level {
        min: span.min.min(span.max),
        nominal: span.nominal,
        max: span.min.max(span.max),
        source: Some(fact.source.clone()),
    })
}

/// The voltages at the anode and the cathode of a diode or body diode that is forward-biased by its two power nets
/// at any voltage they may have. An LED is left out: what limits its current is `DRV-17`'s.
pub(crate) fn forward_biased(cx: &Ctx, edge: &Edge) -> Option<(Level, Level)> {
    let diode = matches!(
        edge.element,
        Element::Diode | Element::Zener | Element::BodyDiode
    );
    if !diode || cx.classes().get(edge.part).is_led() {
        return None;
    }
    let (anode, cathode) = (level(cx, edge.a)?, level(cx, edge.b)?);
    let limit = cx.param(&META, "forward_voltage");
    (anode.min - cathode.max > limit).then_some((anode, cathode))
}

impl Check for Short9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The diodes, Zeners, one-way TVS diodes and MOSFET body diodes straight between two power nets of known
    /// voltage, the anode's above the cathode's by more than a diode in series would drop
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.conduction()
            .edges
            .iter()
            .filter_map(|edge| {
                let (anode, cathode) = forward_biased(cx, edge)?;
                Some(finding(cx, edge, &anode, &cathode))
            })
            .collect()
    }
}

fn finding(cx: &Ctx, edge: &Edge, anode: &Level, cathode: &Level) -> Finding {
    let b = cx.board();
    let name = |net: NetId| b.net(net).name.as_str();
    let volts = |level: &Level| format_si(level.nominal, Unit::Volt);
    let designator = &b.part(edge.part).designator;
    let body = edge.element == Element::BodyDiode;
    let what = if body {
        format!("the body diode of {designator}")
    } else {
        designator.clone()
    };
    let mut f = cx
        .finding(&META)
        .part(edge.part)
        .nets([edge.a, edge.b])
        .message(format!(
            "{what} conducts from {} ({}) to {} ({}): nothing limits the current through it",
            name(edge.a),
            volts(anode),
            name(edge.b),
            volts(cathode),
        ))
        .input("anode", anode.min)
        .input("cathode", cathode.max);
    for (net, level) in [(edge.a, anode), (edge.b, cathode)] {
        if let Some(source) = &level.source {
            f = f.fact(
                format!("{} voltage", name(net)),
                volts(level),
                source.clone(),
            );
        }
    }
    f.fix(if body {
        "swap source and drain, so the body diode points to the higher voltage"
    } else {
        "turn the diode around, or correct the net it is on"
    })
    .build()
}

inventory::submit!(Registered(&Short9));

#[cfg(test)]
mod tests {
    #[test]
    fn forward_diodes_between_rails() {
        // Right: D2 and D6 (reverse-biased), D4 (a rail without a voltage), D7 (from the lower rail), D8 (a series
        // drop), Q2 (body diode to the higher rail)
        let found = crate::testing::fingerprints(&super::Short9, "short-9_forward_diodes");
        assert_eq!(
            found,
            [
                "SHORT-9:net +12V|net GND|part D1",
                "SHORT-9:net +3V3|net +5V|part D3",
                "SHORT-9:net +3V3|net +5V|part Q1",
                "SHORT-9:net +5V|net GND|part D5",
            ],
            "{found:?}"
        );
    }
}
