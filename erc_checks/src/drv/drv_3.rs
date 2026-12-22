//! `DRV-3` PWM from MCU or SoC pins driving transistors directly

use super::designators;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::required::joined;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::part_data::PeripheralSignal;
use erc_model::{NetId, NetKind, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv3;

static META: CheckMeta = CheckMeta {
    id: "DRV-3",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "edge_share_max",
            default: 0.02,
            unit: "",
            doc: "how long one switching edge may take, as a fraction of the PWM period",
            choices: &[],
        },
        Param {
            name: "pwm_frequency",
            default: 20e3,
            unit: "Hz",
            doc: "the PWM frequency taken for a net without a `speed` in the project file",
            choices: &[],
        },
        Param {
            name: "pin_current",
            default: 0.02,
            unit: "A",
            doc: "the output current taken for a pin without one in the part data",
            choices: &[],
        },
    ],
};

/// A MOSFET with a known gate charge, driven by a pin
struct Gate {
    part: PartId,
    net: NetId,
    charge: Known,
    /// The charge's place in the datasheet
    doc: String,
}

/// What a pin drives
#[derive(Default)]
struct Driven {
    gates: Vec<Gate>,
    /// The gates' nets and those joined to them through resistors
    nets: BTreeSet<NetId>,
}

/// A number a verdict rests on, with its source
struct Known {
    value: f64,
    source: Provenance,
}

impl Check for Drv3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MCU pin that gives a PWM to the gates of MOSFETs, with nothing or only resistors between: the time it
    /// takes to move their gate charge, against the PWM period. A MOSFET without a gate charge in the part data is
    /// left alone, so is a pin nothing says a PWM of.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut driven: BTreeMap<PinId, Driven> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_mosfet() {
                continue;
            }
            for (gate, nets, pin) in driven_gates(cx, part) {
                let known = driven.entry(pin).or_default();
                known.gates.push(gate);
                known.nets.extend(nets);
            }
        }
        driven
            .iter()
            .filter_map(|(pin, driven)| judge(cx, *pin, driven))
            .collect()
    }
}

/// The gates of a MOSFET that one MCU pin drives, each with the nets it is driven over
fn driven_gates(cx: &Ctx, part: PartId) -> Vec<(Gate, BTreeSet<NetId>, PinId)> {
    let b = cx.board();
    let mut seen = BTreeSet::new();
    cx.pins()
        .transistors(cx.view(), part)
        .into_iter()
        .filter_map(|transistor| {
            let net = b.pin(transistor.control).net?;
            if cx.power().is_power_net(net) || !seen.insert(net) {
                return None;
            }
            let nets: BTreeSet<NetId> = joined(cx, [net], true)
                .into_iter()
                .filter(|n| !cx.power().is_power_net(*n))
                .collect();
            let pin = only_driver(cx, &nets)?;
            Some((gate_of(cx, part, net)?, nets, pin))
        })
        .collect()
}

/// A gate with its charge from the part data
fn gate_of(cx: &Ctx, part: PartId, net: NetId) -> Option<Gate> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get("gate_charge")?;
    Some(Gate {
        part,
        net,
        charge: Known {
            value: figure.typ.or(figure.max)?,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        },
        doc: figure.doc.clone(),
    })
}

