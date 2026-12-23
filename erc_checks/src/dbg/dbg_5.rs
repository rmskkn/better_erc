//! `DBG-5` No error flag LEDs when flags aren't routed to IOs

use super::named_pins;
use crate::meta::*;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::PinFunction;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::class::RegulatorKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Dbg5;

static META: CheckMeta = CheckMeta {
    id: "DBG-5",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

impl Check for Dbg5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts with a fault output, or a charger's status output, that is open or goes to nothing but resistors
    /// and capacitors. A part on an I2C or SPI bus tells its faults there; the power-good output of a regulator is
    /// left out, since its rail shows the same.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|p| {
                let class = cx.classes().get(*p);
                class.is_ic() && !class.is_programmable() && !on_bus(cx, *p)
            })
            .filter_map(|part| {
                let flags: Vec<PinId> = cx
                    .board()
                    .part(part)
                    .pins
                    .iter()
                    .copied()
                    .filter(|p| is_flag(cx, *p))
                    .collect();
                let heard = flags.iter().any(|p| heard(cx, *p));
                (!flags.is_empty() && !heard).then(|| silent(cx, part, &flags))
            })
            .collect()
    }
}

fn silent(cx: &Ctx, part: PartId, flags: &[PinId]) -> Finding {
    let designator = &cx.board().part(part).designator;
    let (when, them) = if is_charger(cx, part) {
        (format!("{designator} stops charging"), "status")
    } else {
        (format!("{designator} trips"), "fault")
    };
    let verb = if flags.len() == 1 { "reaches" } else { "reach" };
    let f = cx
        .finding(&META)
        .part(part)
        .pins(flags.iter().copied())
        .message(format!(
            "{} {verb} no GPIO, LED, connector or test point: when {when}, nothing on the board shows it",
            pin_list(cx, flags)
        ))
        .fix("a GPIO; without a free one, an LED with its resistor from the rail, or at least a test point with a pull-up");
    flags
        .iter()
        .fold(f, |f, p| {
            let source = cx.pins().get(*p).and_then(|m| m.what.as_ref());
            match source {
                Some(what) => f.fact(
                    cx.board().pin_name(*p),
                    format!("{them} output"),
                    what.source.clone(),
                ),
                None => f,
            }
        })
        .build()
}

/// Whether a controller reads the part's state over a data bus
fn on_bus(cx: &Ctx, part: PartId) -> bool {
    named_pins(cx, part).into_iter().any(|(pin, f)| {
        matches!(
            f.function,
            PinFunction::I2cSda | PinFunction::SpiMiso | PinFunction::SpiMosi
        ) && connected(cx, pin).is_some()
    })
}

fn is_charger(cx: &Ctx, part: PartId) -> bool {
    cx.classes().is(
        part,
        PartClass::Regulator {
            kind: Some(RegulatorKind::Charger),
        },
    )
}

/// The words that name a fault output
const FAULTS: &[&str] = &["FAULT", "FLT", "FLG", "FLAG", "OC", "ERR", "ERROR"];

/// Whether a pin tells of a fault, or of a charger's state: by its name, where the pin model does not say it is
/// something else
fn is_flag(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    let what = cx.pins().what(pin);
    let drive = cx.pins().drive(pin);
    if drive == Some(Drive::Input) {
        return false;
    }
    let named = |words: &[&str]| {
        words_of(&p.name)
            .iter()
            .any(|w| words.contains(&w.as_str()))
    };
    match what {
        Some(PinUse::Interrupt) => named(FAULTS),
        Some(PinUse::PowerGood) => is_charger(cx, p.part),
        None => {
            matches!(
                drive,
                Some(Drive::OpenDrain | Drive::OpenSource | Drive::PushPull)
            ) && is_charger(cx, p.part)
                && named(&["CHG", "STAT"])
        }
        _ => false,
    }
}

/// The words of a pin name, upper case, without a number at the end and the mark of an active-low signal: `~{FLT}`,
/// `nFAULT`, `FLTB`, `nFLTB`, `FAULT_N` and `STAT2`
fn words_of(name: &str) -> Vec<String> {
    name.to_uppercase()
        .replace("~{", "")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .map(|w| {
            let bare = w.strip_prefix('N').unwrap_or(w);
            bare.strip_suffix(['N', 'B']).unwrap_or(bare).to_owned()
        })
        .collect()
}

/// Whether anything can tell the level of a flag: a part other than a resistor, capacitor or another flag on its net,
/// or behind resistors and jumpers on it, fitted or not. A flag tied to a rail or ground counts as decided.
fn heard(cx: &Ctx, flag: PinId) -> bool {
    let b = cx.board();
    let Some(start) = b.pin(flag).net else {
        return false;
    };
    if cx.power().is_power_net(start) {
        return true;
    }
    let mut seen: BTreeSet<NetId> = BTreeSet::from([start]);
    let mut open = vec![start];
    while let Some(net) = open.pop() {
        for pin in net_pins(b, net).filter(|p| *p != flag && !is_flag(cx, *p)) {
            let part = b.pin(pin).part;
            let class = cx.classes().get(part);
            if class.is_capacitor() {
                continue;
            }
            if !class.is_resistor() && !class.is_dc_tie() {
                return true;
            }
            let pins = &b.part(part).pins;
            // Which resistor of an array the flag is on stays open
            if pins.len() != 2 {
                return true;
            }
            let far = pins
                .iter()
                .find(|p| **p != pin)
                .and_then(|p| b.pin(*p).net)
                .filter(|n| !cx.power().is_power_net(*n));
            if let Some(far) = far
                && seen.insert(far)
            {
                open.push(far);
            }
        }
    }
    false
}

inventory::submit!(Registered(&Dbg5));

#[cfg(test)]
mod tests {
    #[test]
    fn flag_words() {
        for name in [
            "~{FLT}", "nFAULT", "FLTB", "nFLTB", "FAULT_N", "FLG#", "FAULT1",
        ] {
            let words = super::words_of(name);
            assert!(
                words
                    .iter()
                    .any(|w| ["FAULT", "FLT", "FLG"].contains(&w.as_str())),
                "{name}: {words:?}"
            );
        }
    }

    #[test]
    fn silent_flags() {
        let found = crate::testing::fingerprints(&super::Dbg5, "dbg-5_silent_flags");
        assert_eq!(
            found,
            [
                "DBG-5:part U1|pin U1.4",
                "DBG-5:part U20|pin U20.5",
                "DBG-5:part U22|pin U22.5",
                "DBG-5:part U2|pin U2.4",
                "DBG-5:part U8|pin U8.4|pin U8.5",
            ],
            "{found:?}"
        );
    }
}
