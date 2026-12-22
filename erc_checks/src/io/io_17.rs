//! `IO-17` Pull value too weak for the leakage on the net, or too strong for the driver

use super::net_pulls;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::pull::Pull;
use erc_analysis::value::format_si;
use erc_model::part_data::Level;
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Io17;

static META: CheckMeta = CheckMeta {
    id: "IO-17",
    category: "IO",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinThresholds,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// The low level the part data gives a pin's `sink_current` at, volts
const LOW_VOLTS: f64 = 0.4;

/// The pulls of a net to one side, taken together
struct Pulled {
    parts: Vec<PartId>,
    /// All of them in parallel
    ohms: f64,
    /// The rail or ground they lead to; one of them where there are several of one voltage
    to: NetId,
    volts: f64,
    source: Option<Provenance>,
}

/// An input that the leakage may keep from its level
struct Missed {
    pin: PinId,
    /// The threshold in volts at the pin's supply
    threshold: Fact<f64>,
}

/// The pulls taken together; `None` without any, when a value or voltage is not known, or for pulls to rails of
/// different voltages
fn together(cx: &Ctx, pulls: &[Pull]) -> Option<Pulled> {
    let first = pulls.first()?;
    let mut siemens = 0.0;
    let mut parts = Vec::new();
    let volts = |net: NetId| {
        if cx.power().is_ground(net) {
            Some(0.0)
        } else {
            cx.power_tree().volts(net)
        }
    };
    let level = volts(first.to)?;
    for pull in pulls {
        let ohms = pull.ohms(cx.classes(), cx.values())?;
        if ohms <= 0.0 || (volts(pull.to)? - level).abs() > 1e-6 {
            return None;
        }
        siemens += 1.0 / ohms;
        parts.extend(pull.parts());
    }
    Some(Pulled {
        parts,
        ohms: 1.0 / siemens,
        to: first.to,
        volts: level,
        source: cx.power_tree().voltage(first.to).map(|v| v.source.clone()),
    })
}

/// The pull-ups against what the outputs on the net can sink at a valid low. An open-drain pin's only high is the
/// pull-up; a port may never drive at all, so ports are left out.
fn too_strong(cx: &Ctx, net: NetId, up: &Pulled) -> Option<Finding> {
    let b = cx.board();
    let amps = (up.volts - LOW_VOLTS) / up.ohms;
    let weak: Vec<(PinId, &Fact<f64>)> = net_pins(b, net)
        .filter(|p| cx.fitted(b.pin(*p).part))
        .filter_map(|p| {
            let pin = cx.pins().get(p)?;
            let drive = pin.drive.as_ref()?.value;
            let sink = pin.sink_current.as_ref()?;
            // Above the absolute maximum it is LOGIC-6's
            let beyond = pin.current_max.as_ref().is_some_and(|max| amps > max.value);
            let drives = matches!(drive, Drive::OpenDrain | Drive::PushPull | Drive::Tristate);
            (drives && !beyond && amps > sink.value).then_some((p, sink))
        })
        .collect();
    if weak.is_empty() {
        return None;
    }
    let pins: Vec<PinId> = weak.iter().map(|(p, _)| *p).collect();
    let limit = weak
        .iter()
        .map(|(_, sink)| sink.value)
        .fold(f64::INFINITY, f64::min);
    let mut f = cx
        .finding(&META)
        .net(net)
        .pins(pins.iter().copied())
        .parts(up.parts.iter().copied())
        .related_nets([up.to])
        .message(format!(
            "{} ({}) from {} to {} needs {} sunk for a low, and {} is good for {} at {}: its low level may be too high",
            designators(cx, up.parts.iter().copied()),
            format_si(up.ohms, Unit::Ohm),
            b.net(net).name,
            b.net(up.to).name,
            format_si(amps, Unit::Ampere),
            pin_list(cx, &pins),
            format_si(limit, Unit::Ampere),
            format_si(LOW_VOLTS, Unit::Volt),
        ))
        .input("ohms", up.ohms)
        .input("volts", up.volts)
        .fix("a larger pull-up: the rail voltage less the low level, divided by the current the output can sink");
    for (pin, sink) in weak {
        f = f
            .fact(
                format!("{} sink current", b.pin_name(pin)),
                shown(sink, Unit::Ampere),
                sink.source.clone(),
            )
            .input(format!("{}.sink_current", b.pin_name(pin)), sink.value);
    }
    Some(with_rail(cx, f, up).build())
}

/// A pull against the leakage of the pins it holds, at the inputs' thresholds. `None` where something else sets the
/// level.
fn too_weak(cx: &Ctx, net: NetId, pull: &Pulled, up: bool) -> Option<Finding> {
    let b = cx.board();
    let nets = held_nets(cx, net, &pull.parts)?;
    let pins: BTreeSet<PinId> = nets
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| cx.fitted(b.pin(*p).part))
        .collect();
    let set_elsewhere = pins
        .iter()
        .filter_map(|p| cx.pins().get(*p))
        .any(|p| p.pull.is_some() || p.drive.as_ref().is_some_and(|d| d.value == Drive::PushPull));
    if set_elsewhere {
        return None;
    }
    let leaks: Vec<(PinId, &Fact<f64>)> = pins
        .iter()
        .filter_map(|p| Some((*p, cx.pins().get(*p)?.leakage.as_ref()?)))
        .collect();
    let amps: f64 = leaks.iter().map(|(_, leak)| leak.value).sum();
    let shift = amps * pull.ohms;
    let missed: Vec<Missed> = pins
        .iter()
        .filter_map(|p| missed(cx, *p, pull, shift, up))
        .collect();
    let worst = missed.first()?;
    let leaking: Vec<PinId> = leaks.iter().map(|(p, _)| *p).collect();
    let reading: Vec<PinId> = missed.iter().map(|m| m.pin).collect();
    let (side, bound) = if up {
        ("up", "above")
    } else {
        ("down", "below")
    };
    let mut f = cx
        .finding(&META)
        .net(net)
        .pins(reading.iter().copied())
        .parts(pull.parts.iter().copied())
        .related_pins(leaking.iter().copied())
        .related_nets([pull.to])
        .message(format!(
            "{} ({}) pulls {} {side} to {}, but the leakage of {}, up to {}, can move it by {}: {} needs it {bound} {}",
            designators(cx, pull.parts.iter().copied()),
            format_si(pull.ohms, Unit::Ohm),
            b.net(net).name,
            b.net(pull.to).name,
            pin_list(cx, &leaking),
            format_si(amps, Unit::Ampere),
            format_si(shift, Unit::Volt),
            pin_list(cx, &reading),
            format_si(worst.threshold.value, Unit::Volt),
        ))
        .input("ohms", pull.ohms)
        .input("volts", pull.volts)
        .fix("a smaller pull: the leakage times its value must stay within the margin to the input's threshold");
    for (pin, leak) in leaks {
        f = f
            .fact(
                format!("{} leakage", b.pin_name(pin)),
                shown(leak, Unit::Ampere),
                leak.source.clone(),
            )
            .input(format!("{}.leakage", b.pin_name(pin)), leak.value);
    }
    for m in missed {
        f = f
            .fact(
                format!("{} {}", b.pin_name(m.pin), if up { "VIH" } else { "VIL" }),
                format_si(m.threshold.value, Unit::Volt),
                m.threshold.source,
            )
            .input(
                format!("{}.threshold", b.pin_name(m.pin)),
                m.threshold.value,
            );
    }
    Some(with_rail(cx, f, pull).build())
}