/// The one pin of an IC that can drive the nets, when it is an MCU's
fn only_driver(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<PinId> {
    let b = cx.board();
    let mut drivers = nets.iter().flat_map(|n| net_pins(b, *n)).filter(|p| {
        let part = b.pin(*p).part;
        cx.fitted(part)
            && cx.classes().get(part).is_ic()
            && cx.pins().drive(*p) != Some(Drive::Input)
    });
    let pin = drivers.next()?;
    (drivers.next().is_none() && cx.mcu_pins().pins.contains_key(&pin)).then_some(pin)
}

fn judge(cx: &Ctx, pin: PinId, driven: &Driven) -> Option<Finding> {
    let b = cx.board();
    let mcu = cx.mcu_pins().pins.get(&pin)?;
    if !mcu.signals.iter().any(is_pwm_output) {
        return None;
    }
    let stated = stated_speed(cx, &driven.nets);
    if stated.is_none() && !is_called_pwm(cx, pin, &driven.nets) {
        return None;
    }
    let frequency = stated.unwrap_or_else(|| assumed(cx, "pwm_frequency"));
    let current = cx
        .pins()
        .get(pin)
        .and_then(|p| p.current_max.as_ref())
        .map(|f| Known {
            value: f.value,
            source: f.source.clone(),
        })
        .unwrap_or_else(|| assumed(cx, "pin_current"));
    let charge: f64 = driven.gates.iter().map(|g| g.charge.value).sum();
    let edge = charge / current.value;
    let share = edge * frequency.value;
    if share <= cx.param(&META, "edge_share_max") {
        return None;
    }
    let parts: BTreeSet<PartId> = driven.gates.iter().map(|g| g.part).collect();
    let hertz = format_si(frequency.value, Unit::Hertz);
    let amps = format_si(current.value, Unit::Ampere);
    let mut f = cx
        .finding(&META)
        .nets(driven.gates.iter().map(|g| g.net))
        .parts(parts.iter().copied())
        .related_pins([pin])
        .message(format!(
            "PWM pin {} drives the gate of {} without a gate driver: at {amps} an edge takes {:.1} µs, {:.0} % of the period at {hertz}, and the transistor heats in each",
            pin_list(cx, &[pin]),
            designators(cx, parts.iter().copied()),
            edge * 1e6,
            share * 100.0,
        ));
    for gate in &driven.gates {
        let name = format!("{} gate charge", b.part(gate.part).designator);
        let charge = format!("{:.1} nC", gate.charge.value * 1e9);
        f = f
            .fact(
                name.as_str(),
                format!("{charge} ({})", gate.doc),
                gate.charge.source.clone(),
            )
            .input(name, charge);
    }
    let pin_name = b.pin_name(pin);
    Some(
        f.fact(format!("{pin_name} current"), &amps, current.source)
            .input(format!("{pin_name} current"), &amps)
            .fact("PWM frequency", &hertz, frequency.source)
            .input("PWM frequency", &hertz)
            .fix("a gate driver between the pin and the gate, or a MOSFET with less gate charge; for a slower PWM state its `speed` on the net in the project file")
            .build(),
    )
}

/// The value of a threshold: the project's, else the default as an assumption
fn assumed(cx: &Ctx, name: &str) -> Known {
    let source = match cx.param_source(&META, name) {
        Provenance::Derived { .. } => Provenance::Assumed {
            rule: format!("`{name}` of {}", META.id),
        },
        stated => stated,
    };
    Known {
        value: cx.param(&META, name),
        source,
    }
}

/// The highest speed the project states for one of the nets
fn stated_speed(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<Known> {
    let (net, value) = nets
        .iter()
        .filter_map(|n| Some((*n, cx.project_net(*n)?.speed?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(Known {
        value,
        source: Provenance::ProjectFile {
            file: cx.config().file.clone().unwrap_or_default(),
            key: format!("nets.{}.speed", toml_key(&cx.board().net(net).name)),
        },
    })
}

/// A timer channel or PWM slice that drives the pin; a break, trigger or fault input does not
fn is_pwm_output(signal: &PeripheralSignal) -> bool {
    signal.peripheral.starts_with("PWM")
        || signal.peripheral.contains("TIM")
            && (signal.signal.starts_with("CH") || signal.signal == "OUT")
}

/// Whether the function chosen for the pin or the name of a net says PWM. Nearly every pin of an MCU has a timer
/// channel, so that it could carry one says nothing.
fn is_called_pwm(cx: &Ctx, pin: PinId, nets: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    b.pin(pin).alt.as_deref().is_some_and(says_pwm)
        || nets.iter().any(|n| {
            let net = b.net(*n);
            net.kind == NetKind::Named && says_pwm(&net.name)
        })
}

/// `FAN_PWM`, `PWM2`, `TIM3_CH1`; not `PWM_EN`, which switches a PWM on
fn says_pwm(name: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or(name).to_uppercase();
    let words: Vec<&str> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let numbered = |word: &str, stem: &str| {
        word.strip_prefix(stem)
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
    };
    let pwm = words
        .iter()
        .any(|w| w.starts_with("PWM") || w.ends_with("PWM"));
    let channel = words
        .iter()
        .any(|w| numbered(w, "TIM") || numbered(w, "HRTIM") || numbered(w, "LPTIM"))
        && words.iter().any(|w| w.starts_with("CH"));
    let enable = words
        .last()
        .is_some_and(|w| matches!(*w, "EN" | "ENABLE" | "NEN"));
    (pwm || channel) && !enable
}

inventory::submit!(Registered(&Drv3));

#[cfg(test)]
mod tests {
    use super::says_pwm;

    #[test]
    fn names_of_pwm_nets() {
        for name in ["/FAN_PWM", "/PWM2", "/Drive/HEATPWM", "TIM3_CH1"] {
            assert!(says_pwm(name), "{name}");
        }
        for name in ["/PWM_EN", "/GATE1", "/TIMER", "/TIM3_ETR", "/PWM/GATE"] {
            assert!(!says_pwm(name), "{name}");
        }
    }

    #[test]
    fn pwm_into_a_large_gate() {
        // Q1 by its net's name, Q2 at the speed the project states. Right: Q3 with a small gate charge, Q4 at 200 Hz,
        // Q5 behind a gate driver, Q6 on a net nothing says a PWM of, Q7 without a gate charge in the part data
        let found = crate::testing::fingerprints(&super::Drv3, "drv-3_pwm_gate");
        assert_eq!(
            found,
            ["DRV-3:net /HEATER_PWM|part Q1", "DRV-3:net /PUMP|part Q2"],
            "{found:?}"
        );
    }
}
