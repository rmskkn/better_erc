//! `LAY-25` Hot parts next to oscillators, references, ADCs or temperature sensors

use super::{NM_PER_MM, distance};
use crate::losses::{Stated, about, assumed, output_current, series_current};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::layout::{Layout, Pt};
use erc_model::{PartClass, PartId, Provenance, Unit};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

pub struct Lay25;

static META: CheckMeta = CheckMeta {
    id: "LAY-25",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Layout,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rise",
            default: 5.0,
            unit: "°C",
            doc: "how much a hot part may warm the board at an oscillator, a crystal, a reference or an ADC",
            choices: &[],
        },
        Param {
            name: "sensor_rise",
            default: 1.0,
            unit: "°C",
            doc: "how much a hot part may warm the board at a temperature sensor",
            choices: &[],
        },
        Param {
            name: "copper",
            default: 70.0,
            unit: "µm",
            doc: "the thickness of all copper that spreads the heat, together: two full layers of 35 µm",
            choices: &[],
        },
    ],
};

/// The figures of TI's application note AN-2020, table 1: 1 cm² of 35 µm copper has 71.4 °C/W from edge to edge, and
/// 1 cm² of a board's surface gives 1 mW/°C to still air
const SHEET_C_PER_W: f64 = 71.4;
const SHEET_COPPER_UM: f64 = 35.0;
const AIR_W_PER_CM2_C: f64 = 0.001;
const MM_PER_CM: f64 = 10.0;

/// The step and the end of the sum for K0, whose terms fall faster than e^-x·cosh(t)
const K0_STEP: f64 = 0.05;
const K0_EXPONENT_MAX: f64 = 40.0;

/// Nearer than this to the middle of the hot part the board is as warm as at this distance, mm
const NEAREST_MM: f64 = 1.0;

/// The modified Bessel function K0 for x > 0: the sum of its integral of e^(-x·cosh t) over t from 0 on, which is exact
/// to many digits as the terms fall off so fast
fn bessel_k0(x: f64) -> f64 {
    let mut sum = 0.5 * (-x).exp();
    let mut t = K0_STEP;
    loop {
        let exponent = x * t.cosh();
        if exponent.is_nan() || exponent > K0_EXPONENT_MAX {
            return sum * K0_STEP;
        }
        sum += (-exponent).exp();
        t += K0_STEP;
    }
}

/// How much warmer than far away a board is at a distance from a part that heats it, °C for each watt. The heat spreads
/// in the copper and leaves both faces to still air.
fn rise_per_watt(mm: f64, copper_um: f64) -> f64 {
    let sheet = SHEET_C_PER_W * SHEET_COPPER_UM / copper_um;
    let decay = (2.0 * AIR_W_PER_CM2_C * sheet).sqrt();
    sheet / TAU * bessel_k0(mm.max(NEAREST_MM) / MM_PER_CM * decay)
}

/// A part that turns power into heat
struct Hot {
    part: PartId,
    watts: f64,
    load: Stated,
    /// The voltages it rests on, with their names and sources
    volts: Vec<(String, f64, Provenance)>,
}

/// The linear regulators, and the resistors in series with a supply, with a current the project states
fn hot_parts(cx: &Ctx) -> Vec<Hot> {
    let tree = cx.power_tree();
    let b = cx.board();
    let mut out = Vec::new();
    for c in &tree.converters {
        if c.kind != ConverterKind::Linear {
            continue;
        }
        let (Some(input), Some(output)) = (c.power_input, c.output) else {
            continue;
        };
        let (Some(from), Some(made)) = (tree.voltage(input), tree.voltage(output)) else {
            continue;
        };
        let drop = from.value.0.nominal - made.value.0.nominal;
        if let Some(load) = output_current(cx, c.part, output).filter(|_| drop > 0.0) {
            out.push(Hot {
                part: c.part,
                watts: drop * load.amperes,
                load,
                volts: [(input, from), (output, made)]
                    .map(|(net, fact)| {
                        (
                            format!("{} voltage", b.net(net).name),
                            fact.value.0.nominal,
                            fact.source.clone(),
                        )
                    })
                    .to_vec(),
            });
        }
    }
    for part in cx.components().filter(|p| cx.fitted(*p)) {
        if !cx.classes().get(part).is_resistor() {
            continue;
        }
        let ohms = cx.values().get(part).value.filter(|v| *v > 0.0);
        if let Some((ohms, through)) = ohms.zip(series_current(cx, part)) {
            let amperes = through.stated.amperes;
            out.push(Hot {
                part,
                watts: amperes * amperes * ohms,
                load: through.stated,
                volts: Vec::new(),
            });
        }
    }
    out
}

