//! `CLK-10` Crystal frequency outside the range the part's oscillator supports

use super::clk_parts::{Crystal, crystals, frequency};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::{PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Clk10;

static META: CheckMeta = CheckMeta {
    id: "CLK-10",
    category: "CLK",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// A fraction of the limit that is rounding, not a frequency outside the range
const ROUNDING: f64 = 1e-6;

/// Marks of a second, 32 kHz oscillator's pins: the range in the part data is the main oscillator's
const LOW_SPEED: &[&str] = &[
    "OSC32", "XTAL32", "XIN32", "XOUT32", "X32", "32K", "LFX", "LSE", "RTC", "XL1", "XL2",
];

impl Check for Clk10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A crystal on the oscillator pins of a part whose data gives the crystal frequencies it takes, at a
    /// frequency outside them. The pins of a second, 32 kHz oscillator are left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        crystals(cx)
            .iter()
            .flat_map(|crystal| judge(cx, crystal))
            .collect()
    }
}

fn judge(cx: &Ctx, crystal: &Crystal) -> Vec<Finding> {
    let b = cx.board();
    let Some(frequency) = frequency(cx, crystal.part) else {
        return Vec::new();
    };
    let mut oscillators: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for pin in crystal.nets.iter().flat_map(|n| net_pins(b, *n)) {
        let what = cx.pins().what(pin);
        if matches!(what, Some(PinUse::CrystalIn | PinUse::CrystalOut)) {
            oscillators.entry(b.pin(pin).part).or_default().push(pin);
        }
    }
    let mut out = Vec::new();
    for (part, pins) in oscillators {
        if pins.iter().any(|p| low_speed(cx, *p)) {
            continue;
        }
        let Some(entry) = cx.part_data().get(part) else {
            continue;
        };
        let Some(range) = entry.data.figures.get("frequency_in") else {
            continue;
        };
        let hertz = |v: f64| format_si(v, Unit::Hertz);
        let limit = match (range.min, range.max) {
            (Some(min), _) if frequency.value < min * (1.0 - ROUNDING) => {
                format!("at least {}", hertz(min))
            }
            (_, Some(max)) if frequency.value > max * (1.0 + ROUNDING) => {
                format!("at most {}", hertz(max))
            }
            _ => continue,
        };
        let crystal_name = &b.part(crystal.part).designator;
        let name = &b.part(part).designator;
        out.push(
            cx.finding(&META)
                .parts([crystal.part, part])
                .related_pins(pins.iter().copied())
                .message(format!(
                    "crystal {crystal_name} is {}, but the oscillator of {name} at {} takes {limit}: it may never start",
                    hertz(frequency.value),
                    pin_list(cx, &pins)
                ))
                .fact(
                    format!("{crystal_name} frequency"),
                    hertz(frequency.value),
                    frequency.source.clone(),
                )
                .fact(
                    format!("{name} crystal frequency"),
                    format!("{limit} ({})", range.doc),
                    Provenance::PartDb {
                        file: entry.file.clone(),
                        entry: entry.entry.clone(),
                    },
                )
                .input("frequency", frequency.value)
                .input("limit", &limit)
                .fix("a crystal inside the range; make an odd frequency with the PLL")
                .build(),
        );
    }
    out
}

/// Whether a name has the mark of a 32 kHz oscillator. `XTAL32M` and `XOSC32M` are 32 MHz ones.
fn is_low_speed_name(name: &str) -> bool {
    let name = name.to_uppercase();
    LOW_SPEED.iter().any(|mark| {
        name.match_indices(mark)
            .any(|(at, _)| !name[at + mark.len()..].starts_with('M'))
    })
}

/// Whether a pin is a second, 32 kHz oscillator's, by its name or the vendor's names of its signals
pub(super) fn low_speed(cx: &Ctx, pin: PinId) -> bool {
    is_low_speed_name(&cx.board().pin(pin).name)
        || cx
            .mcu_pins()
            .pins
            .get(&pin)
            .is_some_and(|m| m.signals.iter().any(|s| is_low_speed_name(&s.signal)))
}

inventory::submit!(Registered(&Clk10));

#[cfg(test)]
mod tests {
    use super::is_low_speed_name;

    #[test]
    fn low_speed_names() {
        for name in [
            "PC14-OSC32_IN",
            "XTAL_32K_P",
            "XTAL32K_N",
            "XIN32",
            "LFXTAL_P",
        ] {
            assert!(is_low_speed_name(name), "{name}");
        }
        for name in ["XTAL32M_P", "XOSC32M_Q1", "XIN", "OSC_IN"] {
            assert!(!is_low_speed_name(name), "{name}");
        }
    }

    #[test]
    fn frequencies_out_of_range() {
        // Y1 54 MHz and Y3 32.768 kHz on an oscillator for 1 to 15 MHz. Right or not judged: Y2 (12 MHz), Y4 (on the
        // 32 kHz oscillator), Y5 (no data for its MCU)
        let found = crate::testing::fingerprints(&super::Clk10, "clk-10_crystal_frequency");
        assert_eq!(
            found,
            ["CLK-10:part U1|part Y1", "CLK-10:part U3|part Y3"],
            "{found:?}"
        );
    }
}
