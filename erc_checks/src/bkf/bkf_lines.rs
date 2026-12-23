//! The signal lines that join a powered part to one whose supply is off. Shared by `BKF-1`, `BKF-2` and `LEAK-2`.
//!
//! A line is the resistive network around a net. What holds it high is an output on a rail that is on, or a pull-up to
//! such a rail; what lets the current out is the clamp diode of a pin on a rail that is off. The lines of an I2C bus
//! are left to `BKF-8` and `I2C-11`.

use super::bkf_clamps::{Unpowered, diode_current, is_signal, supply, unpowered};
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::i2c::offbus_devices::off_while;
use crate::lvl::level_links::{Network, Rail, rail};
use crate::text::{designators, first_of, pin_list};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::power_states::OffWhile;
use erc_analysis::value::format_si;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// Most pins a message names
const NAMED_MAX: usize = 6;

/// One line from what holds it high to a pin with a clamp diode to a rail that is off
#[derive(Clone, Debug)]
pub(crate) struct Crossing {
    /// The pin that holds the line high; `None` for pull-ups alone
    pub holder: Option<PinId>,
    /// The rail the high level comes from
    pub on: NetId,
    /// The rail the clamp diode leads to
    pub off: NetId,
    /// The pin with the clamp diode
    pub clamp: PinId,
    /// Whether the holder certainly drives and the clamping pin listens
    pub directed: bool,
    /// The level at the clamping pin before the diode conducts, volts
    pub volts: f64,
    /// The resistance it is seen through, ohms
    pub ohms: f64,
    /// Why `off` is off while `on` is on
    pub why: Fact<OffWhile>,
    /// What says that `clamp` has the diode
    diode: Provenance,
    /// What says that the diode leads to `off`
    leads: Provenance,
}

impl Crossing {
    /// The current into the rail that is off, amperes; infinite without a resistor
    pub fn amps(&self) -> f64 {
        diode_current(self.volts, self.ohms)
    }
}

