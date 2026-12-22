//! `I2C-17` Address straps (A0-A2, ADDR, SA0) floating: the address is undefined

use crate::io::io_levels::{control, control_pins, on_i2c, when_open};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::part_data::WhenOpen;
use erc_model::{EcadPinType, PartClass, PinId, Provenance};

pub struct I2c17;

static META: CheckMeta = CheckMeta {
    id: "I2C-17",
    category: "I2C",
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

/// Whether an I2C part's address input needs a level: the part data forbids it open, or, without data, it is typed as
/// an input and carries no no-connect flag. Many serial memories hold theirs low inside, so a memory needs the data.
fn is_wanted(cx: &Ctx, pin: PinId, what: PinUse) -> bool {
    let p = cx.board().pin(pin);
    if what != PinUse::Address || !on_i2c(cx, p.part) {
        return false;
    }
    let class = cx.classes().get(p.part);
    when_open(cx, pin) == Some(WhenOpen::Forbidden)
        || !matches!(class, PartClass::Memory { .. })
            && !class.is_programmable()
            && !p.no_connect
            && p.etype.get() == Some(&EcadPinType::Input)
}

impl Check for I2c17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The address inputs of I2C parts on nets nothing pulls, ties or drives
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
                    "{} on {}: nothing sets its level, so the I2C address read from it is undefined from power-up on",
                    pin_list(cx, &pins),
                    b.net(net).name
                ))
                .fix("tie each address pin to ground or the supply, and note the address in the schematic");
            for pin in &pins {
                let open = cx.pins().get(*pin).and_then(|p| p.when_open.as_ref());
                let (text, source) = match open {
                    Some(open) => (
                        format!(
                            "may not be left open ({})",
                            open.note.as_deref().unwrap_or("part data")
                        ),
                        open.source.clone(),
                    ),
                    None => (
                        "no internal pull".to_owned(),
                        Provenance::Assumed {
                            rule: "an I2C address input has no internal pull".to_owned(),
                        },
                    ),
                };
                f = f.fact(b.pin_name(*pin), text, source);
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&I2c17));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_address_pins() {
        let found = crate::testing::fingerprints(&super::I2c17, "i2c-17_address_straps");
        assert_eq!(
            found,
            [
                "I2C-17:net /A0_OPEN|pin U1.21",
                "I2C-17:net /ADDR_BOTH|pin U3.5|pin U4.5"
            ],
            "{found:?}"
        );
    }
}
