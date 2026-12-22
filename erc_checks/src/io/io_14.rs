//! `IO-14` Configuration, mode or address straps of a non-MCU part floating where the datasheet requires a level

use super::io_levels::{control, control_pins, on_i2c, when_open};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::part_data::WhenOpen;
use erc_model::{PartClass, PinId};

pub struct Io14;

static META: CheckMeta = CheckMeta {
    id: "IO-14",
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
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Whether a pin is a strap, mode, direction or address input whose datasheet forbids leaving it open. Those of
/// MCUs are BOOT-1's, of regulators RAIL-17's, of transceivers SER-15's, and the I2C address inputs I2C-17's.
fn is_wanted(cx: &Ctx, pin: PinId, what: PinUse) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    let strap = match what {
        PinUse::Strap | PinUse::Mode | PinUse::Direction => true,
        PinUse::Address => !on_i2c(cx, part),
        _ => false,
    };
    let elsewhere = class.is_programmable()
        || class.is_regulator()
        || matches!(class, PartClass::LoadSwitch | PartClass::Transceiver { .. });
    strap && !elsewhere && when_open(cx, pin) == Some(WhenOpen::Forbidden)
}

impl Check for Io14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The straps the part data forbids open, on nets nothing pulls, ties or drives
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, pins) in control_pins(cx, |pin, what| is_wanted(cx, pin, what)) {
            if !control(cx, net, &pins).is_open() {
                continue;
            }
            let mut f = cx
                .finding(&META)
                .net(net)
                .pins(pins.iter().copied())
                .message(format!(
                    "{} on {}: nothing sets its level, and the datasheet does not allow it open, so the part's configuration is undefined from power-up on",
                    pin_list(cx, &pins),
                    b.net(net).name
                ))
                .fix("tie each strap to the level of the wanted configuration, directly or through a resistor");
            for pin in &pins {
                if let Some(open) = cx.pins().get(*pin).and_then(|p| p.when_open.as_ref()) {
                    let doc = open.note.as_deref().unwrap_or("part data");
                    let text = format!("may not be left open ({doc})");
                    f = f.fact(b.pin_name(*pin), text, open.source.clone());
                }
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Io14));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_straps() {
        let found = crate::testing::fingerprints(&super::Io14, "io-14_floating_straps");
        assert_eq!(
            found,
            [
                "IO-14:net /DIR_OPEN|pin U1.5",
                "IO-14:net /IN_OPEN|pin U4.6"
            ],
            "{found:?}"
        );
    }
}
