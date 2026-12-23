//! `BKF-7` Part fed through a signal pin while its supply is off

use super::bkf_clamps::{CLAMP_DROP, Unpowered, supply, unpowered};
use crate::i2c::offbus_devices::off_while;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_analysis::power_states::OffWhile;
use erc_model::{Fact, NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf7;

static META: CheckMeta = CheckMeta {
    id: "BKF-7",
    category: "BKF",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[],
};

/// A signal pin on a rail that feeds the supply of its part
struct Fed {
    pin: PinId,
    /// What says that its levels refer to the supply that is off
    supply: Provenance,
    why: Fact<OffWhile>,
    clamp: Fact<Unpowered>,
}

impl Check for Bkf7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The signal pins tied straight to a rail that stays on while the supply of their part is off, where the pin has
    /// a clamp diode: one finding for each pair of rails. The line of a 1-Wire device is left out ([`line_powered`]). A
    /// pin behind a pull-up is `BKF-2`'s, an I2C line `BKF-8`'s and `I2C-11`'s, a part without a supply in any state
    /// `RAIL-1`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut by_rails: BTreeMap<(NetId, NetId), Vec<Fed>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            for pin in &b.part(part).pins {
                if let Some((on, off, fed)) = fed(cx, *pin) {
                    by_rails.entry((off, on)).or_default().push(fed);
                }
            }
        }
        by_rails
            .iter()
            .filter_map(|((off, on), pins)| finding(cx, *off, *on, pins))
            .collect()
    }
}

/// The rail that is on and the one that is off, when `pin` joins them. A pin whose use no source tells may be a supply
/// and is left out.
fn fed(cx: &Ctx, pin: PinId) -> Option<(NetId, NetId, Fed)> {
    let on = cx
        .board()
        .pin(pin)
        .net
        .filter(|net| cx.power().is_rail(*net))?;
    cx.pins().what(pin)?;
    if line_powered(cx, pin) {
        return None;
    }
    let volts = cx.power_tree().volts(on).filter(|v| *v > CLAMP_DROP)?;
    let clamp = unpowered(cx, pin, volts).filter(|does| does.value == Unpowered::Clamps)?;
    let supply = supply(cx, pin)?;
    let off = supply.value;
    let why = off_while(cx, off, on)?;
    let fed = Fed {
        pin,
        supply: supply.source,
        why,
        clamp,
    };
    Some((on, off, fed))
}

/// Whether `pin` is the data pin of a 1-Wire device, which may take its supply from the line: current into the pin is
/// how the part works then
pub(super) fn line_powered(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    cx.part_data()
        .get(part)
        .and_then(|entry| entry.data.one_wire.as_ref())
        .is_some_and(|device| {
            named_pins(cx.view(), part, std::slice::from_ref(&device.data)).contains(&pin)
        })
}

fn finding(cx: &Ctx, off: NetId, on: NetId, fed: &[Fed]) -> Option<Finding> {
    let b = cx.board();
    let first = fed.first()?;
    let why = &first.why.value;
    let (off_name, on_name) = (&b.net(off).name, &b.net(on).name);
    let parts: BTreeSet<PartId> = fed.iter().map(|f| b.pin(f.pin).part).collect();
    let pins: Vec<PinId> = fed.iter().map(|f| f.pin).collect();
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .net(off)
        .related_nets([on])
        .related_pins(pins.iter().copied())
        .related_parts(why.parts(b))
        .related_pins(why.pins())
        .message(format!(
            "{} on {off_name}, which is off when {}: {on_name} still feeds {off_name} through the clamp diodes of {}, tied to it with no resistor in the way",
            designators(cx, parts.iter().copied()),
            why.reason(b),
            pin_list(cx, &pins),
        ))
        .fact(
            format!("{off_name} off while {on_name} is on"),
            &why.state,
            first.why.source.clone(),
        )
        .input("supply", off_name)
        .input("rail on the pins", on_name);
    for pin in fed {
        let name = b.pin_name(pin.pin);
        f = f
            .fact(format!("{name} supply"), off_name, pin.supply.clone())
            .fact(
                format!("{name} without supply"),
                "clamps to its supply",
                pin.clamp.source.clone(),
            );
    }
    Some(
        f.fix("tie enables, straps and other fixed inputs to the part's own supply, or keep that supply on")
            .build(),
    )
}

inventory::submit!(Registered(&Bkf7));

#[cfg(test)]
mod tests {
    #[test]
    fn pin_tied_to_a_live_rail() {
        // U5 (its hold pin on +3V3) on the switched rail. Right: U6 (both inputs on its own rail), U8 (on +3V3
        // itself); U4 and U7 have pull-ups to +3V3, which BKF-2 judges
        let found = crate::testing::fingerprints(&super::Bkf7, "bkf-7_fed_through_signals");
        assert_eq!(found, ["BKF-7:net +3V3_SENS|part U5"], "{found:?}");
    }
}
