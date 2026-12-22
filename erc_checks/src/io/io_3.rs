//! `IO-3` Enable driven by an MCU or SoC GPIO without a pull: undefined during reset and boot

use super::io_levels::{
    control, control_pins, level_name, on_level, phase, reset_level, when_open,
};
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::part_data::WhenOpen;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Io3;

static META: CheckMeta = CheckMeta {
    id: "IO-3",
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

/// Whether an enable or shutdown pin is this check's: not a transceiver's (SER-15), nor an oscillator's, which has
/// an internal pull unless its datasheet says otherwise
fn is_wanted(cx: &Ctx, pin: PinId, what: PinUse) -> bool {
    let class = cx.classes().get(cx.board().pin(pin).part);
    what.is_enable()
        && match class {
            PartClass::Transceiver { .. } => false,
            PartClass::Oscillator => when_open(cx, pin) == Some(WhenOpen::Forbidden),
            c => !c.is_programmable(),
        }
}

/// What the parts switch on: the rails they make, else the parts themselves
fn turned_on(cx: &Ctx, parts: &BTreeSet<PartId>) -> (String, BTreeSet<NetId>) {
    let b = cx.board();
    let pins = parts.iter().flat_map(|part| {
        cx.pins()
            .of_part(cx.view(), *part, |u| u == PinUse::PowerOutput)
            .filter_map(move |p| b.pin(p).net)
    });
    let made = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| parts.contains(&c.part))
        .filter_map(|c| c.output);
    let rails: BTreeSet<NetId> = pins.chain(made).collect();
    let names: BTreeSet<&str> = rails.iter().map(|n| b.net(*n).name.as_str()).collect();
    let text = if names.is_empty() {
        designators(cx, parts.iter().copied())
    } else {
        and_list(&names.into_iter().collect::<Vec<_>>())
    };
    (text, rails)
}

impl Check for Io3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets of enable and shutdown pins that only ports or switched outputs drive, with no pull: a finding
    /// unless the ports hold the off level from reset, by the part data or the `default_gpio_state` property
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, enables) in control_pins(cx, |pin, what| is_wanted(cx, pin, what)) {
            let c = control(cx, net, &enables);
            if c.held || c.up || c.down || c.loose.is_empty() {
                continue;
            }
            let level = reset_level(cx, &c.loose);
            let pins: Vec<PinId> = enables
                .into_iter()
                .filter(|p| {
                    level
                        .as_ref()
                        .is_none_or(|l| on_level(cx, *p) == Some(l.value))
                })
                .collect();
            if pins.is_empty() {
                continue;
            }
            let parts: BTreeSet<PartId> = pins.iter().map(|p| b.pin(*p).part).collect();
            let (names, drivers) = (pin_list(cx, &pins), pin_list(cx, &c.loose));
            let (when, (on, rails)) = (phase(cx, &c.loose), turned_on(cx, &parts));
            let what = match &level {
                Some(l) => format!(
                    "{drivers} holds it {}, the on level, {when}: {on} may be on before firmware decides",
                    level_name(l.value)
                ),
                None => format!(
                    "only {drivers} drives it and nothing pulls it, so its level is undefined {when}: {on} may turn on"
                ),
            };
            let mut f = cx
                .finding(&META)
                .net(net)
                .pins(pins.iter().copied())
                .related_pins(c.loose.iter().copied())
                .related_nets(rails)
                .message(format!("{names} on {}: {what}", b.net(net).name))
                .fix("a pull resistor to the off level; if the driver holds that level in reset, state it in its `default_gpio_state` property");
            for pin in &pins {
                if let Some(what) = cx.pins().get(*pin).and_then(|p| p.what.as_ref())
                    && let Some(on) = what.value.runs_high()
                {
                    let text = format!("enable, on when {}", level_name(on));
                    f = f.fact(b.pin_name(*pin), text, what.source.clone());
                }
            }
            if let Some(l) = level {
                f = f.fact("driver in reset", level_name(l.value), l.source);
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Io3));

#[cfg(test)]
mod tests {
    #[test]
    fn enables_without_pulls() {
        let found = crate::testing::fingerprints(&super::Io3, "io-3_enable_pulls");
        assert_eq!(
            found,
            [
                "IO-3:net /EN_NO_PULL|pin U2.3",
                "IO-3:net /EN_ON_IN_RESET|pin U7.3",
                "IO-3:net /EN_SERIES|pin U3.3"
            ],
            "{found:?}"
        );
    }
}
