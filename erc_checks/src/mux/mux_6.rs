//! `MUX-6` Analog signal on a pin without that analog function

use super::mux_pins::{functions, is_analog, reached, shown};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::analog::amp_units;
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::divider::Divider;
use erc_analysis::graph::net_pins;
use erc_analysis::names::base;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};

pub struct Mux6;

static META: CheckMeta = CheckMeta {
    id: "MUX-6",
    category: "MUX",
    severity: Severity::Error,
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
    ],
    overlaps: &[],
    params: &[],
};

/// Most parts between an amplifier's output and the pin: the resistor of an RC filter or a divider
const SERIES_MAX: usize = 1;

/// Most parts from an amplifier's output back to its inverting input
const FEEDBACK_MAX: usize = 3;

/// The last word of a net's name that says it is measured
const ANALOG_WORDS: &[&str] = &["ADC", "AIN", "MEAS", "IMON", "VMON"];

/// Why a net is analog
struct Evidence {
    /// The parts that make the signal
    parts: Vec<PartId>,
    /// The pins the text names
    pins: Vec<PinId>,
    /// `the output of U3`
    text: String,
    source: Provenance,
}

impl Check for Mux6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MCU pins without an analog input in the vendor's data that take a signal that is analog for certain: an
    /// amplifier's output, a thermistor divider, a divider whose net is named as a measurement, or a pin whose
    /// chosen alternate is analog. A net another pin of an MCU measures is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (pin, data) in &cx.mcu_pins().pins {
            let Some(net) = b.pin(*pin).net else { continue };
            if data.signals.iter().any(is_analog) || cx.power().is_power_net(net) {
                continue;
            }
            let measured = net_pins(b, net)
                .filter(|p| p != pin)
                .any(|p| functions(cx, p).is_some_and(|s| s.iter().any(is_analog)));
            if measured {
                continue;
            }
            let Some(evidence) = stated(cx, *pin, net)
                .or_else(|| amplifier(cx, *pin, net))
                .or_else(|| thermistor(cx, net))
                .or_else(|| named_divider(cx, net))
            else {
                continue;
            };
            out.push(
                cx.finding(&META)
                    .net(net)
                    .part(b.pin(*pin).part)
                    .related_pins(evidence.pins)
                    .related_parts(evidence.parts)
                    .related_pins([*pin])
                    .message(format!(
                        "{} is {} and goes to {}, which has no analog input",
                        b.net(net).name,
                        evidence.text,
                        shown(b, *pin)
                    ))
                    .fact(
                        format!("{} signal", b.net(net).name),
                        &evidence.text,
                        evidence.source,
                    )
                    .fact(
                        format!("{} analog inputs", shown(b, *pin)),
                        "none",
                        Provenance::Vendor {
                            name: "MCU pin data".into(),
                        },
                    )
                    .fix("move the signal to a pin with an ADC or comparator input")
                    .build(),
            );
        }
        out
    }
}

/// The pin's chosen alternate function is an analog input that no pin data gives it (`PC6/ADC1_IN3`)
fn stated(cx: &Ctx, pin: PinId, net: NetId) -> Option<Evidence> {
    let b = cx.board();
    if net_pins(b, net).count() < 2 {
        return None;
    }
    let alt = b.pin(pin).alt.as_deref()?;
    let name = alt.split('/').map(str::trim).find(|f| {
        f.split_once('_')
            .is_some_and(|(p, s)| p.starts_with("ADC") && s.starts_with("IN"))
    })?;
    Some(Evidence {
        parts: Vec::new(),
        pins: Vec::new(),
        text: format!("set to {name}"),
        source: Provenance::Derived {
            rule: "alternate function chosen in the schematic".into(),
        },
    })
}

