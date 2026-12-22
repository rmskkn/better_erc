//! `CLK-17` External watchdog with no way to disable it for debugging

use super::is_reset_input;
use crate::meta::*;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Clk17;

static META: CheckMeta = CheckMeta {
    id: "CLK-17",
    category: "CLK",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

impl Check for Clk17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The watchdog parts (an IC with a `WDI` pin) that a GPIO kicks and that reset the same controller, both over
    /// a net with no part to lift or plug on the way
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|p| {
                let class = cx.classes().get(*p);
                class.is_ic() && !class.is_programmable()
            })
            .filter_map(|part| wired(cx, part))
            .collect()
    }
}

fn wired(cx: &Ctx, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let mut inputs = pins.iter().copied().filter(|p| word(cx, *p) == "WDI");
    let (kick, None) = (inputs.next()?, inputs.next()) else {
        return None;
    };
    let kick_net = connected(cx, kick).filter(|n| !cx.power().is_power_net(*n))?;
    if pins.iter().any(|p| *p != kick && may_disable(cx, *p)) || opens(cx, kick_net) {
        return None;
    }
    let kickers: Vec<PinId> = net_pins(b, kick_net)
        .filter(|p| {
            cx.fitted(b.pin(*p).part)
                && cx.classes().get(b.pin(*p).part).is_programmable()
                && cx.pins().what(*p) == Some(PinUse::Gpio)
        })
        .collect();
    let controllers: BTreeSet<PartId> = kickers.iter().map(|p| b.pin(*p).part).collect();
    let own: BTreeSet<NetId> = pins
        .iter()
        .filter(|p| **p != kick)
        .filter_map(|p| b.pin(*p).net)
        .filter(|n| !cx.power().is_power_net(*n) && !opens(cx, *n))
        .collect();
    let resets: Vec<PinId> = own
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| controllers.contains(&b.pin(*p).part) && is_reset_input(cx, *p))
        .collect();
    if resets.is_empty() {
        return None;
    }
    let reset_nets: BTreeSet<NetId> = resets.iter().filter_map(|p| b.pin(*p).net).collect();
    let designator = &b.part(part).designator;
    Some(
        cx.finding(&META)
            .part(part)
            .pin(kick)
            .related_nets([kick_net])
            .related_nets(reset_nets)
            .related_pins(kickers.iter().chain(&resets).copied())
            .message(format!(
                "{} kicks the watchdog {designator} and {} is reset by it, both with nothing to open on the way: a debugger halt stops the kicks and the reset ends the session",
                pin_list(cx, &kickers),
                pin_list(cx, &resets)
            ))
            .fix(format!(
                "a 0 Ω resistor or jumper in the line to {}, where the datasheet says an open input stops the watchdog, else one between {designator} and the reset line",
                pin_list(cx, &[kick])
            ))
            .build(),
    )
}

/// A pin's name in upper case without its active-low marks
fn word(cx: &Ctx, pin: PinId) -> String {
    cx.board()
        .pin(pin)
        .name
        .to_uppercase()
        .replace("~{", "")
        .replace(['}', '#'], "")
}

/// Whether a pin of a watchdog part may turn the watchdog off: a pin that enables it or sets its time (`WDS`, `CWD`,
/// `SET0`, `EN`) on a signal, or a watchdog output of its own (`WDO`), which need not reset anything
fn may_disable(cx: &Ctx, pin: PinId) -> bool {
    let name = word(cx, pin);
    let sets = name.starts_with("WD")
        || name.starts_with("CWD")
        || name.starts_with("SET")
        || cx.pins().what(pin).is_some_and(PinUse::is_enable);
    sets && connected(cx, pin).is_some_and(|n| !cx.power().is_power_net(n))
}

/// Whether something on a net opens it or takes it over by hand: a connector, jumper or switch, fitted or not
fn opens(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net).any(|p| {
        let class = cx.classes().get(b.pin(p).part);
        class.is_connector() || class.is_switch() || class == erc_model::PartClass::Jumper
    })
}

inventory::submit!(Registered(&Clk17));

#[cfg(test)]
mod tests {
    #[test]
    fn watchdog_wired_hard() {
        let found = crate::testing::fingerprints(&super::Clk17, "clk-17_watchdog_wired_hard");
        assert_eq!(found, ["CLK-17:part U2|pin U2.4"], "{found:?}");
    }
}