/// The net and those one series part away. `None` when a resistor, inductor or tie leads on from them to a net this
/// check does not look at: what is there may hold the level.
fn held_nets(cx: &Ctx, net: NetId, pulls: &[PartId]) -> Option<Vec<NetId>> {
    let mut nets = vec![net];
    nets.extend(
        series_neighbours(cx.view(), cx.classes(), cx.power(), net)
            .into_iter()
            .map(|(_, far)| far),
    );
    let leads_on = nets.iter().any(|n| {
        cx.conduction().edges_at(*n).any(|e| {
            let joins = matches!(
                e.element,
                Element::Resistor(_)
                    | Element::Inductor
                    | Element::Ferrite
                    | Element::Short
                    | Element::Fuse
            );
            joins && !pulls.contains(&e.part) && !nets.contains(&e.far(*n))
        })
    });
    (!leads_on).then_some(nets)
}

/// The input at `pin` when `shift` volts away from the rail its level is not a valid one
fn missed(cx: &Ctx, pin: PinId, pull: &Pulled, shift: f64, up: bool) -> Option<Missed> {
    let p = cx.pins().get(pin)?;
    let reads = matches!(
        p.drive.as_ref()?.value,
        Drive::Input | Drive::Bidirectional | Drive::Tristate
    );
    let level = if up { &p.vih } else { &p.vil };
    let level: &Fact<Level> = level.as_ref()?;
    let supply = p
        .supply
        .as_ref()
        .and_then(|s| cx.power_tree().volts(s.value));
    let threshold = level.value.volts(supply)?;
    let valid = if up {
        // A pull to a rail under the threshold is wrong without any leakage, and LVL-1's
        pull.volts < threshold || pull.volts - shift >= threshold
    } else {
        shift <= threshold
    };
    (reads && !valid).then(|| Missed {
        pin,
        threshold: level.clone().map(|_| threshold),
    })
}

