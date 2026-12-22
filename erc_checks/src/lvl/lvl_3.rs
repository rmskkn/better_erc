//! `LVL-3` I2C thresholds may allow skipping a translator

use super::level_links::rail;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::{BusIdx, Node};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Lvl3;

static META: CheckMeta = CheckMeta {
    id: "LVL-3",
    category: "LVL",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PinThresholds,
    ],
    overlaps: &[],
    params: &[Param {
        name: "margin",
        default: 0.1,
        unit: "",
        doc: "how far below the lower rail every high threshold must be, as a fraction of that rail",
        choices: &[],
    }],
};

/// A translator between two I2C buses: an IC, or a transistor per line
struct Translator {
    parts: BTreeSet<PartId>,
    sides: [BusIdx; 2],
}

/// A direct segment's pull-up rail
struct Side {
    bus: BusIdx,
    rail: NetId,
    volts: f64,
}

/// The high threshold of a pin on SCL or SDA, from a datasheet
struct Threshold {
    pin: PinId,
    volts: f64,
    source: Provenance,
}

impl Check for Lvl3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each I2C translator between pull-ups to two voltages where every part on the higher side reads the lower
    /// rail as high. Quiet when a part there has no threshold in the part database, and when a connector, another
    /// translator or a part of unknown role is on that side.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        translators(cx)
            .iter()
            .filter_map(|translator| {
                let [a, b] = translator.sides;
                let (a, b) = (side(cx, a)?, side(cx, b)?);
                let (low, high) = if a.volts < b.volts { (a, b) } else { (b, a) };
                let highest = low.volts * (1.0 - cx.param(&META, "margin"));
                if high.volts <= low.volts {
                    return None;
                }
                let thresholds = thresholds(cx, translator, high.bus)?;
                thresholds
                    .iter()
                    .all(|t| t.volts <= highest)
                    .then(|| finding(cx, translator, &low, &high, thresholds))
            })
            .collect()
    }
}

/// Every translator of the board once. An isolator is there for its barrier.
fn translators(cx: &Ctx) -> Vec<Translator> {
    let mut seen: BTreeSet<PartId> = BTreeSet::new();
    let mut out = Vec::new();
    for (at, bus) in cx.i2c().buses.iter().enumerate() {
        for node in &bus.nodes {
            let (parts, other_side) = match *node {
                Node::Translator { part, other_side }
                    if cx.classes().get(part) != PartClass::Isolator =>
                {
                    (BTreeSet::from([part]), other_side)
                }
                Node::DiscreteTranslator {
                    scl_fet,
                    sda_fet,
                    other_side,
                    ..
                } => (BTreeSet::from([scl_fet, sda_fet]), other_side),
                _ => continue,
            };
            if seen.is_disjoint(&parts) {
                seen.extend(&parts);
                out.push(Translator {
                    parts,
                    sides: [at, other_side],
                });
            }
        }
    }
    out
}

/// The buses joined to `bus` without a translator, itself included
fn segment(cx: &Ctx, bus: BusIdx) -> BTreeSet<BusIdx> {
    cx.i2c()
        .direct_segment(bus)
        .cloned()
        .unwrap_or_else(|| BTreeSet::from([bus]))
}

/// The one rail a side of a translator is pulled up to; `None` without pull-ups on the board, with several, or
/// without a voltage
fn side(cx: &Ctx, bus: BusIdx) -> Option<Side> {
    let rails: BTreeSet<NetId> = cx
        .i2c()
        .pull_ups(&segment(cx, bus))
        .into_iter()
        .map(|(_, pull_up)| pull_up.rail)
        .collect();
    let rail = *rails.first()?;
    (rails.len() == 1).then_some(Side {
        bus,
        rail,
        volts: cx.power_tree().volts(rail)?,
    })
}

