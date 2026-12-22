//! `I2C-8` Pull-up too weak for the bus speed

use super::i2c_capacitance::{
    BUS_SPEED, CABLE_CAPACITANCE, Mode, PIN_CAPACITANCE, TRACE_CAPACITANCE, assumed, breakdown,
    estimate, mode, picofarads,
};
use super::{lines, names, ohms, shown};
use crate::io::net_pulls;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::part_on_net;
use erc_analysis::i2c::{BusIdx, I2cBus, PullUp, rail_goes_nowhere};
use erc_analysis::i2c_capacitance::LineCapacitance;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Unit};
use std::collections::BTreeSet;

pub struct I2c8;

static META: CheckMeta = CheckMeta {
    id: "I2C-8",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &["I2C-9"],
    params: &[
        BUS_SPEED,
        PIN_CAPACITANCE,
        TRACE_CAPACITANCE,
        CABLE_CAPACITANCE,
    ],
};

/// The 30 % to 70 % rise time of an RC edge in units of RC: ln(0.7 / 0.3)
const RISE_PER_RC: f64 = 0.8473;

/// A line of a segment with what decides its rise time
struct LineRise {
    name: &'static str,
    /// Every pull-up on the line
    pull_ups: BTreeSet<PartId>,
    /// Their resistance in parallel
    ohms: f64,
    capacitance: LineCapacitance,
}

impl LineRise {
    fn rise_time(&self) -> f64 {
        RISE_PER_RC * self.ohms * self.capacitance.total()
    }
}

impl Check for I2c8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Direct segments (buses joined by ties) with a line that all its pull-ups in parallel raise too slowly for
    /// `i2c.bus_speed`. A segment without a pull-up pair, with a pair that goes nowhere or to a ground, or with a
    /// pull-up whose value does not read is another check's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let mode = mode(cx, &META);
        let mut out = Vec::new();
        for segment in &i2c.direct_segments {
            let pairs = i2c.pull_ups(segment);
            if pairs.is_empty()
                || pairs.iter().any(|(_, pu)| {
                    cx.power().is_ground(pu.rail) || rail_goes_nowhere(cx.board(), cx.classes(), pu)
                })
            {
                continue;
            }
            let c = estimate(cx, &META, segment);
            let scl = pull_ups(cx, segment, |b| b.scl, |pu| pu.scl);
            let sda = pull_ups(cx, segment, |b| b.sda, |pu| pu.sda);
            let (Some(scl_ohms), Some(sda_ohms)) = (parallel(cx, &scl), parallel(cx, &sda)) else {
                continue;
            };
            let mut slow = vec![
                LineRise {
                    name: "SCL",
                    pull_ups: scl,
                    ohms: scl_ohms,
                    capacitance: c.scl,
                },
                LineRise {
                    name: "SDA",
                    pull_ups: sda,
                    ohms: sda_ohms,
                    capacitance: c.sda,
                },
            ];
            slow.retain(|l| l.rise_time() > mode.rise_max);
            if !slow.is_empty() {
                out.push(finding(cx, segment, &pairs, &slow, &mode));
            }
        }
        out
    }
}

