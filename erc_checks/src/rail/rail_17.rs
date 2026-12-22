//! `RAIL-17` Regulator configuration pins floating where the datasheet says tie them

use super::enable_net::{ControlNet, converter_pins, forbidden};
use super::pin_list;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::part_data::WhenOpen;

pub struct Rail17;

static META: CheckMeta = CheckMeta {
    id: "RAIL-17",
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

/// A pin that chooses how the converter works: its mode, frequency, clock or output voltage
fn configures(what: PinUse) -> bool {
    matches!(
        what,
        PinUse::Mode | PinUse::Setting | PinUse::Strap | PinUse::ClockIn
    )
}

impl Check for Rail17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The configuration pins of converters and load switches that nothing sets, where the part's data forbids an
    /// open pin
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for pin in converter_pins(cx, configures) {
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
            if !ControlNet::of(cx, pin).is_none_or(|n| n.floating()) {
                continue;
            }
            let part = cx.board().pin(pin).part;
            out.push(
                cx.finding(&META)
                    .pin(pin)
                    .message(format!(
                        "{} of {} is open, and its datasheet requires a defined level or part on it",
                        pin_list(cx, &[pin]),
                        cx.view().value_text(part).unwrap_or("a regulator")
                    ))
                    .fact("open pin", forbidden(open), open.source.clone())
                    .input("open pin", "forbidden")
                    .fix("the level or the part the datasheet gives for the wanted setting")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Rail17));

#[cfg(test)]
mod tests {
    #[test]
    fn open_configuration_pins() {
        // U1: MODE open; U2: RT open; U5: MODE on a net with nothing but a test point. Right: U3 (MODE to ground), U4
        // (RT with its resistor), U6 (MODE from the MCU), U7 (VSEL may stay open)
        let found = crate::testing::fingerprints(&super::Rail17, "rail-17_open_mode_pins");
        assert_eq!(
            found,
            ["RAIL-17:pin U1.6", "RAIL-17:pin U2.6", "RAIL-17:pin U5.6"],
            "{found:?}"
        );
    }
}
