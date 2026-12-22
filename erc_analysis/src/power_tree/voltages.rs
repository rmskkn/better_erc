//! What states a rail's voltage by itself: the project, a module's internals, its regulator, its name.

use super::{Converter, ConverterKind, Sources, Span, VoltageBy, Voltages};
use crate::divider::{Divider, Element, Leg, Resistor};
use crate::fixed_output::fixed_output;
use crate::graph::net_pins;
use crate::pins::PinUse;
use crate::power::ground_pin_word;
use crate::value::value_text;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::{Fact, NetId, PartId, Provenance, Rank, RoleKind};
use erc_parts::mpn::mpns;
use std::collections::BTreeSet;

/// An output read from the digits of a part number: under the part database's figure, which has limits
const BY_PART_NUMBER: Rank = Rank(Rank::DATASHEET.0 - 10);
/// An output computed from a divider and the reference: over the net's name
const BY_DIVIDER: Rank = Rank(Rank::DATASHEET.0 - 20);

impl Span {
    /// One voltage without limits
    fn exact(volts: f64) -> Span {
        Span {
            min: volts,
            nominal: volts,
            max: volts,
        }
    }

    /// A figure's limits; a limit it does not state is its nominal value
    fn of(figure: &Figure) -> Option<Span> {
        let middle = || Some((figure.min? + figure.max?) / 2.0);
        let nominal = figure.typ.or_else(middle)?;
        Some(Span {
            min: figure.min.unwrap_or(nominal),
            nominal,
            max: figure.max.unwrap_or(nominal),
        })
    }
}

pub(super) fn stated(src: Sources, converters: &[Converter]) -> Voltages {
    let mut out = Voltages::new();
    declared(src, &mut out);
    module_outputs(src, &mut out);
    for c in converters {
        if matches!(c.kind, ConverterKind::Charger | ConverterKind::LoadSwitch) {
            continue;
        }
        let alone = converters.iter().filter(|o| o.part == c.part).count() == 1;
        if alone && let Some(rail) = c.output {
            fixed(src, c.part, rail, &mut out);
        }
        if let Some((rail, fact)) = divided(src, c) {
            state(&mut out, rail, fact);
        }
    }
    out
}

/// Adds a statement; the same one twice counts once
pub(super) fn state(out: &mut Voltages, net: NetId, fact: Fact<(Span, VoltageBy)>) {
    let facts = &mut out.entry(net).or_default().0;
    if !facts.contains(&fact) {
        facts.push(fact);
    }
}

/// What the project file and the net names say. Of a range with no nominal value the name's voltage is the nominal
/// when it lies inside, else the middle.
fn declared(src: Sources, out: &mut Voltages) {
    for (net, rail) in &src.power.rails {
        let by_name = |f: &&Fact<f64>| matches!(f.source, Provenance::Derived { .. });
        let name = rail.voltage.iter().find(by_name);
        let project = rail.voltage.iter().find(|f| !by_name(f));
        if let Some(range) = &rail.range {
            let (min, max) = range.value;
            let nominal = project
                .or(name)
                .map(|f| f.value)
                .filter(|v| (min..=max).contains(v))
                .unwrap_or((min + max) / 2.0);
            let span = Span { min, nominal, max };
            state(out, *net, range.clone().map(|_| (span, VoltageBy::Project)));
        } else if let Some(f) = project {
            let fact = f.clone().map(|v| (Span::exact(v), VoltageBy::Project));
            state(out, *net, fact);
        }
        if let Some(f) = name {
            let fact = f.clone().map(|v| (Span::exact(v), VoltageBy::Name));
            state(out, *net, fact);
        }
    }
}

