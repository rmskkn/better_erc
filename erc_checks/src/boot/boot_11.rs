//! `BOOT-11` Strapping pin that settles only after the reset releases

use super::boot_pins::{role_source, with_role};
use crate::drv::drv_21_rest::{Network, Rest};
use crate::drv::drv_gate::{Fet, fet, rated, volts};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::class::Channel;
use erc_model::part_data::{Figure, Level, PullSide, ResetRole, StrapLevel};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Boot11;

static META: CheckMeta = CheckMeta {
    id: "BOOT-11",
    category: "BOOT",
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
        Need::PinFunctions,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "high_share",
            default: 0.7,
            unit: "",
            doc: "share of the pin's supply from which a strap reads high",
            choices: &[],
        },
        Param {
            name: "low_share",
            default: 0.3,
            unit: "",
            doc: "share of the pin's supply up to which a strap reads low",
            choices: &[],
        },
    ],
};

impl Check for Boot11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The BOOT0 pins whose level at the end of the power-on reset is not the one they settle at: a capacitor on the
    /// pin's own net still holds it, or one on the gate of the MOSFET that sets it. A pin the chip as delivered does
    /// not read is judged only with such a MOSFET, which is there for nothing else.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let read = with_role(cx, ResetRole::Boot0).map(|pin| (pin, true));
        let ignored = with_role(cx, ResetRole::Boot0Ignored).map(|pin| (pin, false));
        read.chain(ignored)
            .filter_map(|(pin, as_delivered)| judge(cx, pin, as_delivered))
            .collect()
    }
}

/// A net that a capacitor moves from one voltage to another after the rails have risen
struct Lag {
    capacitors: BTreeSet<PartId>,
    resistors: BTreeSet<PartId>,
    start: f64,
    rest: f64,
    /// Resistance times capacitance, seconds
    tau: f64,
}

impl Lag {
    /// `None` for a net without a capacitor, and one whose voltage is not known
    fn of(cx: &Ctx, network: &Network) -> Option<Lag> {
        let charge = network.charge(cx)?;
        let Rest { volts, ohms } = network.rest(cx)?;
        Some(Lag {
            capacitors: charge.parts,
            resistors: network.resistors().collect(),
            start: charge.volts,
            rest: volts,
            tau: ohms * charge.farads,
        })
    }

    fn volts_at(&self, seconds: f64) -> f64 {
        self.rest + (self.start - self.rest) * (-seconds / self.tau).exp()
    }

    /// When the voltage passes `limit`, which lies between its start and its rest
    fn passes(&self, limit: f64) -> f64 {
        self.tau * ((self.start - self.rest) / (limit - self.rest)).ln()
    }
}

/// When an MCU comes out of its power-on reset
struct Release<'c> {
    seconds: f64,
    figure: &'c Figure,
    source: Provenance,
    /// The capacitors at its reset pin
    held_by: BTreeSet<PartId>,
}

