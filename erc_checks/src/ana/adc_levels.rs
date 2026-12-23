//! The highest voltage at each analog input of an MCU or a converter, for the checks on the ADC's range (`ANA-13`) and
//! on the input's rating (`ANA-20`).
//!
//! The voltage comes from the rails through the resistors on the net, or from the op-amp that drives it. A net that
//! anything else may drive has no known voltage.

use super::units;
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::lvl::level_links::{Limit, Network, clamped};
use crate::text::{and_list, designators, pin_list};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The op-amp that drives an input
pub(super) struct Amp {
    pub output: PinId,
    /// Its level is taken as its supply; `false` for a follower of a known voltage
    pub to_supply: bool,
}

/// The analog inputs of one part on one net, with the highest voltage the net reaches
pub(super) struct Seen {
    pub net: NetId,
    pub part: PartId,
    pub pins: Vec<PinId>,
    pub volts: f64,
    /// The resistance the voltage is seen through
    pub ohms: f64,
    /// The rails it comes from
    pub rails: BTreeSet<NetId>,
    pub amp: Option<Amp>,
    /// What says that the pins are analog inputs
    used: Provenance,
}

/// Whether the vendor's data gives an MCU's pin an ADC input
pub(super) fn has_adc(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().pins.get(&pin).is_some_and(|m| {
        m.signals
            .iter()
            .any(|s| s.peripheral.starts_with("ADC") && s.signal.starts_with("IN"))
    })
}

/// What says that a pin is an analog input: its name, or the function chosen in the schematic
pub(crate) fn stated_analog(cx: &Ctx, pin: PinId) -> Option<Provenance> {
    let what = cx.pins().get(pin)?.what.as_ref()?;
    (what.value == PinUse::AnalogInput).then(|| what.source.clone())
}

/// Whether a pin is an analog input, or a port that can be one and has no other use
pub(crate) fn may_be_analog(cx: &Ctx, pin: PinId) -> bool {
    match cx.pins().what(pin) {
        Some(PinUse::AnalogInput) => true,
        None | Some(PinUse::Gpio) => has_adc(cx, pin),
        Some(_) => false,
    }
}

/// Every analog input whose highest voltage is known, those of a part on one net together. Op-amps and comparators
/// are left out: their inputs are `ANA-8`'s.
pub(super) fn seen(cx: &Ctx) -> Vec<Seen> {
    let b = cx.board();
    let mut inputs: BTreeMap<(NetId, PartId), Vec<PinId>> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        let class = cx.classes().get(part);
        if !class.is_ic() || matches!(class, PartClass::Opamp | PartClass::Comparator) {
            continue;
        }
        for pin in &b.part(part).pins {
            let Some(net) = b.pin(*pin).net else {
                continue;
            };
            let live = b.net(net).kind != NetKind::Unconnected && !cx.power().is_ground(net);
            if live && may_be_analog(cx, *pin) {
                inputs.entry((net, part)).or_default().push(*pin);
            }
        }
    }
    inputs
        .into_iter()
        .filter_map(|((net, part), pins)| look(cx, net, part, pins))
        .collect()
}

fn look(cx: &Ctx, net: NetId, part: PartId, pins: Vec<PinId>) -> Option<Seen> {
    let stated = pins.iter().find_map(|pin| stated_analog(cx, *pin));
    let highest = |n: NetId| cx.power_tree().volts_max(n);
    if cx.power().is_rail(net) {
        return Some(Seen {
            net,
            part,
            pins,
            volts: highest(net)?,
            ohms: 0.0,
            rails: BTreeSet::from([net]),
            amp: None,
            used: stated?,
        });
    }
    let network = Network::around(cx, net)?;
    let (amp, rails, driven) = match source(cx, &network.nets, &pins, net) {
        Source::Amp(output) => {
            let (amp, rails, volts) = swing(cx, output)?;
            (Some(amp), rails, Some((cx.board().pin(output).net?, volts)))
        }
        Source::Resistors => (None, network.pull_up_rails(cx), None),
        Source::Unknown => return None,
    };
    // A pull-up alone is on digital lines too
    let analog = amp.is_some() || network.grounded(cx);
    if rails.is_empty() || (stated.is_none() && !analog) {
        return None;
    }
    let (volts, ohms) = network.level_with(cx, driven, net, &highest)?;
    Some(Seen {
        net,
        part,
        pins,
        volts,
        ohms,
        rails,
        amp,
        used: stated.unwrap_or_else(|| Provenance::Assumed {
            rule: "an analog level on a pin with an ADC input is read by the ADC".to_owned(),
        }),
    })
}

/// What sets the level of the nets around an analog input
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    /// Nothing but the resistors on them
    Resistors,
    /// This output of an op-amp
    Amp(PinId),
    /// Another pin that may drive them, or several op-amps
    Unknown,
}