/// The outputs of the regulators inside modules (CFG-11), as their internals state them
fn module_outputs(src: Sources, out: &mut Voltages) {
    let b = src.view.board;
    for (pin, roles) in &b.internals.roles {
        let part = b.pin(*pin).part;
        let Some(role) = roles.resolve() else {
            continue;
        };
        if role.value.kind == RoleKind::RegulatorOut
            && src.view.fitted(part)
            && let Some(net) = src.live_net(*pin)
            && let Some(volts) = role.value.volts
        {
            let value = (Span::exact(volts), VoltageBy::FixedOutput(part));
            // Once for a module with several pins on the rail
            let known = out
                .get(&net)
                .is_some_and(|f| f.iter().any(|f| f.value == value));
            if !known {
                state(out, net, role.clone().map(|_| value));
            }
        }
    }
}

/// The output a regulator is made for, by the part database and by its part number, unless something around it sets
/// another
fn fixed(src: Sources, part: PartId, rail: NetId, out: &mut Voltages) {
    if !set_inside(src, part, rail) {
        return;
    }
    let by = VoltageBy::FixedOutput(part);
    if let Some(entry) = src.data.get(&part)
        && let Some(figure) = entry.data.figures.get("vout")
        && let Some(span) = Span::of(figure)
    {
        let fact = Fact::new((span, by), database(entry)).with_note(&figure.doc);
        state(out, rail, fact);
    }
    if let Some((volts, text, source)) = numbered(src, part) {
        let fact = Fact::new((Span::exact(volts), by), source)
            .with_rank(BY_PART_NUMBER)
            .with_note(format!("the output in the part number {text}"));
        state(out, rail, fact);
    }
}

/// Whether the part alone sets its output: its ground pins sit on grounds, and its feedback pin on the output, a
/// ground or nothing
fn set_inside(src: Sources, part: PartId, rail: NetId) -> bool {
    let grounds = ground_nets(src, part);
    let feedback = src.used(part, |u| u == PinUse::Feedback);
    !grounds.is_empty()
        && grounds.iter().all(|n| src.power.is_ground(*n))
        && feedback
            .into_iter()
            .filter_map(|p| src.live_net(p))
            .all(|n| src.joined(n, rail))
}

fn ground_nets(src: Sources, part: PartId) -> BTreeSet<NetId> {
    src.used(part, |u| u == PinUse::Ground)
        .into_iter()
        .filter_map(|p| src.net(p))
        .collect()
}

fn database(entry: &PartEntry) -> Provenance {
    Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    }
}

/// The output voltage all of a part's MPNs state, with the first one and its source; without an MPN the Value field's
fn numbered(src: Sources, part: PartId) -> Option<(f64, String, Provenance)> {
    let mpns = mpns(src.view, part);
    let Some(&(field, first)) = mpns.first() else {
        let value = value_text(src.view, part)?.fact;
        let volts = fixed_output(&value.value)?;
        return Some((volts, value.value.clone(), value.source.clone()));
    };
    let volts = fixed_output(first)?;
    let same = |mpn: &str| fixed_output(mpn).is_some_and(|v| (v - volts).abs() < 1e-9);
    if !mpns.iter().all(|(_, mpn)| same(mpn)) {
        return None;
    }
    let source = src.view.field_fact(part, field)?.source.clone();
    Some((volts, first.to_owned(), source))
}