/// An amplifier or DAC output on the net, or one resistor away with no amplifier input between: a resistor at an
/// amplifier's input may be a gain switch. A line another output drives is not judged.
fn amplifier(cx: &Ctx, pin: PinId, net: NetId) -> Option<Evidence> {
    let b = cx.board();
    let pins = cx.pins();
    let limits = Limits {
        parts_max: SERIES_MAX,
        stop_at_power: true,
    };
    let is_input = |p: PinId| pins.what(p) == Some(PinUse::AnalogInput);
    let mut nets = vec![net];
    if !net_pins(b, net).any(is_input) {
        nets.extend(
            cx.conduction()
                .reach(cx.power(), net, Mode::Dc, limits)
                .into_iter()
                .map(|path| path.end)
                .filter(|n| !cx.power().is_power_net(*n)),
        );
    }
    let source = nets.into_iter().flat_map(|n| net_pins(b, n)).find(|p| {
        let part = b.pin(*p).part;
        pins.what(*p) == Some(PinUse::AnalogOutput)
            && cx.fitted(part)
            && !cx.classes().get(part).is_programmable()
            && is_linear(cx, part, *p)
    })?;
    let driven = net_pins(b, net).any(|p| {
        p != source
            && p != pin
            && cx.fitted(b.pin(p).part)
            && matches!(
                pins.drive(p),
                Some(Drive::PushPull | Drive::OpenDrain | Drive::OpenSource | Drive::Tristate)
            )
    });
    if driven {
        return None;
    }
    let what = pins.get(source)?.what.as_ref()?;
    Some(Evidence {
        parts: vec![b.pin(source).part],
        pins: vec![source],
        text: format!("the analog output of {}", b.pin_name(source)),
        source: what.source.clone(),
    })
}

/// Whether an output is not an op-amp used as a comparator: an op-amp's must lead back to its inverting input
fn is_linear(cx: &Ctx, part: PartId, output: PinId) -> bool {
    if cx.classes().get(part) != PartClass::Opamp {
        return true;
    }
    let b = cx.board();
    let feedback = amp_units(b, part)
        .into_iter()
        .find(|u| u.out == Some(output))
        .and_then(|u| b.pin(u.inn?).net);
    let (Some(input), Some(net)) = (feedback, b.pin(output).net) else {
        return false;
    };
    reached(cx, net, Mode::Dc, FEEDBACK_MAX).contains(&input)
}

/// A thermistor and a resistor on the net, each to a rail or ground
fn thermistor(cx: &Ctx, net: NetId) -> Option<Evidence> {
    let b = cx.board();
    let to_power = |wanted: fn(PartClass) -> bool| {
        cx.conduction()
            .edges_at(net)
            .find(|e| wanted(cx.classes().get(e.part)) && cx.power().is_power_net(e.far(net)))
            .map(|e| e.part)
    };
    let sensor = to_power(PartClass::is_thermistor)?;
    let resistor = to_power(PartClass::is_resistor)?;
    Some(Evidence {
        parts: vec![sensor, resistor],
        pins: Vec::new(),
        text: format!("the divider of thermistor {}", b.part(sensor).designator),
        source: cx.classes().fact(sensor).source.clone(),
    })
}

/// A resistor divider on a net named as a measurement (`BAT_ADC`, `VIN_MEAS`)
fn named_divider(cx: &Ctx, net: NetId) -> Option<Evidence> {
    let b = cx.board();
    let name = base(&b.net(net).name).to_uppercase();
    let last = name
        .rsplit(['_', '.', '-', ' '])
        .next()?
        .trim_end_matches(|c: char| c.is_ascii_digit());
    if !ANALOG_WORDS.contains(&last) {
        return None;
    }
    let divider = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net)?;
    let parts: Vec<PartId> = divider.parts().into_iter().collect();
    let names: Vec<&str> = parts
        .iter()
        .map(|p| b.part(*p).designator.as_str())
        .collect();
    Some(Evidence {
        text: format!("the divider {} of a measured voltage", names.join(" and ")),
        parts,
        pins: Vec::new(),
        source: Provenance::Derived {
            rule: "measurement word in the name of a divider's net".into(),
        },
    })
}

inventory::submit!(Registered(&Mux6));

#[cfg(test)]
mod tests {
    #[test]
    fn analog_nets_on_digital_pins() {
        // U3 behind R1, TH1 and an ADC alternate on digital pins of U1, a measured divider on GPIO22 of U2. Right or
        // not judged: the same circuits on analog pins, U5 (an op-amp without feedback), VBUS_DET
        let found = crate::testing::fingerprints(&super::Mux6, "mux-6_analog_on_digital_pin");
        assert_eq!(
            found,
            [
                "MUX-6:net /BAT_ADC|part U2",
                "MUX-6:net /CURRENT|part U1",
                "MUX-6:net /LEVEL|part U1",
                "MUX-6:net /TEMP1|part U1",
            ],
            "{found:?}"
        );
    }
}