/// Every line of the board that can feed a rail that is off
pub(crate) fn crossings(cx: &Ctx) -> Vec<Crossing> {
    let b = cx.board();
    let i2c: BTreeSet<NetId> = cx
        .i2c()
        .buses
        .iter()
        .flat_map(|bus| [bus.scl, bus.sda])
        .collect();
    let nets: BTreeSet<NetId> = cx
        .view()
        .fitted_components()
        .filter(|part| cx.classes().get(*part).is_ic())
        .flat_map(|part| b.part(part).pins.iter().copied())
        .filter(|pin| is_signal(cx.pins().what(*pin)))
        .filter_map(|pin| b.pin(pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .collect();
    let mut out = Vec::new();
    let mut done: BTreeSet<NetId> = BTreeSet::new();
    for net in nets {
        if done.contains(&net) {
            continue;
        }
        let Some(network) = Network::around(cx, net) else {
            continue;
        };
        done.extend(&network.nets);
        if !network.nets.iter().any(|net| i2c.contains(net)) {
            on_line(cx, &network, &mut out);
        }
    }
    out
}

/// The crossings on one line: by the pins that hold it high, else by its pull-ups
fn on_line(cx: &Ctx, network: &Network, out: &mut Vec<Crossing>) {
    let b = cx.board();
    let pins: Vec<PinId> = network
        .nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .collect();
    let holders: Vec<(PinId, Drive, Rail)> = pins
        .iter()
        .filter_map(|pin| {
            let drive = holds_high(cx, *pin)?;
            Some((*pin, drive, rail(cx, *pin)?))
        })
        .collect();
    let pull_ups = network.pull_up_rails(cx);
    for &clamp in &pins {
        if super::bkf_7::line_powered(cx, clamp) {
            continue;
        }
        let Some(leads) = supply(cx, clamp) else {
            continue;
        };
        // No powered part drives a line that this output drives: only a pull-up can feed it
        let output = matches!(
            cx.pins().drive(clamp),
            Some(Drive::PushPull | Drive::Tristate)
        );
        let drives_low = cx.pins().drive(clamp) == Some(Drive::OpenDrain);
        let listens = cx.pins().drive(clamp) == Some(Drive::Input);
        let mut held = false;
        for (holder, drive, rail) in &holders {
            // A port beside an open-drain output reads it
            let reads = drives_low && *drive == Drive::Bidirectional;
            if output || reads || b.pin(*holder).part == b.pin(clamp).part {
                continue;
            }
            let from = b.pin(*holder).net.map(|net| (net, rail.volts));
            if let Some(mut crossing) = crossing(cx, network, from, rail.net, clamp, &leads) {
                crossing.holder = Some(*holder);
                crossing.directed = listens || *drive != Drive::Bidirectional;
                out.push(crossing);
                held = true;
            }
        }
        if !held {
            out.extend(
                pull_ups
                    .iter()
                    .find_map(|on| crossing(cx, network, None, *on, clamp, &leads)),
            );
        }
    }
}

/// How a logic pin of an IC drives, when it can hold a line high
pub(super) fn holds_high(cx: &Ctx, pin: PinId) -> Option<Drive> {
    let class = cx.classes().get(cx.board().pin(pin).part);
    let logic = class.is_ic() && class != PartClass::Opamp && is_signal(cx.pins().what(pin));
    cx.pins()
        .drive(pin)
        .filter(|drive| {
            matches!(
                drive,
                Drive::PushPull | Drive::Tristate | Drive::Bidirectional
            )
        })
        .filter(|_| logic)
}

/// The crossing from a level that `on` gives into `clamp`, held by a pin at `driven` or by the pull-ups; `None` when
/// the rail of the clamp is on with `on`, and when the pin stands the level or nothing says what it does
fn crossing(
    cx: &Ctx,
    network: &Network,
    driven: Option<(NetId, f64)>,
    on: NetId,
    clamp: PinId,
    leads: &Fact<NetId>,
) -> Option<Crossing> {
    let off = leads.value;
    let why = off_while(cx, off, on)?;
    let at = cx.board().pin(clamp).net?;
    let volts_of = |net: NetId| {
        if net == off {
            Some(0.0)
        } else {
            cx.power_tree().volts(net)
        }
    };
    let (volts, ohms) = network.level_with(cx, driven, at, &volts_of)?;
    let diode = unpowered(cx, clamp, volts)?;
    (diode.value == Unpowered::Clamps && diode_current(volts, ohms) > 0.0).then(|| Crossing {
        holder: None,
        on,
        off,
        clamp,
        directed: false,
        volts,
        ohms,
        why,
        diode: diode.source,
        leads: leads.source.clone(),
    })
}

/// The crossings by the part that holds the lines high and the rail they feed; pull-ups are left out
pub(crate) fn by_holder(
    cx: &Ctx,
    crossings: Vec<Crossing>,
) -> BTreeMap<(PartId, NetId), Vec<Crossing>> {
    let mut out: BTreeMap<(PartId, NetId), Vec<Crossing>> = BTreeMap::new();
    for crossing in crossings {
        if let Some(holder) = crossing.holder {
            let part = cx.board().pin(holder).part;
            out.entry((part, crossing.off)).or_default().push(crossing);
        }
    }
    out
}

/// `U1.3 (A), U1.4 (B) and 7 more`, each pin once
pub(crate) fn pins_text(cx: &Ctx, pins: impl IntoIterator<Item = PinId>) -> String {
    let pins: BTreeSet<PinId> = pins.into_iter().collect();
    let names: Vec<String> = pins.iter().map(|pin| pin_list(cx, &[*pin])).collect();
    first_of(&names, NAMED_MAX)
}

/// The parts with the clamping pins of `lines`
pub(crate) fn fed_text(cx: &Ctx, lines: &[&Crossing]) -> String {
    let parts: BTreeSet<PartId> = lines.iter().map(|c| cx.board().pin(c.clamp).part).collect();
    designators(cx, parts)
}

/// Why the rail that `lines` lead to is off: `U1.12 (PA3) switches off U5.3 (EN)`
pub(crate) fn reason(cx: &Ctx, lines: &[&Crossing]) -> String {
    lines
        .first()
        .map_or_else(String::new, |c| c.why.value.reason(cx.board()))
}

/// How much current the worst of `lines` lets through, as the end of a sentence
pub(crate) fn current_text(lines: &[&Crossing]) -> String {
    let amps = lines.iter().map(|c| c.amps()).fold(0.0, f64::max);
    if amps.is_finite() {
        format!("up to {} a line", format_si(amps, Unit::Ampere))
    } else {
        "with no resistor in the way".to_owned()
    }
}

/// The related subjects, facts and inputs that `lines` give a finding: both ends of each line, why the rail is off,
/// and what says that the pin with the worst current has a clamp diode
pub(crate) fn describe<'c, 'a>(
    cx: &Ctx,
    mut f: FindingBuilder<'c, 'a>,
    lines: &[&Crossing],
) -> FindingBuilder<'c, 'a> {
    let b = cx.board();
    for line in lines {
        let why = &line.why.value;
        f = f
            .related_nets([line.on, line.off])
            .related_pins(line.holder)
            .related_pins([line.clamp])
            .related_parts([b.pin(line.clamp).part])
            .related_parts(why.parts(b))
            .related_pins(why.pins())
            .input(format!("{}.volts", b.pin_name(line.clamp)), line.volts)
            .input(format!("{}.ohms", b.pin_name(line.clamp)), line.ohms);
    }
    let Some(worst) = lines.iter().max_by(|x, y| x.amps().total_cmp(&y.amps())) else {
        return f;
    };
    let clamp = b.pin_name(worst.clamp);
    f = f
        .fact(
            format!("{} off", b.net(worst.off).name),
            worst.why.value.reason(b),
            worst.why.source.clone(),
        )
        .fact(
            format!("{clamp} clamp diode"),
            format!("to {}", b.net(worst.off).name),
            worst.diode.clone(),
        )
        .fact(
            format!("{clamp} supply"),
            &b.net(worst.off).name,
            worst.leads.clone(),
        );
    if let Some(volts) = cx.power_tree().voltage(worst.on) {
        f = f.fact(
            format!("{} voltage", b.net(worst.on).name),
            format_si(volts.value.0.nominal, Unit::Volt),
            volts.source.clone(),
        );
    }
    f
}