/// The high thresholds of every part on a side of the translator; `None` when one is not known, when no part is
/// there, or when something else is
fn thresholds(cx: &Ctx, translator: &Translator, bus: BusIdx) -> Option<Vec<Threshold>> {
    let b = cx.board();
    let mut out = Vec::new();
    for at in segment(cx, bus) {
        let bus = &cx.i2c().buses[at];
        for node in &bus.nodes {
            let device = match *node {
                Node::Device(part) => part,
                Node::Translator { part, .. } if translator.parts.contains(&part) => continue,
                Node::DiscreteTranslator { scl_fet, .. } if translator.parts.contains(&scl_fet) => {
                    continue;
                }
                Node::TestPoint(_) | Node::Tie { .. } => continue,
                Node::Unknown(part) if off_the_line(cx, part) => continue,
                _ => return None,
            };
            for line in [bus.scl, bus.sda] {
                for pin in net_pins(b, line).filter(|pin| b.pin(*pin).part == device) {
                    out.push(threshold(cx, pin)?);
                }
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// A capacitor or a protection diode, which has no threshold
fn off_the_line(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_capacitor() || matches!(class, PartClass::Diode { .. })
}

/// The high threshold of a pin at its supply, when a datasheet states it
fn threshold(cx: &Ctx, pin: PinId) -> Option<Threshold> {
    let vih = cx.pins().get(pin)?.vih.as_ref()?;
    if vih.source.is_estimate() {
        return None;
    }
    Some(Threshold {
        pin,
        volts: vih.value.volts(rail(cx, pin).map(|r| r.volts))?,
        source: vih.source.clone(),
    })
}

fn finding(
    cx: &Ctx,
    translator: &Translator,
    low: &Side,
    high: &Side,
    thresholds: Vec<Threshold>,
) -> Finding {
    let b = cx.board();
    let name = |side: &Side| &b.net(side.rail).name;
    let bus = &cx.i2c().buses[high.bus];
    let devices: BTreeSet<PartId> = thresholds.iter().map(|t| b.pin(t.pin).part).collect();
    let highest = thresholds.iter().map(|t| t.volts).fold(0.0, f64::max);
    let who = designators(cx, translator.parts.iter().copied());
    let reads = if devices.len() == 1 { "reads" } else { "read" };
    let mut f = cx
        .finding(&META)
        .parts(translator.parts.iter().copied())
        .nets([bus.scl, bus.sda])
        .related_nets([low.rail, high.rail])
        .related_parts(devices.iter().copied())
        .message(format!(
            "{who} translates I2C from {} ({}) to {} ({}), but {} {reads} {} as high: one bus at {} would do without {who}",
            name(low),
            format_si(low.volts, Unit::Volt),
            name(high),
            format_si(high.volts, Unit::Volt),
            designators(cx, devices.iter().copied()),
            format_si(highest, Unit::Volt),
            format_si(low.volts, Unit::Volt)
        ));
    for side in [low, high] {
        if let Some(fact) = cx.power_tree().voltage(side.rail) {
            f = f.fact(
                format!("{} voltage", name(side)),
                format_si(side.volts, Unit::Volt),
                fact.source.clone(),
            );
        }
        f = f.input(name(side), side.volts);
    }
    for t in thresholds {
        let pin = b.pin_name(t.pin);
        f = f
            .fact(
                format!("{pin} VIH"),
                format_si(t.volts, Unit::Volt),
                t.source,
            )
            .input(format!("{pin}.VIH"), t.volts);
    }
    f.fix(format!(
        "pull the whole bus up to {} and drop {who}, with a note on the sheet that a later part must accept that level",
        name(low)
    ))
    .build()
}

inventory::submit!(Registered(&Lvl3));

#[cfg(test)]
mod tests {
    #[test]
    fn translators_no_part_needs() {
        // The converters U2 and U4 read 1.2 V as high whatever their supply: U1 and the pair Q1, Q2 could go from
        // their 1.8 V side. Kept: U5, as the expander U7 beside U6 wants 0.7 of 3.3 V; U8, whose far side has a
        // connector; U10, both of whose sides are at 3.3 V
        let found = crate::testing::fingerprints(&super::Lvl3, "lvl-3_dead_weight_translators");
        assert_eq!(
            found,
            [
                "LVL-3:net /SCL_AUX_H|net /SDA_AUX_H|part Q1|part Q2",
                "LVL-3:net /SCL_PWR_H|net /SDA_PWR_H|part U1"
            ],
            "{found:?}"
        );
    }
}