/// The voltage a feedback divider sets on the net its top end is on, which is what the regulator holds: the output
/// when a link without a drop joins the two, else that net itself (behind a sense resistor)
fn divided(src: Sources, c: &Converter) -> Option<(NetId, Fact<(Span, VoltageBy)>)> {
    let b = src.view.board;
    let tap = src.live_net(c.feedback?)?;
    let entry = src.data.get(&c.part)?;
    let figure = entry.data.figures.get("vfb")?;
    let reference = Span::of(figure)?;
    let d = Divider::at(src.view, src.classes, src.values, src.power, tap)?;
    let rail = c
        .output
        .filter(|o| src.joined(*o, d.top.end))
        .unwrap_or(d.top.end);
    if c.inputs.contains(&rail) || !d.branches.iter().all(|l| carries_nothing(src, l)) {
        return None;
    }
    let (across, rest, sign) = reference_leg(src, c, &d)?;
    let volts = |v: f64, rest_side: f64, across_side: f64| {
        v * (1.0 + leg_ohms(src, rest, rest_side) / leg_ohms(src, across, across_side))
    };
    let (low, high) = (
        volts(reference.min, -1.0, 1.0),
        volts(reference.max, 1.0, -1.0),
    );
    let nominal = sign * volts(reference.nominal, 0.0, 0.0);
    let span = if sign < 0.0 {
        Span {
            min: -high,
            nominal,
            max: -low,
        }
    } else {
        Span {
            min: low,
            nominal,
            max: high,
        }
    };
    let resistors: Vec<&str> = d
        .parts()
        .into_iter()
        .map(|p| b.part(p).designator.as_str())
        .collect();
    let rule = format!(
        "the reference of {} ({}) through its divider {}",
        b.part(c.part).designator,
        database(entry),
        resistors.join(", ")
    );
    let fact = Fact::new(
        (span, VoltageBy::Divider(c.part)),
        Provenance::Derived { rule },
    )
    .with_rank(BY_DIVIDER)
    .with_note(&figure.doc);
    Some((rail, fact))
}

/// The leg of a feedback divider the reference stands across, the other leg, and the sign of the output. With the
/// part's ground on a ground it is the bottom leg; a regulator whose ground is the rail it makes counts from that
/// negative rail; a three-terminal regulator without a ground pin holds its reference between output and feedback.
fn reference_leg<'d>(
    src: Sources,
    c: &Converter,
    d: &'d Divider,
) -> Option<(&'d Leg, &'d Leg, f64)> {
    let grounds = ground_nets(src, c.part);
    if !grounds.is_empty() && grounds.iter().all(|n| src.power.is_ground(*n)) {
        return Some((&d.bottom, &d.top, 1.0));
    }
    if grounds.len() == 1 && grounds.contains(&d.top.end) {
        return Some((&d.top, &d.bottom, -1.0));
    }
    let b = src.view.board;
    let floating = c.kind == ConverterKind::Linear
        && b.part(c.part).pins.iter().map(|p| b.pin(*p)).all(|p| {
            p.net == Some(d.tap) || p.name.split('/').all(|n| ground_pin_word(n).is_none())
        });
    floating.then_some((&d.top, &d.bottom, 1.0))
}

/// Whether a branch off the tap ends on capacitors alone, so no direct current moves the tap
fn carries_nothing(src: Sources, leg: &Leg) -> bool {
    let b = src.view.board;
    net_pins(b, leg.end).map(|p| b.pin(p).part).all(|part| {
        !src.view.fitted(part)
            || src.classes.get(part).is_capacitor()
            || leg.resistors().any(|r| r.part == part)
    })
}

/// A leg's resistance with every resistor at its nominal value (`side` 0) or at an end of its tolerance (1, -1)
fn leg_ohms(src: Sources, leg: &Leg, side: f64) -> f64 {
    leg.elements
        .iter()
        .map(|e| {
            let at_side = |r: &Resistor| Resistor {
                part: r.part,
                ohms: r.ohms * (1.0 + side * tolerance(src, r.part)),
            };
            Element {
                resistors: e.resistors.iter().map(at_side).collect(),
            }
            .ohms()
        })
        .sum()
}

/// A resistor's tolerance as a fraction, from its value (`10k 1%`) or its `Tolerance` field; 0 when neither states
/// one, so the limits are then the reference's alone
fn tolerance(src: Sources, part: PartId) -> f64 {
    let field = || {
        let text = src.view.field(part, "Tolerance")?.trim();
        let number = text.strip_suffix('%')?.trim();
        number
            .trim_start_matches(['±', '+', '/', '-', ' '])
            .parse::<f64>()
            .ok()
    };
    src.values
        .get(part)
        .tolerance
        .or_else(field)
        .map(|percent| percent / 100.0)
        .filter(|t| (0.0..1.0).contains(t))
        .unwrap_or(0.0)
}
