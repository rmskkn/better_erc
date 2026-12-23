//! `IO-13` Peripheral reset pin pulled into reset by default, driven by a controller that resets

use super::io_levels::{control, level_name, phase};
use super::net_pulls;
use crate::clk::reset_nets;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::pull::Pull;
use erc_model::{Fact, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Io13;

static META: CheckMeta = CheckMeta {
    id: "IO-13",
    category: "IO",
    severity: Severity::Warning,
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
    overlaps: &["LOGIC-5"],
    params: &[],
};

/// Pins that only the PHY of a bus has, all of one list: ULPI, and the management bus of Ethernet
const PHY_PINS: [&[&str]; 2] = [&["STP", "DIR", "NXT"], &["MDC", "MDIO"]];

impl Check for Io13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The reset inputs that a resistor holds in reset and only ports of an MCU, SoC or FPGA release. A PHY or
    /// transceiver is left out: it is of no use while its controller is in reset. So is a reset that the datasheet
    /// wants held until the supplies are valid, and a net with the reset of a controller on it, which is `CLK-15`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        reset_nets(cx)
            .into_iter()
            .filter_map(|(net, pins)| held_in_reset(cx, net, &pins))
            .collect()
    }
}

fn held_in_reset(cx: &Ctx, net: NetId, pins: &[PinId]) -> Option<Finding> {
    let b = cx.board();
    let left_out = pins.iter().any(|p| {
        let part = b.pin(*p).part;
        cx.classes().get(part).is_programmable() || is_phy(cx, part) || wants_holding(cx, *p)
    });
    if left_out {
        return None;
    }
    let roles = pins
        .iter()
        .map(|p| reset_role(cx, *p))
        .collect::<Option<Vec<(PinId, Fact<bool>)>>>()?;
    let active_low = roles.first()?.1.value;
    if roles.iter().any(|(_, low)| low.value != active_low) {
        return None;
    }
    let levels = control(cx, net, pins);
    let into_reset = if active_low {
        levels.down && !levels.up
    } else {
        levels.up && !levels.down
    };
    let by_controllers = levels
        .loose
        .iter()
        .all(|p| cx.classes().get(b.pin(*p).part).is_programmable());
    if !into_reset || levels.held || levels.loose.is_empty() || !by_controllers {
        return None;
    }
    let pulls = net_pulls(cx, net);
    let pulls = if active_low { pulls.down } else { pulls.up };
    (!pulls.is_empty()).then(|| finding(cx, net, &roles, &levels.loose, &pulls))
}

/// A reset input with whether it is active low
fn reset_role(cx: &Ctx, pin: PinId) -> Option<(PinId, Fact<bool>)> {
    let what = cx.pins().get(pin)?.what.as_ref()?;
    match what.value {
        PinUse::Reset { active_low } => Some((pin, what.clone().map(|_| active_low))),
        _ => None,
    }
}

/// The other end of a bus that a peripheral of the controller runs
fn is_phy(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let has = |name: &str| {
        b.part(part).pins.iter().any(|p| {
            b.pin(*p)
                .name
                .split('/')
                .any(|n| n.eq_ignore_ascii_case(name))
        })
    };
    matches!(cx.classes().get(part), PartClass::Transceiver { .. })
        || PHY_PINS.iter().any(|names| names.iter().all(|n| has(n)))
}

/// Whether the datasheet wants the reset held until every supply is valid, which a pull into reset does
fn wants_holding(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    cx.part_data().get(part).is_some_and(|entry| {
        entry.data.pins.iter().any(|data| {
            data.held_until_powered == Some(true)
                && named_pins(cx.view(), part, &data.names).contains(&pin)
        })
    })
}

fn finding(
    cx: &Ctx,
    net: NetId,
    roles: &[(PinId, Fact<bool>)],
    drivers: &[PinId],
    pulls: &[Pull],
) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = roles.iter().map(|(pin, _)| *pin).collect();
    let resistors: BTreeSet<PartId> = pulls.iter().flat_map(Pull::parts).collect();
    let peripherals: BTreeSet<PartId> = pins.iter().map(|p| b.pin(*p).part).collect();
    let active_low = roles.iter().all(|(_, low)| low.value);
    let mut f = cx
        .finding(&META)
        .net(net)
        .pins(pins.iter().copied())
        .related_pins(drivers.iter().copied())
        .related_parts(resistors.iter().copied())
        .message(format!(
            "{} holds {} in reset, and only {} releases it: {} has no configuration {}",
            designators(cx, resistors.iter().copied()),
            pin_list(cx, &pins),
            pin_list(cx, drivers),
            designators(cx, peripherals),
            phase(cx, drivers),
        ))
        .fix(format!(
            "decide on purpose: a pull to the {} level keeps the part running while the controller resets, and the port can still reset it",
            level_name(active_low)
        ));
    for (pin, low) in roles {
        f = f.fact(
            format!("{} active level", pin_list(cx, &[*pin])),
            level_name(!low.value),
            low.source.clone(),
        );
    }
    f.build()
}

inventory::submit!(Registered(&Io13));

#[cfg(test)]
mod tests {
    #[test]
    fn peripherals_pulled_into_reset() {
        // U2 by a pull-down, U3 with an active-high reset by a pull-up. Right: U4 pulled out of reset, U5 a ULPI PHY,
        // U6 released by a supervisor too, U7 held by nothing but its pull-down
        let found = crate::testing::fingerprints(&super::Io13, "io-13_pulled_into_reset");
        assert_eq!(
            found,
            [
                "IO-13:net /DISP_RST|pin U3.3",
                "IO-13:net /~{HUB_RST}|pin U2.3"
            ],
            "{found:?}"
        );
    }
}
