//! `IO-12` Output enable of a shift register, driver, mux or buffer without a pull to its disabled state

use super::io_levels::{
    Control, control, control_pins, level_name, on_level, phase, reset_level, when_open,
};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::WhenOpen;
use erc_model::{EcadPinType, Fact, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Io12;

static META: CheckMeta = CheckMeta {
    id: "IO-12",
    category: "IO",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Why an output enable is not at its disabled level
enum Cause {
    /// Nothing is on the net
    Open,
    /// Its drivers are off, and nothing pulls it
    Loose,
    /// Its drivers give it the enabled level from reset
    Driven(Fact<bool>),
    /// A resistor pulls it to the enabled level
    Pulled,
}

/// Whether an output enable is this check's: not a transceiver's (SER-11) or a
/// translator's (LVL-13), nor an oscillator's, which has an internal
/// pull unless its datasheet says otherwise
fn is_wanted(cx: &Ctx, pin: PinId, what: PinUse) -> bool {
    let class = cx.classes().get(cx.board().pin(pin).part);
    matches!(what, PinUse::OutputEnable { .. })
        && match class {
            PartClass::Transceiver { .. } | PartClass::Translator { .. } => false,
            PartClass::Oscillator => when_open(cx, pin) == Some(WhenOpen::Forbidden),
            c => !c.is_programmable(),
        }
}

/// A register with tri-state outputs: its outputs drive what it holds, which is random at power-up
fn is_register(cx: &Ctx, part: PartId) -> bool {
    let pins = cx.pins();
    let clocked = pins
        .of_part(cx.view(), part, |u| u == PinUse::ClockIn)
        .next()
        .is_some();
    clocked
        && cx
            .board()
            .part(part)
            .pins
            .iter()
            .any(|p| pins.drive(*p) == Some(Drive::Tristate))
}

/// The output enables on a net that are not held off, and why
fn live(cx: &Ctx, c: &Control, enables: Vec<PinId>) -> Option<(Vec<PinId>, Cause)> {
    let b = cx.board();
    let (cause, pins): (Cause, Vec<PinId>) = if c.held {
        return None;
    } else if c.up || c.down {
        // On any other part a pull to the enabled level is a default chosen on purpose
        let pulled_on = |p: &PinId| match on_level(cx, *p) {
            Some(true) => c.up && !c.down,
            Some(false) => c.down && !c.up,
            None => false,
        };
        let pins = enables
            .into_iter()
            .filter(|p| !c.loose.is_empty() && pulled_on(p) && is_register(cx, b.pin(*p).part))
            .collect();
        (Cause::Pulled, pins)
    } else if c.is_open() {
        let stated = |p: &PinId| when_open(cx, *p) == Some(WhenOpen::Forbidden);
        let plain =
            |p: &PinId| !b.pin(*p).no_connect && b.pin(*p).etype.get() == Some(&EcadPinType::Input);
        let pins = enables
            .into_iter()
            .filter(|p| stated(p) || plain(p))
            .collect();
        (Cause::Open, pins)
    } else if let Some(level) = reset_level(cx, &c.loose) {
        let pins = enables
            .into_iter()
            .filter(|p| on_level(cx, *p) == Some(level.value))
            .collect();
        (Cause::Driven(level), pins)
    } else {
        (Cause::Loose, enables)
    };
    (!pins.is_empty()).then_some((pins, cause))
}

/// The pull that turns all of the output enables off
fn fix(cx: &Ctx, pins: &[PinId]) -> &'static str {
    let on: BTreeSet<Option<bool>> = pins.iter().map(|p| on_level(cx, *p)).collect();
    match on.first() {
        Some(Some(true)) if on.len() == 1 => {
            "a pull-down that keeps the outputs off until firmware has set them up"
        }
        Some(Some(false)) if on.len() == 1 => {
            "a pull-up to the part's supply that keeps the outputs off until firmware has set them up"
        }
        _ => {
            "a pull to the disabled level that keeps the outputs off until firmware has set them up"
        }
    }
}

impl Check for Io12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets of output enables that nothing holds at the disabled level while their drivers are off. A pull to
    /// the enabled level counts against a register only, whose outputs are random until firmware loads it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, enables) in control_pins(cx, |pin, what| is_wanted(cx, pin, what)) {
            let c = control(cx, net, &enables);
            let Some((pins, cause)) = live(cx, &c, enables) else {
                continue;
            };
            let drivers = pin_list(cx, &c.loose);
            let when = phase(cx, &c.loose);
            let why = match &cause {
                Cause::Open => "nothing sets its level, it floats at all times".to_owned(),
                Cause::Loose => format!(
                    "only {drivers} drives it and nothing pulls it, so its level is undefined {when}"
                ),
                Cause::Driven(l) => format!(
                    "{drivers} holds it {}, the enabled level, {when}",
                    level_name(l.value)
                ),
                Cause::Pulled => format!("a resistor pulls it to the enabled level {when}"),
            };
            let parts: BTreeSet<PartId> = pins.iter().map(|p| b.pin(*p).part).collect();
            let names = designators(cx, parts.iter().copied());
            let effect = if parts.iter().all(|p| is_register(cx, *p)) {
                format!("the outputs of {names} then drive the random content of the registers")
            } else {
                format!("the outputs of {names} may then drive")
            };
            let mut f = cx
                .finding(&META)
                .net(net)
                .pins(pins.iter().copied())
                .related_pins(c.loose.iter().copied())
                .message(format!(
                    "{} on {}: {why}; {effect}",
                    pin_list(cx, &pins),
                    b.net(net).name
                ))
                .fix(fix(cx, &pins));
            for pin in &pins {
                if let Some(what) = cx.pins().get(*pin).and_then(|p| p.what.as_ref())
                    && let Some(on) = what.value.runs_high()
                {
                    let text = format!("output enable, on when {}", level_name(on));
                    f = f.fact(b.pin_name(*pin), text, what.source.clone());
                }
            }
            if let Cause::Driven(l) = cause {
                f = f.fact("driver in reset", level_name(l.value), l.source);
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Io12));

#[cfg(test)]
mod tests {
    #[test]
    fn output_enables_not_held_off() {
        let found = crate::testing::fingerprints(&super::Io12, "io-12_output_enables");
        assert_eq!(
            found,
            [
                "IO-12:net /OE_BUF|pin U7.1",
                "IO-12:net /OE_NO_PULL|pin U2.13|pin U3.13",
                "IO-12:net /OE_OPEN|pin U9.1",
                "IO-12:net /OE_PULLED_ON|pin U4.13",
                "IO-12:net /OE_RESET_LOW|pin U6.13"
            ],
            "{found:?}"
        );
    }
}
