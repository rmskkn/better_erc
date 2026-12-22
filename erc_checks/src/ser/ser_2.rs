//! `SER-2` SPI CS line grounded

use super::bus_lines::{Device, End, Line, devices, end_of, is_joined, ties};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_model::{PartClass, PartId, PinId, Provenance};

pub struct Ser2;

static META: CheckMeta = CheckMeta {
    id: "SER-2",
    category: "SER",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Ser2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Chip selects on ground, or with nothing but a resistor to ground, on slaves whose clock reaches another part.
    /// A slave used on an I2C bus is left out, as is a select that is an address pin too.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for device in devices(cx) {
            if !is_joined(cx, device.pins(Line::Clock)) {
                continue;
            }
            for select in &device.selects {
                if is_address(cx, *select) {
                    continue;
                }
                if let Some(resistors) = grounded(cx, *select) {
                    out.push(always_selected(cx, &device, *select, &resistors));
                }
            }
        }
        out
    }
}

/// Whether the pin is an address pin in the part's other mode (`CS/ADDR`)
fn is_address(cx: &Ctx, pin: PinId) -> bool {
    cx.board()
        .pin(pin)
        .name
        .split('/')
        .any(|f| matches!(f, "A0" | "AD0" | "SA0" | "ADR" | "ADDR" | "ADDR0"))
}

/// The resistors that hold `pin` low, none for a pin on ground itself; `None` when it is not fixed low
fn grounded(cx: &Ctx, pin: PinId) -> Option<Vec<PartId>> {
    let power = cx.power();
    match end_of(cx, pin, &[]) {
        End::Tied => {
            let net = cx.board().pin(pin).net?;
            power.is_ground(net).then(Vec::new)
        }
        End::Open => {
            let down = ties(cx, pin, |n| power.is_ground(n));
            let up = ties(cx, pin, |n| power.is_rail(n));
            (!down.is_empty() && up.is_empty()).then_some(down)
        }
        End::Joined | End::Flagged => None,
    }
}

fn always_selected(cx: &Ctx, device: &Device, select: PinId, resistors: &[PartId]) -> Finding {
    let what = pin_list(cx, &[select]);
    let how = if resistors.is_empty() {
        "is tied to ground".to_owned()
    } else {
        format!(
            "has only {} to ground",
            designators(cx, resistors.iter().copied())
        )
    };
    let mut f = cx
        .finding(&META)
        .pin(select)
        .related_parts(resistors.iter().copied())
        .message(format!(
            "{what} {how}: the slave is always selected, so no edge starts a command or ends one, and a glitch on the clock shifts all that follow"
        ))
        .fact(
            what.as_str(),
            "needs its edges",
            Provenance::Assumed {
                rule: "an SPI slave frames its commands by the edges of its chip select".into(),
            },
        )
        .fix("drive the chip select from a GPIO, with a pull-up; if the datasheet allows it tied low, waive this");
    // A serial memory takes no command without the edge; some converters and sensors run without one
    if !matches!(cx.classes().get(device.part), PartClass::Memory { .. }) {
        f = f.severity(Severity::Warning);
    }
    f.build()
}

inventory::submit!(Registered(&Ser2));

#[cfg(test)]
mod tests {
    #[test]
    fn grounded_chip_selects() {
        // U2 is on ground, U3 has a resistor to ground. Right: U4 on a GPIO, U5 on a GPIO with a pull-down, U6 used
        // on I2C
        let found = crate::testing::fingerprints(&super::Ser2, "ser-2_chip_select_grounded");
        assert_eq!(found, ["SER-2:pin U2.1", "SER-2:pin U3.1"], "{found:?}");
    }
}
