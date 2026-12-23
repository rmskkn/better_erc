//! `CLK-9` Crystal ESR and drive level vs the oscillator

use super::clk_10::low_speed;
use super::clk_11::series_resistance;
use super::clk_accuracy::{clocked, data_max};
use super::clk_parts::{Crystal, Stated, crystals, frequency, load};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{PartId, PinId, Provenance, Unit};
use std::f64::consts::PI;

pub struct Clk9;

/// The setting for the lowest gain margin
const MARGIN: &str = "gain_margin_min";

static META: CheckMeta = CheckMeta {
    id: "CLK-9",
    category: "CLK",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: MARGIN,
        default: 5.0,
        unit: "",
        doc: "lowest ratio of the oscillator's transconductance to the critical gain of its crystal, for an oscillator whose datasheet states no highest critical gain (ST AN2867 section 3.4)",
        choices: &[],
    }],
};

/// The highest frequency of a low-speed crystal, Hz: those are `CLK-11`'s
const LOW_SPEED_MAX: f64 = 1e5;

/// A fraction of the limit that is rounding, not a value above it
const ROUNDING: f64 = 1e-6;

impl Check for Clk9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The crystals on a main oscillator whose critical gain, with the resistor in series with them, is above what
    /// the part data gives for the oscillator, and those without the series resistor its maker asks for. A figure
    /// that the crystal or the oscillator does not state is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        crystals(cx)
            .iter()
            .flat_map(|crystal| {
                clocked(cx, crystal)
                    .into_iter()
                    .filter(move |(_, pins)| !pins.iter().any(|p| low_speed(cx, *p)))
                    .flat_map(move |(part, pins)| {
                        let on = Oscillator {
                            crystal,
                            part,
                            pins,
                        };
                        [too_heavy(cx, &on), overdriven(cx, &on)]
                    })
            })
            .flatten()
            .collect()
    }
}

/// A crystal on the oscillator of a part
struct Oscillator<'a> {
    crystal: &'a Crystal,
    part: PartId,
    /// The part's pins on the crystal's own nets
    pins: Vec<PinId>,
}

impl Oscillator<'_> {
    /// The resistor between the crystal and a pin of the part, with its value when that reads
    fn series(&self, cx: &Ctx) -> Option<(PartId, Option<f64>)> {
        let b = cx.board();
        self.crystal
            .nets
            .iter()
            .filter(|net| !self.pins.iter().any(|p| b.pin(*p).net == Some(**net)))
            .flat_map(|net| cx.conduction().edges_at(*net).map(move |edge| (*net, edge)))
            .find_map(|(net, edge)| {
                let Element::Resistor(ohms) = edge.element else {
                    return None;
                };
                net_pins(b, edge.far(net))
                    .any(|p| b.pin(p).part == self.part)
                    .then_some((edge.part, ohms))
            })
    }
}

/// The crystal's critical gain above what the oscillator starts
fn too_heavy(cx: &Ctx, on: &Oscillator) -> Option<Finding> {
    let crystal = on.crystal.part;
    let hertz = frequency(cx, crystal)?;
    if hertz.value <= LOW_SPEED_MAX {
        return None;
    }
    let cl = load(cx, crystal)?;
    let esr = series_resistance(cx, crystal)?;
    let margin = cx.param(&META, MARGIN);
    let (limit, basis) = match data_max(cx, on.part, "osc_gm_crit") {
        Some(limit) => (limit, String::new()),
        None => {
            let gm = figure(cx, on.part, "osc_gm", |f| f.min)?;
            let basis = format!(", {} over a margin of {margin}", millisiemens(gm.value));
            let limit = Stated {
                value: gm.value / margin,
                source: gm.source,
            };
            (limit, basis)
        }
    };
    let series = on.series(cx);
    let extra = match series {
        Some((_, ohms)) => ohms?,
        None => 0.0,
    };
    // Without a stated shunt capacitance the gain comes out too low, never too high
    let shunt = data_max(cx, crystal, "cap_shunt");
    let farads = cl.value + shunt.as_ref().map_or(0.0, |s| s.value);
    let gain = 4.0 * (esr.value + extra) * (2.0 * PI * hertz.value * farads).powi(2);
    if gain <= limit.value * (1.0 + ROUNDING) {
        return None;
    }
    let b = cx.board();
    let crystal_name = &b.part(crystal).designator;
    let name = &b.part(on.part).designator;
    let with = series.map_or_else(String::new, |(part, _)| {
        format!(
            " with {} of {} in series",
            b.part(part).designator,
            format_si(extra, Unit::Ohm)
        )
    });
    let mut finding = cx
        .finding(&META)
        .parts([crystal, on.part])
        .related_pins(on.pins.iter().copied())
        .related_parts(series.map(|(part, _)| part))
        .message(format!(
            "crystal {crystal_name}{with} needs a gain of {} from the oscillator of {name} at {}, which is sure to start only {}{basis}: it may start on the bench and not in production or in the cold",
            millisiemens(gain),
            pin_list(cx, &on.pins),
            millisiemens(limit.value),
        ))
        .fact(
            format!("{name} highest critical gain"),
            millisiemens(limit.value),
            limit.source,
        )
        .input("critical gain", millisiemens(gain))
        .input("critical gain limit", millisiemens(limit.value));
    for (what, stated, unit) in [
        ("frequency", Some(hertz), Unit::Hertz),
        ("CL", Some(cl), Unit::Farad),
        ("ESR", Some(esr), Unit::Ohm),
        ("C0", shunt, Unit::Farad),
    ] {
        if let Some(stated) = stated {
            finding = finding.fact(
                format!("{crystal_name} {what}"),
                format_si(stated.value, unit),
                stated.source,
            );
        }
    }
    let fix = if extra > 0.0 {
        "a smaller series resistor, or a crystal with a lower load capacitance or series resistance"
    } else {
        "a crystal with a lower load capacitance or series resistance"
    };
    Some(finding.fix(fix).build())
}

