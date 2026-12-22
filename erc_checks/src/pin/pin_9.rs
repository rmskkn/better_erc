//! `PIN-9` TVS clamping voltage above the absolute maximum of what it protects

use super::pin_8_standoff::{inputs, placed};
use super::power_input::power_inputs;
use crate::component::{SAME_REL, fitted_sorted};
use crate::meta::*;
use crate::rate::rate_11_supply::{database, own_ground, part_number, pin_limits};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, Level, PartEntry};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pin9;

static META: CheckMeta = CheckMeta {
    id: "PIN-9",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "pulse_min",
            default: 1e-4,
            unit: "s",
            doc: "the shortest pulse whose clamping voltage is compared: the capacitors of the rail take up much of a shorter one (8/20 µs)",
            choices: &[],
        },
        Param {
            name: "diode_drop",
            default: 1.0,
            unit: "V",
            doc: "the most a diode between the TVS and the part takes off the clamping voltage",
            choices: &[],
        },
    ],
};

/// The most parts a message names beside the one with the lowest limit
const NAMED_MAX: usize = 4;

impl Check for Pin9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted TVS from a power input (or a rail it reaches) to ground, with its figures in the part database:
    /// its clamping voltage against the lowest absolute maximum of the pins it protects. A TVS on a signal is not
    /// looked at.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut inputs: BTreeSet<NetId> = inputs(cx).into_keys().collect();
        // Also those a transistor joins to a rail of the board
        inputs.extend(power_inputs(cx).iter().map(|input| input.port.net));
        let mut out = Vec::new();
        for part in fitted_sorted(cx) {
            let Some(tvs) = cx.part_data().get(part).and_then(Tvs::of) else {
                continue;
            };
            let Some(at) = placed(cx, part).filter(|at| inputs.contains(&at.rail)) else {
                continue;
            };
            // Absolute maximums are of positive supplies
            if cx.power_tree().volts(at.rail).is_some_and(|v| v < 0.0) {
                continue;
            }
            let protected = protected(cx, part, at.rail);
            let Some(lowest) = protected.first() else {
                continue;
            };
            let stays_off = tvs.standoff.volts >= lowest.at_tvs() * (1.0 - SAME_REL);
            let rated_pulse = tvs.pulse.is_some_and(|p| p >= cx.param(&META, "pulse_min"));
            let clamps_above = rated_pulse && tvs.clamp.volts > lowest.at_tvs() * (1.0 + SAME_REL);
            if stays_off || clamps_above {
                out.push(finding(cx, part, at.rail, &tvs, &protected, stays_off));
            }
        }
        out
    }
}

/// A figure with where it was read
struct Stated {
    volts: f64,
    doc: String,
}

/// What the part database says of a TVS
struct Tvs {
    standoff: Stated,
    clamp: Stated,
    /// The pulse current the clamping voltage is given at, amperes
    current: f64,
    /// The time the pulse takes to fall to half, seconds
    pulse: Option<f64>,
    source: Provenance,
}

impl Tvs {
    /// `None` without a standoff voltage, a clamping voltage and the current it is given at
    fn of(entry: &PartEntry) -> Option<Tvs> {
        let figure = |key: &str| entry.data.figures.get(key);
        let stated = |f: &Figure| {
            Some(Stated {
                volts: f.max?,
                doc: f.doc.clone(),
            })
        };
        Some(Tvs {
            standoff: stated(figure("standoff")?)?,
            clamp: stated(figure("clamp_voltage")?)?,
            current: figure("clamp_current")?.max?,
            pulse: figure("clamp_pulse").and_then(|f| f.max),
            source: database(entry),
        })
    }
}

/// A pin behind a TVS
struct Protected {
    pin: PinId,
    part: PartId,
    /// Its absolute maximum, volts
    volts: f64,
    doc: String,
    source: Provenance,
    /// What diodes on the way take off, volts
    drop: f64,
}

impl Protected {
    /// The voltage at the TVS that puts the pin at its absolute maximum
    fn at_tvs(&self) -> f64 {
        self.volts + self.drop
    }
}

/// The pins the voltage at a TVS reaches, with an absolute maximum of their own, the lowest first. The voltage goes
/// on through fuses, ferrites, filter inductors, 0 Ω resistors and diodes. A resistor limits the current of the
/// pulse, and a transistor or switch may cut it off, so neither is passed.
fn protected(cx: &Ctx, tvs: PartId, rail: NetId) -> Vec<Protected> {
    let b = cx.board();
    let nodes = &cx.power().switching_nodes;
    let passes = |l: &Link| match l.kind {
        LinkKind::Ferrite
        | LinkKind::Fuse
        | LinkKind::NetTie
        | LinkKind::Internal
        | LinkKind::Diode => true,
        LinkKind::Inductor => !nodes.contains(&l.a) && !nodes.contains(&l.b),
        LinkKind::Resistor => l.ohms == Some(0.0),
        LinkKind::Jumper | LinkKind::Switch | LinkKind::Transistor => false,
    };
    let reached: BTreeMap<NetId, Vec<PartId>> = cx.feeds().reach([rail], &passes);
    let diode_drop = cx.param(&META, "diode_drop");
    let mut out = Vec::new();
    for (net, way) in &reached {
        let diodes = way
            .iter()
            .filter(|p| matches!(cx.classes().get(**p), PartClass::Diode { .. }))
            .count();
        for pin in net_pins(b, *net) {
            let part = b.pin(pin).part;
            // A pin rated against a supply that rises with the rail follows it
            let follows = cx.pins().get(pin).is_some_and(|p| {
                let relative = p
                    .abs_max
                    .as_ref()
                    .is_some_and(|l| !matches!(l.value, Level::Volts(_)));
                relative
                    && p.supply
                        .as_ref()
                        .is_none_or(|s| reached.contains_key(&s.value))
            });
            let on_ground = own_ground(cx, part).is_some_and(|(_, rail)| rail.is_none());
            if part == tvs || follows || !on_ground {
                continue;
            }
            if let Some(limit) = pin_limits(cx, pin).abs_max {
                out.push(Protected {
                    pin,
                    part,
                    volts: limit.volts,
                    doc: limit.doc,
                    source: limit.source,
                    drop: diodes as f64 * diode_drop,
                });
            }
        }
    }
    out.sort_by(|a, b| a.at_tvs().total_cmp(&b.at_tvs()));
    out
}

