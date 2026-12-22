//! `GND-5` Non-isolated part or structure spanning the isolation barrier

use super::designators;
use super::isolation::{Isolation, is_circuit_ground};
use crate::component::{field, quantity};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Gnd5;

static META: CheckMeta = CheckMeta {
    id: "GND-5",
    category: "GND",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_bleed_resistance",
            default: 1e6,
            unit: "ohm",
            doc: "a resistor across the barrier of at least this bleeds off static charge on purpose",
            choices: &[],
        },
        Param {
            name: "min_capacitor_voltage",
            default: 1000.0,
            unit: "V",
            doc: "a capacitor between the two grounds rated for at least this is there on purpose; GND-6 judges its rating",
            choices: &[],
        },
    ],
};

/// Two nets of a part on opposite sides of a barrier, each with its domain
type Span = [(NetId, NetId); 2];

impl Check for Gnd5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Resistors, capacitors, inductors, ferrites, fuses, ties, diodes and transistors with ends on two isolated
    /// domains ([`deliberate`] ones left out); a debug header of an MCU on one side with the ground of the other; and
    /// a mounting hole on two isolated grounds
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let isolation = Isolation::of(cx);
        let mut spans: BTreeMap<PartId, Span> = BTreeMap::new();
        for edge in &cx.conduction().edges {
            if isolation.is_barrier(edge.part) || cx.classes().get(edge.part).is_ic() {
                continue;
            }
            if let Some(span) = spanned(cx, &isolation, edge)
                && !deliberate(cx, edge)
            {
                spans.entry(edge.part).or_insert(span);
            }
        }
        let mut out: Vec<Finding> = spans
            .into_iter()
            .map(|(part, span)| {
                spanning(cx, &isolation, part, span)
                    .fix("keep the part on one side, on the ground and rail of that side; between the two grounds only a Y capacitor or a high-value bleed resistor")
                    .build()
            })
            .collect();
        for part in cx.view().fitted_components() {
            let class = cx.classes().get(part);
            if class.is_connector() {
                out.extend(debug_header(cx, &isolation, part));
            } else if class == PartClass::MountingHole {
                out.extend(hole(cx, &isolation, part));
            }
        }
        out
    }
}

/// The first two of `nets` that barriers keep apart
fn first_span(isolation: &Isolation, nets: &[NetId]) -> Option<Span> {
    let known: Vec<(NetId, NetId)> = nets
        .iter()
        .filter_map(|n| Some((*n, isolation.domain(*n)?)))
        .collect();
    known.iter().enumerate().find_map(|(i, one)| {
        let mut others = known[i + 1..].iter();
        let other = others.find(|o| isolation.apart(one.1, o.1))?;
        Some([*one, *other])
    })
}

/// The ends of a channel, a transistor's gate included, that are on two isolated domains. A transistor known by its
/// designator alone may be an optocoupler, and is left out.
fn spanned(cx: &Ctx, isolation: &Isolation, edge: &Edge) -> Option<Span> {
    let mut nets = vec![edge.a, edge.b];
    match edge.element {
        Element::Resistor(_)
        | Element::Capacitor(_)
        | Element::Inductor
        | Element::Ferrite
        | Element::Short
        | Element::Fuse
        | Element::Diode
        | Element::Zener
        | Element::Clamp => {}
        Element::Transistor { control } if !cx.classes().assumed(edge.part) => nets.extend(control),
        _ => return None,
    }
    first_span(isolation, &nets)
}

/// Whether a part belongs across the barrier: a bleed resistor (or one whose value does not read), a safety rated
/// capacitor, a capacitor between the two grounds unless it states a low voltage, and a capacitor or clamp to the
/// chassis
pub(super) fn deliberate(cx: &Ctx, edge: &Edge) -> bool {
    let grounds = [edge.a, edge.b].map(|n| cx.power().is_ground(n));
    let to_chassis = [edge.a, edge.b]
        .iter()
        .zip(grounds)
        .any(|(n, ground)| ground && !is_circuit_ground(cx, *n));
    match edge.element {
        Element::Resistor(ohms) => {
            ohms.is_none_or(|r| r >= cx.param(&META, "min_bleed_resistance"))
        }
        Element::Capacitor(_) => {
            let low = || {
                rated_voltage(cx, edge.part)
                    .is_some_and(|v| v < cx.param(&META, "min_capacitor_voltage"))
            };
            to_chassis || safety_rated(cx, edge.part) || grounds == [true, true] && !low()
        }
        Element::Diode | Element::Zener | Element::Clamp => to_chassis,
        _ => false,
    }
}

/// The voltage a capacitor states, in its value or its `Voltage` field
pub(super) fn rated_voltage(cx: &Ctx, part: PartId) -> Option<f64> {
    let in_value = cx.values().get(part).ratings.iter();
    in_value
        .filter(|r| r.unit == Unit::Volt)
        .map(|r| r.value)
        .max_by(f64::total_cmp)
        .or_else(|| quantity(&field(cx, part, "Voltage")?.text, Unit::Volt))
}

