//! `RATE-30` Film capacitor dV/dt rating below the circuit's slew

use crate::component::SAME_REL;
use crate::losses::assumed;
use crate::meta::*;
use crate::pas::pas_12::{Swing, snubbers, swing};
use crate::pas::pasdiel::signal_ends;
use crate::pas::paspower_circuit::order_code;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::passive::PassiveParam;
use erc_model::{PartId, Provenance, Unit};

pub struct Rate30;

static META: CheckMeta = CheckMeta {
    id: "RATE-30",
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
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &["PAS-12"],
    params: &[Param {
        name: "edge",
        default: 100.0,
        unit: "ns",
        doc: "how long a switched node takes from one end of its swing to the other; the default is slow for a MOSFET",
        choices: &[],
    }],
};

impl Check for Rate30 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The film capacitors that damp a switching node: the slope that the edge of the node puts across the capacitor,
    /// after the resistor of the snubber, against the slope that each order code is rated for at that voltage
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut seen: Vec<PartId> = Vec::new();
        snubbers(cx)
            .filter_map(|edge| {
                if seen.contains(&edge.part) {
                    return None;
                }
                seen.push(edge.part);
                judge(cx, edge)
            })
            .collect()
    }
}

/// The resistance in series with a snubber capacitor
struct Damping {
    /// The resistor; `None` for a capacitor right between the node and a supply or ground
    part: Option<PartId>,
    ohms: f64,
}

/// `None` when the circuit does not tell how much resistance is in series
fn damping(cx: &Ctx, capacitor: &Edge) -> Option<Damping> {
    for net in signal_ends(cx, capacitor) {
        let others: Vec<&Edge> = cx
            .conduction()
            .edges_at(net)
            .filter(|e| e.part != capacitor.part)
            .collect();
        if let [only] = others.as_slice()
            && let Element::Resistor(ohms) = only.element
        {
            return Some(Damping {
                part: Some(only.part),
                ohms: ohms?,
            });
        }
    }
    let direct = [capacitor.a, capacitor.b]
        .iter()
        .any(|n| cx.power().is_power_net(*n));
    direct.then_some(Damping {
        part: None,
        ohms: 0.0,
    })
}

/// The steepest slope across the capacitor, V/s, when the node moves by `volts` in `edge` seconds: a ramp behind an
/// RC low-pass, at the end of the ramp
fn slope(volts: f64, edge: f64, constant: f64) -> f64 {
    let ramp = volts / edge;
    if constant > 0.0 {
        ramp * -(-edge / constant).exp_m1()
    } else {
        ramp
    }
}

/// An order code that the slope is too steep for
struct Steep {
    /// `C1`, `C1 MKS4F021002B`
    label: String,
    /// Rated at the rated voltage, V/s
    rated: f64,
    source: Provenance,
    rated_volts: f64,
    volts_source: Provenance,
    /// What it stands at the swing of the node, V/s
    stands: f64,
}

fn steep(cx: &Ctx, part: PartId, slope: f64, swing: &Swing) -> Vec<Steep> {
    let Some(passive) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    let name = &cx.board().part(part).designator;
    passive
        .each(PassiveParam::Technology)
        .into_iter()
        .zip(passive.each(PassiveParam::DvDt))
        .zip(passive.each(PassiveParam::RatedVoltage))
        .filter_map(|((technology, rated), volts)| {
            technology?.technology().filter(|t| t.is_film_capacitor())?;
            let (rated, volts) = (rated?, volts?);
            let (v_per_s, rated_volts) = (rated.value().number()?, volts.value().number()?);
            // Vishay document 26033: at a lower pulse voltage the slope may be steeper in proportion
            let stands = v_per_s * (rated_volts / swing.volts).max(1.0);
            (slope > stands * (1.0 + SAME_REL)).then(|| Steep {
                label: order_code(cx, part, rated)
                    .map_or_else(|| name.clone(), |code| format!("{name} {code}")),
                rated: v_per_s,
                source: rated.fact.source.clone(),
                rated_volts,
                volts_source: volts.fact.source.clone(),
                stands,
            })
        })
        .collect()
}

fn judge(cx: &Ctx, capacitor: &Edge) -> Option<Finding> {
    let Element::Capacitor(Some(farads)) = capacitor.element else {
        return None;
    };
    let swing = swing(cx, capacitor).filter(|s| s.volts > 0.0)?;
    let damping = damping(cx, capacitor)?;
    let nanoseconds = cx.param(&META, "edge");
    let constant = damping.ohms * farads;
    let slope = slope(swing.volts, nanoseconds * 1e-9, constant);
    let steep = steep(cx, capacitor.part, slope, &swing);
    if steep.is_empty() {
        return None;
    }
    let b = cx.board();
    let name = &b.part(capacitor.part).designator;
    let rail = &b.net(swing.rail).name;
    let behind = match damping.part {
        Some(resistor) => format!(
            " through {} of {}",
            b.part(resistor).designator,
            format_si(damping.ohms, Unit::Ohm)
        ),
        None => String::new(),
    };
    let stands: Vec<String> = steep
        .iter()
        .map(|s| format!("{} stands {} at that voltage", s.label, per_us(s.stands)))
        .collect();
    let mut f = cx
        .finding(&META)
        .part(capacitor.part)
        .related_nets([swing.rail])
        .related_parts(damping.part)
        .message(format!(
            "{name} damps a node that switches the {} of {rail} and sees at least {}{behind}: {}",
            format_si(swing.volts, Unit::Volt),
            per_us(slope),
            stands.join("; ")
        ))
        .fact(
            format!("{rail} voltage"),
            format_si(swing.volts, Unit::Volt),
            swing.source.clone(),
        )
        .fact(
            "switching edge",
            format!("{nanoseconds} ns"),
            assumed(cx, &META, "edge"),
        )
        .input("swing", swing.volts)
        .input("edge", nanoseconds)
        .input("time constant", constant);
    for s in steep {
        f = f
            .fact(
                format!("{} rated dV/dt", s.label),
                per_us(s.rated),
                s.source,
            )
            .fact(
                format!("{} rated voltage", s.label),
                format_si(s.rated_volts, Unit::Volt),
                s.volts_source,
            )
            .input(format!("{} dv_dt", s.label), s.rated)
            .input(format!("{} rated_voltage", s.label), s.rated_volts);
    }
    Some(
        f.fix("a pulse-rated polypropylene film or a C0G (NP0) ceramic capacitor, or more resistance in series")
            .build(),
    )
}

/// `35 V/µs`
fn per_us(slope: f64) -> String {
    format!("{:.0} V/µs", slope * 1e-6)
}

inventory::submit!(Registered(&Rate30));

#[cfg(test)]
mod tests {
    use super::{Rate30, slope};
    use crate::testing::fingerprints;

    #[test]
    fn snubber_capacitors() {
        // C1: 10 nF behind 10 Ω at 48 V, 303 V/µs on 182 V/µs. Right or not judged: C2 (behind 100 Ω), C3 (a 630 V
        // part), C4 (a ceramic), C5 (no order code)
        let found = fingerprints(&Rate30, "rate-30_film_slew");
        assert_eq!(found, ["RATE-30:part C1"], "{found:?}");
    }

    #[test]
    fn slopes() {
        let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-3, "{a} is not {b}");
        near(slope(48.0, 100e-9, 0.0), 4.8e8);
        near(slope(48.0, 100e-9, 100e-9), 3.034e8);
        near(slope(48.0, 100e-9, 1e-6), 4.568e7);
    }
}
