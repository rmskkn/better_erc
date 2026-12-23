//! `RAIL-24` Regulator EN pin floating on a part without an internal pull

use super::enable_net::{ControlNet, converter_pins, forbidden};
use super::pin_list;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::{ResetState, WhenOpen};
use erc_model::{Fact, PinId};

pub struct Rail24;

static META: CheckMeta = CheckMeta {
    id: "RAIL-24",
    category: "RAIL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rail24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The enable pins of converters and load switches whose data forbids an open pin and states no internal pull,
    /// with nothing on the net that sets a level, only drivers that are off from power-up until firmware runs, or
    /// only transistors and open-drain outputs that pull it low
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for pin in converter_pins(cx, PinUse::is_enable) {
            let Some(data) = cx.pins().get(pin) else {
                continue;
            };
            let Some(open) = data
                .when_open
                .as_ref()
                .filter(|o| o.value == WhenOpen::Forbidden && data.pull.is_none())
            else {
                continue;
            };
            let net = ControlNet::of(cx, pin);
            if net.as_ref().is_none_or(ControlNet::floating) {
                out.push(finding(cx, pin, open, &[], &[]));
            } else if let Some(net) = net {
                if net.held_by_none()
                    && let Some(states) = off_at_reset(cx, &net.drivers)
                {
                    out.push(finding(cx, pin, open, &states, &[]));
                } else if net.only_pulled_low() && net.sinks.iter().all(|p| lets_go(cx, *p)) {
                    let sinks: Vec<PinId> = net.sinks.into_iter().collect();
                    out.push(finding(cx, pin, open, &[], &sinks));
                }
            }
        }
        out
    }
}

/// The states of the drivers from power-up until firmware sets them, when none of them holds the net
fn off_at_reset<'c>(cx: &'c Ctx, drivers: &[PinId]) -> Option<Vec<(PinId, &'c Fact<ResetState>)>> {
    drivers
        .iter()
        .map(|p| {
            let state = cx.pins().get(*p)?.reset.as_ref()?;
            matches!(state.value, ResetState::HighZ | ResetState::Analog).then_some((*p, state))
        })
        .collect()
}

/// Whether a pin that pulls an enable low leaves it open otherwise, and no other check asks for its pull-up: buttons
/// are `IO-8`'s, power-good outputs `RAIL-14`'s and interrupts `IO-15`'s
fn lets_go(cx: &Ctx, pin: PinId) -> bool {
    if cx.classes().get(cx.board().pin(pin).part).is_transistor() {
        return true;
    }
    !matches!(
        cx.pins().what(pin),
        Some(PinUse::PowerGood | PinUse::Interrupt)
    ) && cx.pins().drive(pin) == Some(Drive::OpenDrain)
        && cx.pins().get(pin).is_none_or(|p| p.pull.is_none())
}

fn finding(
    cx: &Ctx,
    pin: PinId,
    open: &Fact<WhenOpen>,
    drivers: &[(PinId, &Fact<ResetState>)],
    sinks: &[PinId],
) -> Finding {
    let part = cx.board().pin(pin).part;
    let who = format!(
        "{} of {}",
        pin_list(cx, &[pin]),
        cx.view().value_text(part).unwrap_or("a regulator")
    );
    let pins: Vec<PinId> = drivers.iter().map(|(p, _)| *p).collect();
    let message = if !sinks.is_empty() {
        format!(
            "{who} floats whenever {} does not pull it low: neither the part nor the board has a pull on it",
            pin_list(cx, sinks)
        )
    } else if pins.is_empty() {
        format!("{who} is open and has no internal pull: the part may start or not")
    } else {
        format!(
            "{who} floats from power-up until firmware sets {}: neither the part nor the board has a pull on it",
            pin_list(cx, &pins)
        )
    };
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .related_pins(pins)
        .related_pins(sinks.iter().copied())
        .message(message)
        .fact("open pin", forbidden(open), open.source.clone())
        .input("open pin", "forbidden");
    for (driver, state) in drivers {
        let name = format!("{} at reset", cx.board().pin_name(*driver));
        f = f
            .fact(&name, "high impedance", state.source.clone())
            .input(name, "high impedance");
    }
    f.fix("a pull to the state the rail needs at reset, or a tie to the input supply if the pin allows its voltage")
        .build()
}

inventory::submit!(Registered(&Rail24));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    #[test]
    fn open_enables() {
        // U1: EN open; U2: EN on a net with a capacitor alone; U9: only pulled low by Q9. Right: U3 (tied to its
        // input), U4 (driven, with a pull-down), U5 (its data gives an internal pull-up), U7 (from a connector), U10
        // (pulled up, with Q10 to turn it off). U6 has a driver whose state at reset is not known
        let found = fingerprints(&super::Rail24, "rail-24_open_enables");
        assert_eq!(
            found,
            ["RAIL-24:pin U1.3", "RAIL-24:pin U2.3", "RAIL-24:pin U9.3"],
            "{found:?}"
        );
    }

    #[test]
    fn driver_off_at_reset() {
        let mut opts = with_project("rail-24_open_enables");
        let data = "[docs]\nX = \"Example\"\n[[part]]\nname = \"MCU\"\nmatch = [\"MCU123*\"]\n\
                    [[part.pin]]\nnames = [\"PA0\", \"PA1\"]\nreset = \"high_z\"\ndoc = \"X p. 1\"\n";
        opts.config
            .part_files
            .insert("mcu.toml".to_owned(), data.to_owned());
        let found = fingerprints_with(&super::Rail24, "rail-24_open_enables", &opts);
        assert_eq!(
            found,
            [
                "RAIL-24:pin U1.3",
                "RAIL-24:pin U2.3",
                "RAIL-24:pin U6.3",
                "RAIL-24:pin U9.3"
            ],
            "{found:?}"
        );
    }
}
