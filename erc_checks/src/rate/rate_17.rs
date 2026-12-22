//! `RATE-17` Electrolytic or tantalum without voltage derating, or tantalum on a low-impedance rail without surge
//! limiting

use super::diode_source::same_rail;
use super::rate_1::Rate1;
use super::rate_17_capacitors::{
    Known, RatedVoltage, Technology, listed_for_rate_1, rated_voltage, reported, technology, volts,
};
use crate::component;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::feed::SourceKind;
use erc_analysis::graph::part_nets;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Rate17;

static META: CheckMeta = CheckMeta {
    id: "RATE-17",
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
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rate17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted tantalum, aluminium electrolytic or polymer capacitor: the rating in its `Voltage` field or value
    /// against the working voltage times the derating factor of its technology, and a solid tantalum one straight on
    /// power from outside the board. `RATE-1` judges the ratings that the parts snapshot has, and a capacitor it
    /// reports is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let already = reported(cx, &Rate1);
        component::fitted_sorted(cx)
            .into_iter()
            .filter(|p| cx.classes().get(*p).is_capacitor() && !already.contains(p))
            .filter_map(|p| judge(cx, p, &technology(cx, p)?))
            .collect()
    }
}

/// A rating without the margin its technology needs
struct Short {
    line: String,
    rated: RatedVoltage,
    working: component::Working,
    key: &'static str,
    factor: f64,
}

fn judge(cx: &Ctx, part: PartId, known: &Known) -> Option<Finding> {
    let short = underrated(cx, part, known.technology);
    let source = (known.technology == Technology::Tantalum)
        .then(|| strong_source(cx, part))
        .flatten();
    if short.is_none() && source.is_none() {
        return None;
    }
    let b = cx.board();
    let reference = &b.part(part).designator;
    let mut lines = Vec::new();
    let mut fixes = Vec::new();
    let mut f = cx
        .finding(&META)
        .part(part)
        .fact("technology", known.technology.name(), known.source.clone())
        .input(format!("{reference}.technology"), known.technology.name());
    if let Some(short) = short {
        lines.push(short.line);
        fixes.push("a higher voltage rating");
        f = f
            .related_nets(short.working.nets.iter().copied())
            .fact(
                &short.rated.name,
                volts(short.rated.volts),
                short.rated.source,
            )
            .fact(
                "working voltage",
                volts(short.working.volts),
                short.working.source,
            )
            .fact(
                format!("derating.{}", short.key),
                short.factor,
                cx.derating().source(short.key),
            )
            .input(
                format!("{reference}.{}", short.rated.name),
                short.rated.volts,
            )
            .input(format!("derating.{}", short.key), short.factor);
        for (name, value) in &short.working.inputs {
            f = f.input(name, value);
        }
    }
    if let Some((net, parts)) = source {
        let from = designators(cx, parts.iter().copied());
        lines.push(format!(
            "it sits on {}, which {from} supplies, with nothing in between that limits the surge current",
            b.net(net).name
        ));
        fixes.push("a series resistor or a soft-start MOSFET in front of it, or a ceramic or polymer capacitor");
        f = f
            .related_nets([net])
            .related_parts(parts)
            .fact(
                "power source",
                &from,
                Provenance::Derived {
                    rule: "a battery or connector is the only source of the rail".to_owned(),
                },
            )
            .input(format!("net {} source", b.net(net).name), &from);
    }
    Some(
        f.message(format!(
            "{reference} ({}): {}",
            known.technology.name(),
            lines.join("; ")
        ))
        .fix(fixes.join(", and "))
        .build(),
    )
}

/// The rating the part's own fields state, when it is below the derating factor times the working voltage; `None`
/// also when `RATE-1` judges the part, or a `Vreq_min` field states the rating it needs
fn underrated(cx: &Ctx, part: PartId, technology: Technology) -> Option<Short> {
    if listed_for_rate_1(cx, part) || component::field(cx, part, "Vreq_min").is_some() {
        return None;
    }
    let key = technology.derating_key()?;
    let factor = cx
        .derating()
        .get(key)
        .expect("every technology's key is a derating key");
    let rated = rated_voltage(cx, part)?;
    let working = component::working_voltage(cx, part)?;
    let line = component::margin(
        rated.volts,
        working.volts,
        factor,
        Unit::Volt,
        &format!("working ({})", working.how),
    )?;
    Some(Short {
        line,
        rated,
        working,
        key,
        factor,
    })
}

/// The rail of a capacitor to ground whose only sources are batteries and connectors, joined to it by parts that drop
/// nothing (fuses, ferrites, net ties, 0 Ω), and those sources
fn strong_source(cx: &Ctx, part: PartId) -> Option<(NetId, BTreeSet<PartId>)> {
    let nets = part_nets(cx.board(), part);
    let (grounds, rails): (Vec<NetId>, Vec<NetId>) =
        nets.into_iter().partition(|n| cx.power().is_ground(*n));
    let ([_], [rail]) = (&grounds[..], &rails[..]) else {
        return None;
    };
    if !cx.power().is_rail(*rail) {
        return None;
    }
    let sources: Vec<_> = same_rail(cx, *rail)
        .into_iter()
        .flat_map(|n| cx.feeds().sources_on(n))
        .collect();
    let outside = |kind| matches!(kind, SourceKind::Connector | SourceKind::Battery);
    let supplied = !sources.is_empty() && sources.iter().all(|s| outside(s.kind));
    supplied.then(|| (*rail, sources.iter().map(|s| s.part).collect()))
}

inventory::submit!(Registered(&Rate17));

#[cfg(test)]
mod tests {
    use super::Rate17;
    use crate::testing::{fingerprints, fingerprints_with, with_lock};

    const SCH: &str = "rate-17_tantalum_and_electrolytic";

    #[test]
    fn without_a_snapshot() {
        // C1 a 16 V tantalum on +12V; C3 a 25 V electrolytic on +24V; C5 a 25 V tantalum on the connector's +9V_IN;
        // C9 a 6.3 V tantalum on +5V. Right: C2 (25 V on +12V), C4 (35 V on +24V), C6 (behind 10 Ohm), C7 (25 V
        // polymer), C8 (a ceramic one)
        let found = fingerprints(&Rate17, SCH);
        assert_eq!(
            found,
            [
                "RATE-17:part C1",
                "RATE-17:part C3",
                "RATE-17:part C5",
                "RATE-17:part C9"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn one_finding_per_capacitor() {
        // RATE-1 reports C9 from the snapshot
        let found = fingerprints_with(&Rate17, SCH, &with_lock(SCH));
        assert_eq!(
            found,
            ["RATE-17:part C1", "RATE-17:part C3", "RATE-17:part C5"],
            "{found:?}"
        );
    }
}