/// What makes a part mind the heat
#[derive(Clone, Copy, PartialEq, Eq)]
enum Minds {
    Crystal,
    Oscillator,
    Reference,
    Adc,
    TemperatureSensor,
}

impl Minds {
    fn name(self) -> &'static str {
        match self {
            Minds::Crystal => "crystal",
            Minds::Oscillator => "oscillator",
            Minds::Reference => "voltage reference",
            Minds::Adc => "ADC",
            Minds::TemperatureSensor => "temperature sensor",
        }
    }

    /// By class, and an IC by what its description calls it before it goes into what it has inside
    fn of(cx: &Ctx, part: PartId) -> Option<Minds> {
        match cx.classes().get(part) {
            PartClass::Crystal => return Some(Minds::Crystal),
            PartClass::Oscillator => return Some(Minds::Oscillator),
            PartClass::Ic => {}
            _ => return None,
        }
        let p = cx.board().part(part);
        let symbol = p.symbol.map(|s| &cx.board().symbols[s.index()]);
        let texts = [
            p.field("Description").unwrap_or(""),
            symbol.map_or("", |s| s.description.as_str()),
        ];
        texts.into_iter().find_map(described)
    }
}

/// What a description calls an IC, by its words before `with`, `integrated` and the like
fn described(text: &str) -> Option<Minds> {
    let text = text.to_lowercase().replace(['-', '/'], " ");
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .take_while(|w| {
            !matches!(
                *w,
                "with" | "integrated" | "internal" | "including" | "for" | "built"
            )
        })
        .collect();
    let has = |phrase: &[&str]| words.windows(phrase.len()).any(|w| w == phrase);
    if has(&["temperature", "sensor"]) || has(&["thermometer"]) {
        Some(Minds::TemperatureSensor)
    } else if has(&["voltage", "reference"]) {
        Some(Minds::Reference)
    } else if has(&["adc"]) || has(&["analog", "to", "digital", "converter"]) {
        Some(Minds::Adc)
    } else {
        None
    }
}

/// The middle of a part's pads
fn middle(layout: &Layout, part: PartId) -> Option<Pt> {
    let footprint = layout.footprints.iter().find(|f| f.part == Some(part))?;
    let pads = footprint.pads.iter().map(|id| layout.pad(*id).at);
    Some(draw_check::Rect::around(pads)?.center())
}

/// A part that a hot one warms
struct Warmed {
    part: PartId,
    minds: Minds,
    /// nm
    away: f64,
    /// °C
    rise: f64,
}