/// What drives `nets`, which the analog inputs `readers` on `net` read
pub(super) fn source(cx: &Ctx, nets: &[NetId], readers: &[PinId], net: NetId) -> Source {
    let b = cx.board();
    let mut found = Source::Resistors;
    for (n, pin) in nets
        .iter()
        .flat_map(|n| net_pins(b, *n).map(move |pin| (*n, pin)))
    {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        if !cx.fitted(part) || !class.is_ic() || readers.contains(&pin) {
            continue;
        }
        match cx.pins().what(pin) {
            Some(PinUse::AnalogOutput) if class == PartClass::Opamp => {
                if found != Source::Resistors {
                    return Source::Unknown;
                }
                found = Source::Amp(pin);
            }
            Some(
                PinUse::AnalogInput
                | PinUse::Sense
                | PinUse::Reference
                | PinUse::Feedback
                | PinUse::Thermistor
                | PinUse::NoConnect,
            ) => {}
            Some(
                PinUse::AnalogOutput
                | PinUse::PowerOutput
                | PinUse::SwitchNode
                | PinUse::Supply
                | PinUse::InternalSupply
                | PinUse::Channel,
            ) => return Source::Unknown,
            _ => {
                let listens = matches!(cx.pins().drive(pin), None | Some(Drive::Input));
                // A second ADC port on the same net reads it as well
                if !listens && !(n == net && has_adc(cx, pin)) {
                    return Source::Unknown;
                }
            }
        }
    }
    found
}

/// The highest level of an op-amp's output with the rails it comes from: what a follower of rails and dividers
/// follows, else the supply
fn swing(cx: &Ctx, output: PinId) -> Option<(Amp, BTreeSet<NetId>, f64)> {
    let supply = cx.pins().get(output)?.supply.as_ref()?.value;
    let top = cx.power_tree().volts_max(supply)?;
    if let Some((rails, volts)) = followed(cx, output) {
        let amp = Amp {
            output,
            to_supply: false,
        };
        return Some((amp, rails, volts.min(top)));
    }
    let amp = Amp {
        output,
        to_supply: true,
    };
    Some((amp, BTreeSet::from([supply]), top))
}

/// The voltage at the input of a follower, where resistors to rails alone set it
fn followed(cx: &Ctx, output: PinId) -> Option<(BTreeSet<NetId>, f64)> {
    let b = cx.board();
    let unit = units(cx, PartClass::Opamp)
        .into_iter()
        .find(|u| u.out == Some(output))?;
    if b.pin(unit.inn?).net != b.pin(output).net {
        return None;
    }
    let input = unit.inp?;
    let net = b.pin(input).net?;
    let highest = |n: NetId| cx.power_tree().volts_max(n);
    if cx.power().is_rail(net) {
        return Some((BTreeSet::from([net]), highest(net)?));
    }
    let network = Network::around(cx, net)?;
    let rails = network.pull_up_rails(cx);
    if rails.is_empty() || source(cx, &network.nets, &[input], net) != Source::Resistors {
        return None;
    }
    let (volts, _) = network.level_with(cx, None, net, &highest)?;
    Some((rails, volts))
}

impl Seen {
    /// Whether a diode on the board holds the inputs at `limit` or below, with at least `ohms` in front of it
    pub fn clamped(&self, cx: &Ctx, limit: f64, ohms: f64) -> bool {
        let driven = self
            .amp
            .as_ref()
            .and_then(|amp| Some((cx.board().pin(amp.output).net?, self.volts)));
        self.pins
            .iter()
            .any(|pin| clamped(cx, *pin, driven, limit, ohms))
    }

    /// `+12V puts 6 V on U1.11 (PA0)`, `U2 on +5V can put 5 V on U1.12 (PA1)`
    pub fn text(&self, cx: &Ctx) -> String {
        let b = cx.board();
        let rails: Vec<&str> = self.rails.iter().map(|n| b.net(*n).name.as_str()).collect();
        let source = match &self.amp {
            Some(amp) => {
                let part = designators(cx, [b.pin(amp.output).part]);
                let link = if amp.to_supply { "on" } else { "following" };
                format!("{part} {link} {} can put", and_list(&rails))
            }
            None if rails.len() == 1 => format!("{} puts", rails[0]),
            None => format!("{} put", and_list(&rails)),
        };
        format!(
            "{source} {} on {}",
            format_si(self.volts, Unit::Volt),
            pin_list(cx, &self.pins)
        )
    }

    /// The subjects, facts and inputs of a finding that this level is above `limit`, called `name`
    pub fn describe<'c, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'a>,
        name: &str,
        limit: &Limit,
    ) -> FindingBuilder<'c, 'a> {
        let b = cx.board();
        let mut f = f
            .net(self.net)
            .part(self.part)
            .related_pins(self.pins.iter().copied())
            .related_nets(self.rails.iter().copied());
        for net in &self.rails {
            if let Some(fact) = cx.power_tree().voltage(*net) {
                f = f.fact(
                    format!("{} highest voltage", b.net(*net).name),
                    format_si(fact.value.0.max, Unit::Volt),
                    fact.source.clone(),
                );
            }
        }
        if let Some(amp) = &self.amp {
            f = f.part(b.pin(amp.output).part).related_pins([amp.output]);
            if amp.to_supply {
                f = f.fact(
                    format!("{} highest level", b.pin_name(amp.output)),
                    "its supply",
                    Provenance::Assumed {
                        rule: "an op-amp's output reaches its supply".to_owned(),
                    },
                );
            }
        }
        if let Some(pin) = self.pins.first() {
            f = f.fact(
                format!("{} use", b.pin_name(*pin)),
                "analog input",
                self.used.clone(),
            );
        }
        f.fact(
            format!("{} {name}", b.part(self.part).designator),
            format_si(limit.volts, Unit::Volt),
            limit.source.clone(),
        )
        .input("level", self.volts)
        .input(name, limit.volts)
    }
}
