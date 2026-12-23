//! `CLK-11` 32.768 kHz crystal with a CL or ESR the low-power oscillator cannot drive

use super::clk_10::low_speed;
use super::clk_accuracy::{clocked, data_max, stated_field};
use super::clk_parts::{Crystal, Stated, crystals, frequency, load};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{PartId, PinId, Provenance, Unit, Value};
use std::f64::consts::PI;

pub struct Clk11;

/// The setting that names the drive level
const DRIVE: &str = "drive";

static META: CheckMeta = CheckMeta {
    id: "CLK-11",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: DRIVE,
        default: 0.0,
        unit: "",
        doc: "the drive level the firmware sets the low-speed oscillator to, where it has several: highest, or lowest, which many parts start with",
        choices: &["highest", "lowest"],
    }],
};

/// The highest frequency of a low-speed crystal, Hz
const LOW_SPEED_MAX: f64 = 1e5;

/// The frequency of a low-speed crystal that states none, Hz
const WATCH_CRYSTAL: f64 = 32768.0;

/// A fraction of the limit that is rounding, not a value above it
const ROUNDING: f64 = 1e-6;

/// Fields that state a crystal's series resistance, lower case, letters only
const ESR_FIELDS: &[&str] = &["esr", "seriesresistance", "equivalentseriesresistance"];

impl Check for Clk11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The low-speed crystals whose load capacitance, series resistance or critical gain is above what the part
    /// data gives for the low-speed oscillator they are on. A figure that the crystal or the oscillator does not
    /// state is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        crystals(cx)
            .iter()
            .flat_map(|crystal| {
                clocked(cx, crystal)
                    .into_iter()
                    .filter_map(move |(part, pins)| judge(cx, crystal, part, &pins))
            })
            .collect()
    }
}

/// A figure of the crystal above the oscillator's
struct Excess {
    /// `load capacitance`
    what: &'static str,
    has: String,
    limit: String,
    source: Provenance,
}

/// The figure when both sides state it and the crystal's is above the limit
fn exceeds(
    what: &'static str,
    has: Option<f64>,
    limit: Option<Stated>,
    shown: fn(f64) -> String,
) -> Option<Excess> {
    let (has, limit) = has.zip(limit)?;
    (has > limit.value * (1.0 + ROUNDING)).then(|| Excess {
        what,
        has: shown(has),
        limit: shown(limit.value),
        source: limit.source,
    })
}

fn judge(cx: &Ctx, crystal: &Crystal, part: PartId, pins: &[PinId]) -> Option<Finding> {
    let hertz = match frequency(cx, crystal.part) {
        Some(stated) => stated.value,
        None if pins.iter().any(|p| low_speed(cx, *p)) => WATCH_CRYSTAL,
        None => return None,
    };
    if hertz > LOW_SPEED_MAX {
        return None;
    }
    let cl = load(cx, crystal.part);
    let esr = series_resistance(cx, crystal.part);
    // Without a stated shunt capacitance the gain comes out too low, never too high
    let shunt = data_max(cx, crystal.part, "cap_shunt");
    let gain = cl.as_ref().zip(esr.as_ref()).map(|(cl, esr)| {
        let farads = cl.value + shunt.as_ref().map_or(0.0, |s| s.value);
        4.0 * esr.value * (2.0 * PI * hertz * farads).powi(2)
    });
    let excess: Vec<Excess> = [
        exceeds(
            "load capacitance",
            cl.as_ref().map(|s| s.value),
            data_max(cx, part, "low_speed_cap_load"),
            |v| format_si(v, Unit::Farad),
        ),
        exceeds(
            "series resistance",
            esr.as_ref().map(|s| s.value),
            data_max(cx, part, "low_speed_esr"),
            |v| format_si(v, Unit::Ohm),
        ),
        exceeds("critical gain", gain, gain_limit(cx, part), microsiemens),
    ]
    .into_iter()
    .flatten()
    .collect();
    if excess.is_empty() {
        return None;
    }
    let crystal_name = &cx.board().part(crystal.part).designator;
    let name = &cx.board().part(part).designator;
    let each: Vec<String> = excess
        .iter()
        .map(|e| format!("{} of {} where it takes at most {}", e.what, e.has, e.limit))
        .collect();
    let mut finding = cx
        .finding(&META)
        .parts([crystal.part, part])
        .related_pins(pins.iter().copied())
        .message(format!(
            "crystal {crystal_name} is more than the low-speed oscillator of {name} at {} drives: {}; it may not start, or stop in the cold",
            pin_list(cx, pins),
            each.join(", ")
        ));
    for e in excess {
        finding = finding
            .fact(format!("{name} highest {}", e.what), &e.limit, e.source)
            .input(e.what, &e.has)
            .input(format!("{} limit", e.what), &e.limit);
    }
    for (what, stated, unit) in [
        ("CL", cl, Unit::Farad),
        ("ESR", esr, Unit::Ohm),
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
    Some(
        finding
            .fix("a crystal with a lower load capacitance or series resistance, or a higher drive level where the part has one")
            .build(),
    )
}

/// The series resistance a crystal states, ohms: a field for it, else the part database
pub(super) fn series_resistance(cx: &Ctx, part: PartId) -> Option<Stated> {
    let field = stated_field(cx, part, ESR_FIELDS).and_then(|(text, source)| {
        let quantity = Value::read(&text, Some(Unit::Ohm)).value.quantity()?;
        (quantity.unit == Unit::Ohm && quantity.value > 0.0).then_some(Stated {
            value: quantity.value,
            source,
        })
    });
    field.or_else(|| data_max(cx, part, "esr"))
}

/// The highest critical gain the low-speed oscillator of a part drives at the drive level set, siemens
fn gain_limit(cx: &Ctx, part: PartId) -> Option<Stated> {
    let highest = data_max(cx, part, "low_speed_gm_crit")?;
    if cx.choice(&META, DRIVE) == "highest" {
        return Some(highest);
    }
    let figures = &cx.part_data().get(part)?.data.figures;
    let lowest = figures.get("low_speed_gm_crit")?.min;
    Some(Stated {
        value: lowest.unwrap_or(highest.value),
        source: highest.source,
    })
}

/// `2.18 µA/V`
fn microsiemens(siemens: f64) -> String {
    format!("{} µA/V", (siemens * 1e8).round() / 100.0)
}

inventory::submit!(Registered(&Clk11));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with};

    const SHEET: &str = "clk-11_low_speed_crystal";

    #[test]
    fn heavy_low_speed_crystals() {
        // Y1 needs 2.18 µA/V of an oscillator that gives 1.5 µA/V, Y4 has 90 kΩ where 80 kΩ is the limit. Right or
        // not judged: Y2 (6 pF), Y3 (an oscillator that gives 2.7 µA/V), Y5 (states neither CL nor ESR)
        let found = fingerprints(&super::Clk11, SHEET);
        assert_eq!(
            found,
            ["CLK-11:part U1|part Y1", "CLK-11:part U4|part Y4"],
            "{found:?}"
        );
    }

    #[test]
    fn at_the_lowest_drive() {
        let mut opts = RunOptions::default();
        opts.config.set_text("CLK-11.drive", "lowest").unwrap();
        // 0.5 µA/V does not carry Y3 any more, 0.56 µA/V still not Y2
        let found = fingerprints_with(&super::Clk11, SHEET, &opts);
        assert_eq!(
            found,
            [
                "CLK-11:part U1|part Y1",
                "CLK-11:part U2|part Y2",
                "CLK-11:part U3|part Y3",
                "CLK-11:part U4|part Y4"
            ],
            "{found:?}"
        );
    }
}