/// Whether a field of the part says it is a safety capacitor: `Y1`, `X1Y2`, `Y rated`, `class Y`, `safety`
pub(super) fn safety_rated(cx: &Ctx, part: PartId) -> bool {
    let fields = &cx.board().part(part).fields;
    fields.iter().any(|f| {
        let text = cx.view().field(part, &f.name).unwrap_or("").to_uppercase();
        let words: Vec<&str> = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let class = |w: &str| matches!(w, "Y1" | "Y2" | "X1Y1" | "X1Y2" | "X2Y2" | "SAFETY");
        words.iter().any(|w| class(w))
            || words.windows(2).any(|w| {
                matches!(
                    w,
                    ["Y", "RATED" | "CLASS" | "CAP" | "CAPACITOR"] | ["CLASS", "Y"]
                )
            })
    })
}

/// The finding on a part with two nets on opposite sides, its fix left to the caller
fn spanning<'c, 'a>(
    cx: &'c Ctx<'a>,
    isolation: &Isolation,
    part: PartId,
    [one, two]: Span,
) -> FindingBuilder<'c, 'a> {
    let b = cx.board();
    let class = cx.classes().fact(part);
    let name = &b.part(part).designator;
    let end = |(net, domain): (NetId, NetId)| {
        let (net, ground) = (&b.net(net).name, isolation.ground_name(cx, domain));
        if net == ground {
            net.clone()
        } else {
            format!("{net} (on the side of {ground})")
        }
    };
    let barriers = isolation.between(one.1, two.1);
    let bypassed = if barriers.is_empty() {
        "the isolation between the two sides".to_owned()
    } else {
        format!(
            "the isolation of {}",
            designators(cx, barriers.iter().copied())
        )
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets([one.0, two.0])
        .related_nets([one.1, two.1].map(|domain| isolation.ground(cx, domain)))
        .related_parts(barriers)
        .message(format!(
            "{} {name} is between {} and {}: it bypasses {bypassed}",
            class.value.describe(),
            end(one),
            end(two)
        ))
        .fact(
            format!("{name} class"),
            class.value.describe(),
            class.source.clone(),
        );
    let value = cx.values().get(part);
    if let (Some(v), Some(unit), Some(source)) = (value.value, value.unit, &value.source) {
        f = f
            .fact(format!("{name} value"), format_si(v, unit), source.clone())
            .input(format!("{name}.value"), v);
    }
    f
}

/// A connector with a line of an MCU, SoC or FPGA on one side of the barrier, whose ground pins are all on the other
fn debug_header(cx: &Ctx, isolation: &Isolation, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let nets: BTreeSet<NetId> = b
        .part(part)
        .pins
        .iter()
        .map(|p| b.pin(*p))
        .filter(|p| !is_shell_pin(p))
        .filter_map(|p| p.net)
        .collect();
    let (grounds, lines): (Vec<NetId>, Vec<NetId>) =
        nets.into_iter().partition(|n| cx.power().is_ground(*n));
    let grounds: Vec<(NetId, NetId)> = grounds
        .into_iter()
        .filter(|n| is_circuit_ground(cx, *n))
        .filter_map(|n| Some((n, isolation.domain(n)?)))
        .collect();
    let span = lines.into_iter().find_map(|line| {
        let mut voters = isolation.voters(line);
        if !voters.any(|p| cx.classes().get(p).is_programmable()) {
            return None;
        }
        let domain = isolation.domain(line)?;
        if grounds.iter().any(|(_, d)| *d == domain) {
            return None;
        }
        let other = grounds.iter().find(|(_, d)| isolation.apart(*d, domain))?;
        Some([(line, domain), *other])
    })?;
    Some(
        spanning(cx, isolation, part, span)
            .fix("a debug header for each side with the ground of that side, or an isolated debug probe")
            .build(),
    )
}

/// A mounting hole with pads on two isolated grounds
fn hole(cx: &Ctx, isolation: &Isolation, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let nets: Vec<NetId> = pins.iter().filter_map(|p| b.pin(*p).net).collect();
    let span = first_span(isolation, &nets)?;
    Some(
        spanning(cx, isolation, part, span)
            .fix("bond the hole to one ground or the chassis, the one GND-7 asks for")
            .build(),
    )
}

inventory::submit!(Registered(&Gnd5));

#[cfg(test)]
mod tests {
    #[test]
    fn parts_across_the_barrier() {
        // Not reported: R2 a 10 MΩ bleed, C2 a Y capacitor, C3 between the grounds without a rating, R3 and D2 on one
        // side, J2 with the ground of its MCU, the isolator U1 itself
        assert_eq!(
            crate::testing::fingerprints(&super::Gnd5, "gnd-5_parts_across_barrier"),
            [
                "GND-5:net +3V3|net /SDA_ISO|part R1",
                "GND-5:net +5V_ISO|net GND|part C1",
                "GND-5:net /SCL_ISO|net GND|part D1",
                "GND-5:net /SWDIO_ISO|net GND|part J1",
                "GND-5:net GND|net GND_ISO|part C4",
                "GND-5:net GND|net GND_ISO|part H1",
                "GND-5:net GND|net GND_ISO|part R4"
            ]
        );
    }
}