/// The finding on the slow lines of a segment. Its subjects are the pulled-up buses and the slow lines' pull-ups:
/// `I2C-9`'s on the same pull-ups, which then folds into this one.
fn finding(
    cx: &Ctx,
    segment: &BTreeSet<BusIdx>,
    pairs: &[(BusIdx, PullUp)],
    slow: &[LineRise],
    mode: &Mode,
) -> Finding {
    let i2c = cx.i2c();
    let resistors: BTreeSet<PartId> = slow
        .iter()
        .flat_map(|l| l.pull_ups.iter().copied())
        .collect();
    let edges: Vec<String> = slow
        .iter()
        .map(|l| {
            format!(
                "{} rises in {} at {}",
                l.name,
                nanoseconds(l.rise_time()),
                picofarads(l.capacitance.total())
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .nets(pairs.iter().flat_map(|(i, _)| lines(&i2c.buses[*i])))
        .parts(resistors.iter().copied())
        .related_nets(segment.iter().flat_map(|i| lines(&i2c.buses[*i])))
        .message(format!(
            "I2C bus {}: pull-ups {} too weak for {}: an estimated {}, {} allowed",
            names(cx, segment),
            designators(cx, resistors.iter().copied()),
            mode.speed,
            edges.join(" and "),
            nanoseconds(mode.rise_max)
        ));
    for r in &resistors {
        let v = ohms(cx, *r);
        if let Some(src) = &v.source {
            f = f.fact(&cx.board().part(*r).designator, shown(&v), src.clone());
        }
    }
    for l in slow {
        f = f
            .related_parts(l.capacitance.capacitors.iter().copied())
            .fact(
                format!("{} capacitance", l.name),
                breakdown(cx, &l.capacitance),
                assumed(),
            );
    }
    // The line with the most capacitance sets the pull-up both lines should have
    let most = slow
        .iter()
        .map(|l| l.capacitance.total())
        .fold(0.0, f64::max);
    f.fact(
        BUS_SPEED.name,
        mode.speed,
        cx.param_source(&META, BUS_SPEED.name),
    )
    .fix(format!(
        "pull-ups of at most {} per line, a slower bus, or a buffer that splits the capacitance (TI SLVA689)",
        format_si((mode.rise_max / (RISE_PER_RC * most)).floor(), Unit::Ohm)
    ))
    .build()
}

/// The pull-ups of one line of a segment: its buses' pairs, their redundant pull-ups, and any other resistor from the
/// line to a rail or to an output that switches it
fn pull_ups(
    cx: &Ctx,
    segment: &BTreeSet<BusIdx>,
    line: impl Fn(&I2cBus) -> NetId,
    of_pair: impl Fn(&PullUp) -> PartId,
) -> BTreeSet<PartId> {
    let mut out = BTreeSet::new();
    for i in segment {
        let bus = &cx.i2c().buses[*i];
        let net = line(bus);
        out.extend(bus.pull_up.as_ref().map(&of_pair));
        out.extend(
            bus.redundant_pull_ups
                .iter()
                .copied()
                .filter(|r| part_on_net(cx.board(), *r, net)),
        );
        let pulls = net_pulls(cx, net);
        out.extend(pulls.up.iter().chain(&pulls.switched).map(|p| p.part));
    }
    out
}

/// Resistors in parallel; `None` when one's value does not read
fn parallel(cx: &Ctx, resistors: &BTreeSet<PartId>) -> Option<f64> {
    let siemens: f64 = resistors
        .iter()
        .map(|r| ohms(cx, *r).value.map(|v| 1.0 / v))
        .sum::<Option<f64>>()?;
    Some(1.0 / siemens)
}

/// `424 ns`
fn nanoseconds(seconds: f64) -> String {
    format!("{:.0} ns", seconds * 1e9)
}

inventory::submit!(Registered(&I2c8));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};
    use crate::{Confidence, RunOptions};

    const CASE: &str = "i2c-8_weak_pull_ups";

    #[test]
    fn too_weak_at_400_khz() {
        // The project file sets 400k. /I2C1: 10 kΩ and 5 pins (50 pF), 424 ns. /I2C2: 2.2 kΩ and 5 pins, 93 ns.
        // /I2C3: 10 kΩ and 2 pins, 169 ns. /I2C4: 22 kΩ and 2 pins, 373 ns
        assert_eq!(
            fingerprints(&super::I2c8, CASE),
            [
                "I2C-8:net /SCL1|net /SDA1|part R1|part R2",
                "I2C-8:net /SCL4|net /SDA4|part R7|part R8"
            ]
        );
        let report = report_with(&super::I2c8, CASE, &with_project(CASE));
        for f in &report.findings {
            assert_eq!(f.confidence, Confidence::Estimate, "{}", f.message);
        }
        let message = &report.findings[0].message;
        assert!(
            message.contains("SCL rises in 424 ns at 50 pF") && message.contains("300 ns allowed"),
            "{message}"
        );
    }

    #[test]
    fn standard_mode_by_default() {
        assert!(fingerprints_with(&super::I2c8, CASE, &RunOptions::default()).is_empty());
    }
}