/// The crystal wired straight to an oscillator output whose maker asks for a series resistor
fn overdriven(cx: &Ctx, on: &Oscillator) -> Option<Finding> {
    let asked = figure(cx, on.part, "osc_series_resistor", |f| f.typ)?;
    let crystal = on.crystal.part;
    if frequency(cx, crystal).is_some_and(|f| f.value <= LOW_SPEED_MAX) {
        return None;
    }
    let output = on
        .pins
        .iter()
        .copied()
        .find(|p| cx.pins().what(*p) == Some(PinUse::CrystalOut))?;
    let b = cx.board();
    let crystal_name = &b.part(crystal).designator;
    let name = &b.part(on.part).designator;
    let ohms = format_si(asked.value, Unit::Ohm);
    Some(
        cx.finding(&META)
            .parts([crystal, on.part])
            .key("series resistor")
            .related_pins([output])
            .message(format!(
                "crystal {crystal_name} is wired straight to the oscillator output of {name} at {}, whose maker asks for about {ohms} in series: the crystal may be driven above its rated level, age fast and fail",
                pin_list(cx, &[output]),
            ))
            .fact(format!("{name} series resistor"), &ohms, asked.source)
            .input("series resistor", "none")
            .input("series resistor asked for", &ohms)
            .fix(format!(
                "{ohms} between the output and the crystal with its load capacitor, less at a lower supply voltage"
            ))
            .build(),
    )
}

/// One value of a figure of the part, and its entry
fn figure(cx: &Ctx, part: PartId, key: &str, pick: fn(&Figure) -> Option<f64>) -> Option<Stated> {
    let entry = cx.part_data().get(part)?;
    Some(Stated {
        value: pick(entry.data.figures.get(key)?)?,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// `2.09 mA/V`
fn millisiemens(siemens: f64) -> String {
    format!("{} mA/V", (siemens * 1e5).round() / 100.0)
}

inventory::submit!(Registered(&Clk9));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with};

    const SHEET: &str = "clk-9_heavy_crystal";

    #[test]
    fn heavy_and_overdriven_crystals() {
        // Y1 needs 2.09 mA/V of an oscillator that gives 1.5 mA/V, Y3 with its 1 kΩ far more, Y5 lacks the resistor
        // that the maker of U5 asks for. Right or not judged: Y2 (0.61 mA/V), Y4 (1 kΩ on an oscillator with
        // 25 mA/V), Y6 (has the resistor), Y7 (states no ESR)
        let found = fingerprints(&super::Clk9, SHEET);
        assert_eq!(
            found,
            [
                "CLK-9:part U1|part Y1",
                "CLK-9:part U3|part Y3",
                "CLK-9:part U5|part Y5"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_wider_margin() {
        let mut opts = RunOptions::default();
        opts.config.set_text("CLK-9.gain_margin_min", "30").unwrap();
        // 25 mA/V over 30 is 0.83 mA/V: Y4 needs 1.09 mA/V
        let found = fingerprints_with(&super::Clk9, SHEET, &opts);
        assert!(
            found.contains(&"CLK-9:part U4|part Y4".to_owned()),
            "{found:?}"
        );
    }
}
