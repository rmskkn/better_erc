//! `RATE-7` Indicator LED driven far brighter than an indicator needs

use super::diode_source::{
    Beside, Toward, Worst, about, beside, forward_voltage, rail_facts, rail_names,
};
use super::rate_11_supply::{database, part_number};
use super::rate_23_led::end;
use crate::losses::assumed;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::{PartId, Provenance, Unit};

pub struct Rate7;

static META: CheckMeta = CheckMeta {
    id: "RATE-7",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "brightness_max",
        default: 100.0,
        unit: "mcd",
        doc: "the luminous intensity above which an indicator LED is too bright to look at in a dim room",
        choices: &[],
    }],
};

impl Check for Rate7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each LED with a luminous intensity and a forward voltage in the part database, lit from rails or an IC pin
    /// through resistors: the intensity at the current it then carries
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut worst = Worst::default();
        for led in &cx.conduction().edges {
            if led.element != Element::Diode || !cx.classes().get(led.part).is_led() {
                continue;
            }
            if let Some((millicandela, finding)) = judge(cx, led) {
                worst.add(led.part, millicandela, finding);
            }
        }
        worst.findings()
    }
}

/// The typical luminous intensity of an LED with the current it is given at
struct Light {
    candela: f64,
    amperes: f64,
    doc: String,
    source: Provenance,
}

impl Light {
    fn of(cx: &Ctx, part: PartId) -> Option<Light> {
        let entry = cx.part_data().get(part)?;
        let figures = &entry.data.figures;
        let intensity = figures.get("luminous_intensity")?;
        Some(Light {
            candela: intensity.typ.or(intensity.min)?,
            amperes: figures.get("luminous_current")?.typ.filter(|a| *a > 0.0)?,
            doc: intensity.doc.clone(),
            source: database(entry),
        })
    }
}

/// The LED's intensity in millicandela with the finding on it, when it is too bright
fn judge(cx: &Ctx, led: &Edge) -> Option<(f64, Finding)> {
    let light = Light::of(cx, led.part)?;
    let forward = forward_voltage(cx, led.part)?;
    let Beside {
        siemens,
        same_way: false,
        ..
    } = beside(cx, led)?
    else {
        return None;
    };
    let high = end(cx, led, led.a, Toward::High)?;
    let low = end(cx, led, led.b, Toward::Low)?;
    let ohms = high.ohms + low.ohms;
    if ohms <= 0.0 {
        return None;
    }
    let amperes = (high.volts - low.volts - forward.value) / ohms - forward.value * siemens;
    // The light of an LED grows about as its current does
    let millicandela = 1e3 * light.candela * amperes / light.amperes;
    let brightest = cx.param(&META, "brightness_max");
    if millicandela <= brightest {
        return None;
    }
    let b = cx.board();
    let reference = &b.part(led.part).designator;
    let resistors: Vec<PartId> = high
        .resistors
        .iter()
        .chain(&low.resistors)
        .copied()
        .collect();
    let pins: Vec<_> = high.pin.into_iter().chain(low.pin).collect();
    let from = match high.pin {
        Some(pin) => pin_list(cx, &[pin]),
        None => rail_names(cx, &high.rails),
    };
    let finding = cx
        .finding(&META)
        .part(led.part)
        .related_parts(resistors.iter().copied())
        .related_pins(pins)
        .related_nets(high.rails.iter().copied())
        .message(format!(
            "{reference} ({}) gives about {millicandela:.0} mcd at {} from {from} through {}: an indicator needs a few millicandela, and one above {brightest} mcd glares in a dim room",
            part_number(cx, led.part),
            about(amperes, Unit::Ampere),
            designators(cx, resistors),
        ));
    let up = high.rails.iter().map(|n| (*n, Toward::High));
    let down = low.rails.iter().map(|n| (*n, Toward::Low));
    let finding = rail_facts(cx, finding, up.chain(down))
        .fact(
            format!("{reference} forward voltage"),
            format!("{} ({})", format_si(forward.value, Unit::Volt), forward.doc),
            forward.source,
        )
        .fact(
            format!("{reference} luminous intensity"),
            format!(
                "{:.0} mcd at {} ({})",
                1e3 * light.candela,
                format_si(light.amperes, Unit::Ampere),
                light.doc
            ),
            light.source,
        )
        .fact(
            "brightest indicator",
            format!("{brightest} mcd"),
            assumed(cx, &META, "brightness_max"),
        )
        .input(format!("{reference}.forward_voltage"), forward.value)
        .input(format!("{reference}.luminous_intensity"), light.candela)
        .input(format!("{reference}.luminous_current"), light.amperes)
        .input("ohms", ohms)
        .input("brightness_max", brightest)
        .fix("a larger series resistor: 1 mA to 2 mA is enough for an indicator with a modern LED")
        .build();
    Some((millicandela, finding))
}

inventory::submit!(Registered(&Rate7));

#[cfg(test)]
mod tests {
    use super::Rate7;

    #[test]
    fn glaring_indicators() {
        // D1 red on 5 V with 150 Ω, 250 mcd; D3 red at an MCU pin with 100 Ω, 160 mcd. Right or not judged: D2 (as D1
        // with 2.2 kΩ), D4 (a dim green one with 150 Ω, 40 mcd), D5 (no part data), D6 (no resistor)
        let found = crate::testing::fingerprints(&Rate7, "rate-7_led_brightness");
        assert_eq!(found, ["RATE-7:part D1", "RATE-7:part D3"], "{found:?}");
    }
}