/// The finding on a TVS whose clamping voltage is above the limit of the first of `protected`, or that does not even
/// conduct below it (`stays_off`)
fn finding(
    cx: &Ctx,
    part: PartId,
    rail: NetId,
    tvs: &Tvs,
    protected: &[Protected],
    stays_off: bool,
) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let lowest = &protected[0];
    let reference = &b.part(part).designator;
    let rail_name = &b.net(rail).name;
    let pin = b.pin(lowest.pin);
    let clamped = format!(
        "{} at its pulse current of {}",
        volts(tvs.clamp.volts),
        format_si(tvs.current, Unit::Ampere)
    );
    let limit = format!(
        "the absolute maximum of {} at {} {}",
        volts(lowest.volts),
        b.part(lowest.part).designator,
        pin.name
    );
    let head = format!("{reference} ({}) on {rail_name}", part_number(cx, part));
    let what = if stays_off {
        format!(
            "{head} stays off up to {}, not below {limit}: it protects the part at no current (it clamps to {clamped})",
            volts(tvs.standoff.volts)
        )
    } else {
        format!(
            "{head} clamps to {clamped}, above {limit}: it protects the part against smaller pulses only"
        )
    };
    // Every other part the TVS lets exceed its limit in the same way
    let beyond = |p: &&Protected| {
        if stays_off {
            tvs.standoff.volts >= p.at_tvs() * (1.0 - SAME_REL)
        } else {
            tvs.clamp.volts > p.at_tvs() * (1.0 + SAME_REL)
        }
    };
    let others: BTreeSet<PartId> = protected
        .iter()
        .filter(beyond)
        .map(|p| p.part)
        .filter(|p| *p != lowest.part)
        .collect();
    let also = match others.len() {
        0 => String::new(),
        1..=NAMED_MAX => format!("; the same holds for {}", designators(cx, others)),
        n => format!("; the same holds for {n} more parts"),
    };
    cx.finding(&META)
        .part(part)
        .net(rail)
        .related_pins(protected.iter().filter(beyond).map(|p| p.pin))
        .message(format!("{what}{also}"))
        .fact(
            "standoff voltage",
            format!("{} ({})", volts(tvs.standoff.volts), tvs.standoff.doc),
            tvs.source.clone(),
        )
        .fact(
            "clamping voltage",
            format!("{clamped} ({})", tvs.clamp.doc),
            tvs.source.clone(),
        )
        .fact(
            format!("{} absolute maximum", b.pin_name(lowest.pin)),
            format!("{} ({})", volts(lowest.volts), lowest.doc),
            lowest.source.clone(),
        )
        .input(format!("{reference}.standoff"), tvs.standoff.volts)
        .input(format!("{reference}.clamp_voltage"), tvs.clamp.volts)
        .input(format!("{reference}.clamp_current"), tvs.current)
        .input(
            format!("{}.abs_max", b.pin_name(lowest.pin)),
            lowest.volts,
        )
        .fix("a TVS that clamps lower (one with more power has a flatter clamp), a part with a higher input rating, a resistor in series, or an overvoltage switch in front of the part")
        .build()
}

inventory::submit!(Registered(&Pin9));

#[cfg(test)]
mod tests {
    use super::Pin9;
    use crate::testing::{fingerprints, report_with};
    use crate::{RunOptions, Severity};

    const SCH: &str = "pin-9_tvs_clamp";

    #[test]
    fn clamps_above_what_they_protect() {
        // D1 through the fuse at 45.4 V; D2 with a 22 V standoff in front of a 6 V part. Right or not judged: D3
        // (rated at 8/20 µs only), D4 (58.1 V in front of 65 V), D5 (a series resistor)
        let found = fingerprints(&Pin9, SCH);
        assert_eq!(
            found,
            ["PIN-9:net +24V_IN|part D1", "PIN-9:net +5V_IN|part D2"],
            "{found:?}"
        );
    }

    #[test]
    fn the_message_names_the_current() {
        let report = report_with(&Pin9, SCH, &RunOptions::default());
        for (part, current) in [("part D1", "4.4 A"), ("part D2", "5.6 A")] {
            let f = report
                .findings
                .iter()
                .find(|f| f.fingerprint.ends_with(part))
                .unwrap();
            assert_eq!(f.severity, Severity::Warning);
            assert!(f.message.contains(current), "{}", f.message);
        }
    }
}
