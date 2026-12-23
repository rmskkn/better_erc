//! `LOGIC-4` Sum of the pin currents above the total an MCU allows

use super::logic_6::{Load, surely_drives, total, volts};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Logic4;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-4",
    category: "LOGIC",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// What the pins of a part give or take together
struct Sum {
    high: bool,
    amps: f64,
    pins: BTreeSet<PinId>,
    loads: Vec<Load>,
    /// The nets that supply the pins, for the pins that source
    supplies: BTreeSet<NetId>,
}

/// A total of the part database
struct Limit {
    amps: f64,
    doc: String,
    source: Provenance,
}

/// A net with the pins of the part that may drive it: more than one pin on a net feeds the same loads
struct Driven {
    pins: Vec<PinId>,
    /// Whether one of them surely drives, so that a resistor alone is a load
    sure: bool,
    /// The supply of a pin that drives high
    high: Option<NetId>,
    low: bool,
}

impl Check for Logic4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts with a total pin current in the part database, against the sum of the currents through the LEDs and
    /// resistors on all their outputs and ports, everything high for the sourced total and everything low for the sunk
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter_map(|part| {
                let source = limit(cx, part, "io_source_total");
                let sink = limit(cx, part, "io_sink_total");
                if source.is_none() && sink.is_none() {
                    return None;
                }
                let nets = driven(cx, part);
                [(true, source), (false, sink)]
                    .into_iter()
                    .filter_map(|(high, limit)| Some((sum(cx, &nets, high), limit?)))
                    .filter(|(sum, limit)| sum.amps > limit.amps)
                    .max_by(|x, y| (x.0.amps / x.1.amps).total_cmp(&(y.0.amps / y.1.amps)))
                    .map(|(sum, limit)| finding(cx, part, &sum, &limit))
            })
            .collect()
    }
}

fn limit(cx: &Ctx, part: PartId, key: &str) -> Option<Limit> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get(key)?;
    Some(Limit {
        amps: figure.max?,
        doc: figure.doc.clone(),
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

fn driven(cx: &Ctx, part: PartId) -> BTreeMap<NetId, Driven> {
    let b = cx.board();
    let mut out: BTreeMap<NetId, Driven> = BTreeMap::new();
    for pin in &b.part(part).pins {
        let Some(net) = b.pin(*pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        let Some(p) = cx.pins().get(*pin) else {
            continue;
        };
        let Some(drive) = p.drive.as_ref().map(|drive| drive.value) else {
            continue;
        };
        if drive == Drive::Input {
            continue;
        }
        let on = out.entry(net).or_insert(Driven {
            pins: Vec::new(),
            sure: false,
            high: None,
            low: false,
        });
        on.pins.push(*pin);
        on.sure |= surely_drives(cx, *pin, net, drive);
        on.low |= drive != Drive::OpenSource;
        if drive != Drive::OpenDrain {
            on.high = on.high.or(p.supply.as_ref().map(|supply| supply.value));
        }
    }
    out
}

/// The loads of all nets at one level. A part that two nets share, such as one LED behind two resistors, counts once,
/// with the way that takes the most.
fn sum(cx: &Ctx, nets: &BTreeMap<NetId, Driven>, high: bool) -> Sum {
    let mut ways: Vec<(&Driven, Load)> = Vec::new();
    for (net, on) in nets {
        let level = if high {
            on.high.and_then(|supply| volts(cx, supply))
        } else {
            on.low.then_some(0.0)
        };
        let Some(level) = level else {
            continue;
        };
        let total = total(cx, *net, level, high, on.sure);
        ways.extend(total.loads.into_iter().map(|load| (on, load)));
    }
    ways.sort_by(|x, y| y.1.amps.total_cmp(&x.1.amps));
    let mut out = Sum {
        high,
        amps: 0.0,
        pins: BTreeSet::new(),
        loads: Vec::new(),
        supplies: BTreeSet::new(),
    };
    let mut counted: BTreeSet<PartId> = BTreeSet::new();
    for (on, load) in ways {
        if load.parts.iter().any(|part| counted.contains(part)) {
            continue;
        }
        counted.extend(load.parts.iter().copied());
        out.amps += load.amps;
        out.pins.extend(on.pins.iter().copied());
        out.supplies.extend(on.high.filter(|_| high));
        out.loads.push(load);
    }
    out
}

fn finding(cx: &Ctx, part: PartId, sum: &Sum, limit: &Limit) -> Finding {
    let b = cx.board();
    let name = &b.part(part).designator;
    let parts: BTreeSet<PartId> = sum.loads.iter().flat_map(|l| l.parts.clone()).collect();
    let ends: BTreeSet<NetId> = sum.loads.iter().map(|l| l.end).collect();
    let names: Vec<&str> = ends.iter().map(|n| b.net(*n).name.as_str()).collect();
    let (level, does, way, key) = if sum.high {
        ("high", "source", "to", "io_source_total")
    } else {
        ("low", "sink", "from", "io_sink_total")
    };
    let most = format_si(limit.amps, Unit::Ampere);
    let nets: BTreeSet<NetId> = ends.iter().chain(&sum.supplies).copied().collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_pins(sum.pins.iter().copied())
        .related_parts(parts.iter().copied())
        .related_nets(nets.iter().copied())
        .message(format!(
            "with {} of its pins {level} at once, {name} would {does} {} through {} {way} {}, above the {most} that \
             all its pins may {does} together",
            sum.pins.len(),
            format_si(sum.amps, Unit::Ampere),
            designators(cx, parts.iter().copied()),
            and_list(&names),
        ))
        .fact(
            format!("{name} {key}"),
            format!("{most} ({})", limit.doc),
            limit.source.clone(),
        )
        .input(key, limit.amps)
        .input("current", sum.amps)
        .fix(
            "larger series resistors, a driver or transistors for the loads, or firmware that never turns them all on \
             at once, with the finding waived for that reason",
        );
    for net in nets {
        if let Some(v) = cx.power_tree().voltage(net) {
            f = f.fact(
                format!("{} voltage", b.net(net).name),
                format_si(v.value.0.nominal, Unit::Volt),
                v.source.clone(),
            );
        }
    }
    let mut told: BTreeSet<PartId> = BTreeSet::new();
    for led in sum.loads.iter().flat_map(|l| &l.leds) {
        if told.insert(led.part) {
            f = f.fact(
                format!("{} forward voltage", b.part(led.part).designator),
                format_si(led.volts, Unit::Volt),
                led.source.clone(),
            );
        }
    }
    f.build()
}

inventory::submit!(Registered(&Logic4));

#[cfg(test)]
mod tests {
    #[test]
    fn loads_above_the_total() {
        // U1 lights eight LEDs of 13.4 mA each, above its 80 mA. Right: U2, the same part, with eight of 1.3 mA
        let found = crate::testing::fingerprints(&super::Logic4, "logic-4_total_current");
        assert_eq!(found, ["LOGIC-4:part U1"], "{found:?}");
    }
}