impl<'c> Release<'c> {
    /// The shortest delay the datasheet gives, then the time the capacitor at the reset pin adds. `None` without data,
    /// or when something else may hold the reset.
    fn of(cx: &'c Ctx, part: PartId) -> Option<Release<'c>> {
        let entry = cx.part_data().get(part)?;
        let figure = entry.data.figures.get("reset_delay")?;
        let mut out = Release {
            seconds: figure.min.or(figure.typ).or(figure.max)?,
            figure,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
            held_by: BTreeSet::new(),
        };
        let mut added: f64 = 0.0;
        for pin in with_role(cx, ResetRole::Reset).filter(|p| cx.board().pin(*p).part == part) {
            let (seconds, capacitors) = held_reset(cx, pin)?;
            added = added.max(seconds);
            out.held_by.extend(capacitors);
        }
        out.seconds += added;
        Some(out)
    }
}

/// How long the capacitors at a reset pin hold it low at most, with these capacitors. `None` when that is not known:
/// a supervisor, a transistor or another board may hold it, or the pin's pull-up or threshold has no figure.
fn held_reset(cx: &Ctx, pin: PinId) -> Option<(f64, BTreeSet<PartId>)> {
    let b = cx.board();
    let mut capacitors = BTreeSet::new();
    let Some(net) = b.pin(pin).net else {
        return Some((0.0, capacitors));
    };
    let power = cx.power();
    if power.is_power_net(net) {
        return power.is_rail(net).then_some((0.0, capacitors));
    }
    let (mut farads, mut siemens) = (0.0, 0.0);
    for edge in cx.conduction().edges_at(net) {
        let far = edge.far(net);
        match edge.element {
            Element::Capacitor(value) if power.is_ground(far) => {
                farads += value?;
                capacitors.insert(edge.part);
            }
            Element::Resistor(Some(ohms)) if power.is_rail(far) && ohms > 0.0 => {
                siemens += 1.0 / ohms;
            }
            // A button or a debug connector behind a resistor
            Element::Resistor(Some(_))
                if !power.is_power_net(far) && passive(cx, far, edge.part) => {}
            Element::Switch => {}
            _ => return None,
        }
    }
    let mut others = net_pins(b, net)
        .filter(|p| *p != pin)
        .map(|p| b.pin(p).part);
    let quiet = others.all(|part| {
        let class = cx.classes().get(part);
        class.is_capacitor() || class.is_resistor() || nothing_driven(class) || !cx.fitted(part)
    });
    if !quiet {
        return None;
    }
    if farads == 0.0 {
        return Some((0.0, capacitors));
    }
    let model = cx.pins().get(pin)?;
    if let Some(pull) = &model.pull
        && pull.value.side == PullSide::Up
        && let Some(ohms) = &pull.value.ohms
    {
        siemens += 1.0 / ohms.max.or(ohms.typ)?;
    }
    let Level::OfSupply(share) = model.vih.as_ref()?.value else {
        return None;
    };
    let seconds = -(1.0 - share).ln() * farads / siemens;
    (siemens > 0.0 && share < 1.0).then_some((seconds, capacitors))
}

/// Whether nothing but buttons, connectors and test points is on a net besides `from`
fn passive(cx: &Ctx, net: NetId, from: PartId) -> bool {
    net_pins(cx.board(), net)
        .map(|p| cx.board().pin(p).part)
        .filter(|p| *p != from && cx.fitted(*p))
        .all(|p| nothing_driven(cx.classes().get(p)))
}

/// A part that drives nothing by itself; nothing is plugged in and no button is pressed at power-on
fn nothing_driven(class: PartClass) -> bool {
    class.is_connector() || class.is_switch() || class == PartClass::TestPoint
}

/// A strap that reads differently when the reset releases than once it has settled
struct Late {
    lag: Lag,
    /// The MOSFET whose gate lags, and whether it settles on
    switch: Option<(Fet, bool)>,
    at_release: StrapLevel,
    /// Seconds after power-on
    settles: f64,
}

fn judge(cx: &Ctx, pin: PinId, as_delivered: bool) -> Option<Finding> {
    let b = cx.board();
    let net = b.pin(pin).net?;
    let release = Release::of(cx, b.pin(pin).part)?;
    let late = if as_delivered {
        direct(cx, pin, net, &release)
    } else {
        None
    };
    let late = late.or_else(|| switched(cx, pin, net, &release))?;
    Some(finding(cx, pin, as_delivered, &release, &late))
}

/// The network around a strap. Nothing is plugged into the connectors on it when the board powers up, and the pull
/// inside the chip is far weaker than the resistors that set a strap.
fn strap_network(cx: &Ctx, pin: PinId, net: NetId, closed: Option<&Edge>) -> Option<Network> {
    Network::around(cx, net, closed, |p| {
        p == pin || cx.classes().get(cx.board().pin(p).part).is_connector()
    })
}

/// The voltage of the supply a strap's levels refer to
fn supply(cx: &Ctx, pin: PinId) -> Option<f64> {
    let net = cx.pins().get(pin)?.supply.as_ref()?.value;
    volts(cx, net).map(|v| v.max).filter(|v| *v > 0.0)
}

/// The level a strap reads at a voltage; `None` between the levels
fn reads(cx: &Ctx, volts: f64, supply: f64) -> Option<StrapLevel> {
    if volts >= supply * cx.param(&META, "high_share") {
        Some(StrapLevel::High)
    } else if volts <= supply * cx.param(&META, "low_share") {
        Some(StrapLevel::Low)
    } else {
        None
    }
}

/// A strap with a capacitor on its own net
fn direct(cx: &Ctx, pin: PinId, net: NetId, release: &Release) -> Option<Late> {
    let lag = Lag::of(cx, &strap_network(cx, pin, net, None)?)?;
    let supply = supply(cx, pin)?;
    let settled = reads(cx, lag.rest, supply)?;
    let at_release = reads(cx, lag.volts_at(release.seconds), supply)?;
    if settled == at_release {
        return None;
    }
    let limit = match settled {
        StrapLevel::High => cx.param(&META, "high_share"),
        StrapLevel::Low => cx.param(&META, "low_share"),
    };
    Some(Late {
        settles: lag.passes(limit * supply),
        lag,
        switch: None,
        at_release,
    })
}

/// A strap that a MOSFET ties to a rail or ground, with a capacitor on the MOSFET's gate
fn switched(cx: &Ctx, pin: PinId, net: NetId, release: &Release) -> Option<Late> {
    let open = strap_network(cx, pin, net, None)?;
    let supply = supply(cx, pin)?;
    let edges: Vec<&Edge> = open
        .nets()
        .iter()
        .flat_map(|n| cx.conduction().edges_at(*n))
        .collect();
    // A capacitor on the strap itself may outlast the delay of the gate
    if edges
        .iter()
        .any(|e| matches!(e.element, Element::Capacitor(_)))
    {
        return None;
    }
    edges.into_iter().find_map(|edge| {
        let fet = fet(cx, edge)?;
        let lag = Lag::of(cx, &Network::around(cx, fet.gate, None, |_| false)?)?;
        let settles_on = turned_on(cx, &fet, lag.rest)?;
        let on_at_release = turned_on(cx, &fet, lag.volts_at(release.seconds))?;
        if settles_on == on_at_release {
            return None;
        }
        let level = |on: bool| {
            let network = strap_network(cx, pin, net, on.then_some(edge))?;
            reads(cx, network.rest(cx)?.volts, supply)
        };
        let at_release = level(on_at_release)?;
        if level(settles_on)? == at_release {
            return None;
        }
        Some(Late {
            settles: lag.passes(turning_point(cx, &fet, settles_on)?),
            lag,
            switch: Some((fet, settles_on)),
            at_release,
        })
    })
}

/// The end of a threshold's range past which every part is on, or off, with its name
fn threshold(figure: &Figure, on: bool) -> (&'static str, Option<f64>) {
    if on {
        ("max", figure.max)
    } else {
        ("min", figure.min)
    }
}

/// The gate voltage from which a MOSFET with its source on a rail or ground is certainly on, or certainly off
fn turning_point(cx: &Ctx, fet: &Fet, on: bool) -> Option<f64> {
    let threshold = threshold(rated(cx, fet.part, "vgs_th")?.figure, on).1?;
    let source = volts(cx, fet.source)?.max;
    Some(match fet.channel {
        Channel::N => source + threshold,
        Channel::P => source - threshold,
    })
}

/// Whether a gate voltage turns a MOSFET on or off; `None` between the two
fn turned_on(cx: &Ctx, fet: &Fet, gate: f64) -> Option<bool> {
    let on = turning_point(cx, fet, true)?;
    let off = turning_point(cx, fet, false)?;
    let (above_on, below_off) = match fet.channel {
        Channel::N => (gate >= on, gate <= off),
        Channel::P => (gate <= on, gate >= off),
    };
    if above_on {
        Some(true)
    } else {
        below_off.then_some(false)
    }
}

/// `250 µs`, `1.4 ms`
fn time_text(seconds: f64) -> String {
    if seconds < 1e-3 {
        format!("{:.0} µs", seconds * 1e6)
    } else {
        format!("{:.1} ms", seconds * 1e3)
    }
}

fn finding(cx: &Ctx, pin: PinId, as_delivered: bool, release: &Release, late: &Late) -> Finding {
    let b = cx.board();
    let strap = shown(b, pin);
    let capacitors = designators(cx, late.lag.capacitors.iter().copied());
    let level = late.at_release.name();
    let (released, settles) = (time_text(release.seconds), time_text(late.settles));
    let (role, when) = if as_delivered {
        ("BOOT0, read with the option bytes as delivered", "")
    } else {
        (
            "BOOT0, read once an option byte says so",
            ", once its option bytes let it read the pin",
        )
    };
    let cause = match &late.switch {
        None => format!("{capacitors} holds it for {settles}"),
        Some((fet, on)) => format!(
            "{capacitors} delays the gate of {}, which turns {} only after {settles}",
            b.part(fet.part).designator,
            if *on { "on" } else { "off" }
        ),
    };
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .related_parts(late.lag.capacitors.iter().copied())
        .related_parts(late.switch.iter().map(|(fet, _)| fet.part))
        .related_parts(late.lag.resistors.iter().copied())
        .related_parts(release.held_by.iter().copied())
        .message(format!(
            "{strap} is still {level} when the chip leaves its power-on reset, {released} after the supply is up{when}: {cause}"
        ))
        .fact(format!("{strap} at reset"), role, role_source())
        .fact(
            "power-on reset",
            format!("{released} ({})", release.figure.doc),
            release.source.clone(),
        )
        .input("reset", &released)
        .input("settles", &settles)
        .input("level", level);
    let values = late
        .lag
        .capacitors
        .iter()
        .map(|p| (*p, Unit::Farad))
        .chain(late.lag.resistors.iter().map(|p| (*p, Unit::Ohm)));
    for (part, unit) in values {
        let value = cx.values().get(part);
        if let (Some(v), Some(source)) = (value.value, &value.source) {
            f = f.fact(&b.part(part).designator, format_si(v, unit), source.clone());
        }
    }
    if let Some((fet, on)) = &late.switch
        && let Some(rated) = rated(cx, fet.part, "vgs_th")
        && let (side, Some(threshold)) = threshold(rated.figure, *on)
    {
        let name = format!("{} VGS(th) {side}", b.part(fet.part).designator);
        f = rated.fact(f, &name, threshold);
    }
    f.fix("the capacitor to the rail or ground that the net rests at, so that it starts there, or a time constant well below the reset delay")
        .build()
}

inventory::submit!(Registered(&Boot11));

#[cfg(test)]
mod tests {
    #[test]
    fn straps_that_settle_late() {
        // C1 to the rail holds BOOT0 of U1 high against its pull-down, C4 to ground holds BOOT0 of U4 low against its
        // pull-up, C5 keeps Q1 on and BOOT0 of U5 high, C7 does the same with Q3 on a pin that U7 reads once
        // programmed. Right: U2 (100 nF on its reset pin outlast C2), U3 (C3 to ground beside the pull-down), U6
        // (C6 to the rail starts Q2 off), U8 (1k and 100 nF settle in time)
        let found = crate::testing::fingerprints(&super::Boot11, "boot-11_late_straps");
        assert_eq!(
            found,
            [
                "BOOT-11:pin U1.45",
                "BOOT-11:pin U4.45",
                "BOOT-11:pin U5.45",
                "BOOT-11:pin U7.25",
            ],
            "{found:?}"
        );
    }
}