fn finding(cx: &Ctx, layout: &Layout, hot: &Hot, warmed: &[Warmed], copper_um: f64) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let who = &b.part(hot.part).designator;
    let said: Vec<String> = warmed
        .iter()
        .map(|w| {
            format!(
                "the {} {}, {} away, by about {:.1} °C",
                w.minds.name(),
                b.part(w.part).designator,
                u.len((w.away / 1e5).round() as i64 * 100_000),
                w.rise
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(hot.part)
        .related_parts(warmed.iter().map(|w| w.part))
        .message(format!(
            "{who} turns up to {} into heat at the {} and warms the board at {}",
            about(hot.watts, Unit::Watt),
            hot.load.describe(cx),
            and_list(&said)
        ))
        .fact(
            "positions",
            "middle to middle",
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact(
            "copper that spreads the heat",
            format!("{copper_um} µm"),
            assumed(cx, &META, "copper"),
        )
        .input("heat", format!("{:.2e}", hot.watts));
    for (name, volts, source) in &hot.volts {
        f = f.fact(name.as_str(), format_si(*volts, Unit::Volt), source.clone());
    }
    let limits: BTreeMap<&str, f64> = warmed
        .iter()
        .map(|w| {
            let name = limit(w.minds);
            (name, cx.param(&META, name))
        })
        .collect();
    for (name, degrees) in limits {
        f = f.fact(
            name,
            format!("at most {degrees} °C"),
            cx.param_source(&META, name),
        );
    }
    hot.load
        .state(cx, f)
        .fix("more distance, a slot or a gap in the pours between them, or less heat: a switching regulator, a lower input voltage")
        .build()
}

/// The parameter with the highest rise a part may see
fn limit(minds: Minds) -> &'static str {
    match minds {
        Minds::TemperatureSensor => "sensor_rise",
        _ => "rise",
    }
}

impl Check for Lay25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The linear regulators and series resistors whose heat follows from a stated current, each with the crystals,
    /// oscillators, references, ADCs and temperature sensors where they warm the board more than `rise` or
    /// `sensor_rise`: the heat spreads evenly in `copper` and leaves both faces of a large board to still air
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let copper_um = cx.param(&META, "copper").max(1.0);
        let minding: Vec<(PartId, Minds, Pt)> = cx
            .components()
            .filter(|p| cx.fitted(*p))
            .filter_map(|p| Some((p, Minds::of(cx, p)?, middle(layout, p)?)))
            .collect();
        let mut out = Vec::new();
        for hot in hot_parts(cx) {
            let Some(from) = middle(layout, hot.part) else {
                continue;
            };
            let mut warmed: Vec<Warmed> = minding
                .iter()
                .filter(|(part, _, _)| *part != hot.part)
                .map(|(part, minds, at)| {
                    let away = distance(from, *at);
                    Warmed {
                        part: *part,
                        minds: *minds,
                        away,
                        rise: hot.watts * rise_per_watt(away / NM_PER_MM, copper_um),
                    }
                })
                .filter(|w| w.rise > cx.param(&META, limit(w.minds)))
                .collect();
            warmed.sort_by(|a, b| a.away.total_cmp(&b.away));
            if !warmed.is_empty() {
                out.push(finding(cx, layout, &hot, &warmed, copper_um));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay25));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints_with, with_project};

    #[test]
    fn heat_in_a_board() {
        // Known values of K0
        assert!((bessel_k0(0.1) - 2.4271).abs() < 1e-4);
        assert!((bessel_k0(1.0) - 0.4210).abs() < 1e-4);
        assert!((rise_per_watt(5.0, 70.0) - 12.2).abs() < 0.1);
        assert!(rise_per_watt(5.0, 35.0) > rise_per_watt(5.0, 70.0));
    }

    #[test]
    fn what_descriptions_say() {
        for (text, minds) in [
            (
                "Digital temperature sensor, I2C",
                Some("temperature sensor"),
            ),
            (
                "Precision Voltage Reference, 2.5V",
                Some("voltage reference"),
            ),
            ("16-bit analog-to-digital converter", Some("ADC")),
            ("DAC with internal voltage reference", None),
            ("Fan controller for a temperature sensor", None),
        ] {
            assert_eq!(described(text).map(Minds::name), minds, "{text}");
        }
    }

    // U1 burns 0.85 W: 6 mm from the temperature sensor U2 and 6 mm from the crystal Y1. Right: Y2, 60 mm away, and U4, a
    // second sensor beside U3, a regulator with no stated current
    #[test]
    fn parts_beside_a_hot_regulator() {
        const SCHEMATIC: &str = "lay-25_hot_neighbours";
        let found = fingerprints_with(&Lay25, SCHEMATIC, &with_project(SCHEMATIC));
        assert_eq!(found, ["LAY-25:part U1"], "{found:?}");
    }
}
