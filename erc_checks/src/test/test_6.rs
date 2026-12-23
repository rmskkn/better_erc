//! `TEST-6` Clock, reset or enable net without a test point

use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::access::{reach, series_neighbours};
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, states};
use erc_analysis::pins::PinUse;
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeMap;

pub struct Test6;

static META: CheckMeta = CheckMeta {
    id: "TEST-6",
    category: "TEST",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

/// What a net does at bring-up, the more telling one first where several fit
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    Reset,
    Clock,
    PowerGood,
    Enable,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Reset => "reset",
            Role::Clock => "clock",
            Role::PowerGood => "power-good",
            Role::Enable => "enable",
        }
    }
}

impl Check for Test6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets of reset inputs, clock outputs, power-good outputs and enable inputs of fitted ICs with no test point
    /// or connector pin on them or one series part away. An enable counts when another IC or a transistor works it:
    /// one that a resistor sets for good says nothing. Crystal pins are left out, since a probe there stops the
    /// oscillator, and so are pins that connect to nothing (`TEST-1`). A button on a reset is no test point: a test
    /// that runs by itself cannot press it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut nets: BTreeMap<NetId, BTreeMap<Role, Vec<PinId>>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_ic() {
                continue;
            }
            for pin in &b.part(part).pins {
                if let (Some(net), Some(role)) = (b.pin(*pin).net, role(cx, *pin))
                    && !cx.power().is_power_net(net)
                {
                    nets.entry(net)
                        .or_default()
                        .entry(role)
                        .or_default()
                        .push(*pin);
                }
            }
        }
        let mut out = Vec::new();
        for (net, roles) in nets {
            let Some((role, pins)) = roles.into_iter().next() else {
                continue;
            };
            let own = b.pin(pins[0]).part;
            let elsewhere = net_pins(b, net).any(|p| b.pin(p).part != own);
            if !elsewhere
                || (role == Role::Enable && !driven(cx, net, own))
                || !reach(cx.view(), cx.classes(), cx.power(), net).is_empty()
            {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .net(net)
                    .related_pins(pins.iter().copied())
                    .message(format!(
                        "{} ({} of {}) has no test point",
                        b.net(net).name,
                        role.name(),
                        pin_list(cx, &pins)
                    ))
                    .fix("a test point on the net; on a fast clock or an RF line an opening in the solder mask over the trace is enough")
                    .build(),
            );
        }
        out
    }
}

/// The role a pin gives its net, by the pin model, the vendor's data or the alternate chosen
fn role(cx: &Ctx, pin: PinId) -> Option<Role> {
    if cx.mcu_pins().at_reset(pin).contains(&ResetRole::Reset) {
        return Some(Role::Reset);
    }
    let alt = cx.board().pin(pin).alt.as_deref();
    if alt.is_some_and(|alt| states(alt, PinFunction::ClockOut)) {
        return Some(Role::Clock);
    }
    match cx.pins().what(pin)? {
        PinUse::Reset { .. } => Some(Role::Reset),
        // An SPI clock is its bus's (`TEST-5`)
        PinUse::ClockOut if !states(&cx.board().pin(pin).name, PinFunction::SpiSck) => {
            Some(Role::Clock)
        }
        PinUse::PowerGood => Some(Role::PowerGood),
        PinUse::Enable { .. } => Some(Role::Enable),
        _ => None,
    }
}

/// Whether another part than `own` works an enable net, directly or through one series part: a transistor, or an IC's
/// pin that is no enable input itself
fn driven(cx: &Ctx, net: NetId, own: PartId) -> bool {
    let b = cx.board();
    series_neighbours(cx.view(), cx.classes(), cx.power(), net)
        .into_iter()
        .map(|(_, far)| far)
        .chain([net])
        .flat_map(|n| net_pins(b, n))
        .any(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            part != own
                && cx.fitted(part)
                && (class.is_ic() || class.is_transistor())
                && !cx.pins().what(p).is_some_and(PinUse::is_enable)
        })
}

inventory::submit!(Registered(&Test6));

#[cfg(test)]
mod tests {
    #[test]
    fn bring_up_nets_without_test_points() {
        // U2's reset, with a button on it, and U3's clock to U1, U4's enable from U1 and its power-good. Right or not judged: the same nets
        // of U5 to U7 with a test point (one behind R7), U8's enable set by resistors, U1's crystal
        let found = crate::testing::fingerprints(&super::Test6, "test-6_bring_up_nets");
        assert_eq!(
            found,
            [
                "TEST-6:net /CLK_A",
                "TEST-6:net /EN_A",
                "TEST-6:net /PGOOD_A",
                "TEST-6:net /RESET_A",
            ],
            "{found:?}"
        );
    }
}