/// A figure with the place it was read at
fn shown(figure: &Fact<f64>, unit: Unit) -> String {
    let value = format_si(figure.value, unit);
    match &figure.note {
        Some(doc) => format!("{value} ({doc})"),
        None => value,
    }
}

fn with_rail<'c, 'a>(
    cx: &Ctx,
    f: crate::finding::FindingBuilder<'c, 'a>,
    pull: &Pulled,
) -> crate::finding::FindingBuilder<'c, 'a> {
    match &pull.source {
        Some(source) => f.fact(
            format!("{} voltage", cx.board().net(pull.to).name),
            format_si(pull.volts, Unit::Volt),
            source.clone(),
        ),
        None => f,
    }
}

impl Check for Io17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pulls of every signal net: the current of the pull-ups against the sink current of the outputs, and the
    /// leakage of the pins times the pull against the inputs' thresholds, with the figures of the part database.
    /// I2C lines are I2C-9's and nets pulled both ways IO-16's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let i2c: BTreeSet<NetId> = cx.i2c().buses.iter().flat_map(|u| [u.scl, u.sda]).collect();
        let mut out = Vec::new();
        for net in (0..b.nets.len()).map(NetId::from_index) {
            if cx.power().is_power_net(net) || i2c.contains(&net) {
                continue;
            }
            let pulls = net_pulls(cx, net);
            if !pulls.switched.is_empty() {
                continue;
            }
            // The weak side is judged once, on the net the pull itself is on
            let direct = pulls.up.iter().chain(&pulls.down).all(|p| p.via.is_none());
            match (together(cx, &pulls.up), together(cx, &pulls.down)) {
                (Some(up), None) if pulls.down.is_empty() => {
                    out.extend(too_strong(cx, net, &up));
                    if direct {
                        out.extend(too_weak(cx, net, &up, true));
                    }
                }
                (None, Some(down)) if pulls.up.is_empty() && direct => {
                    out.extend(too_weak(cx, net, &down, false));
                }
                _ => {}
            }
        }
        out
    }
}

inventory::submit!(Registered(&Io17));

#[cfg(test)]
mod tests {
    #[test]
    fn pulls_outside_the_window() {
        // Too strong: R1. Too weak: R3 as a pull-up, R5 as a pull-down. Right: R2, R4, R6, and R7 on a net an output
        // always drives
        let found = crate::testing::fingerprints(&super::Io17, "io-17_pull_window");
        assert_eq!(
            found,
            [
                "IO-17:net /BTN_WEAK|part R3|pin U4.2",
                "IO-17:net /DOWN_WEAK|part R5|pin U6.2",
                "IO-17:net /IRQ_STRONG|part R1|pin U2.4"
            ],
            "{found:?}"
        );
    }
}
