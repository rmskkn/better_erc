//! `LVL-13` Level shifter output enable floating, or enabled before both of its rails are up

use super::control_pins::{Control, control, held_text, may_be_open, open_source};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Lvl13;

static META: CheckMeta = CheckMeta {
    id: "LVL-13",
    category: "LVL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Lvl13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every output enable of a translator with two supplies: open, or on controller pins alone without a pull,
    /// unless the part data allows it open; and one held at its active level while a signal turns one of the
    /// supplies on later than the other and later than what the enable is held to. The second half asks for part
    /// data, and leaves out parts whose signal pins the data calls safe without a supply.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_translator() {
                continue;
            }
            let supplies = supplies(cx, part);
            if supplies.len() < 2 {
                continue;
            }
            let enables = cx.pins().of_part(cx.view(), part, |u| {
                matches!(u, PinUse::OutputEnable { .. })
            });
            for pin in enables {
                out.extend(floating(cx, pin).or_else(|| early(cx, part, pin, &supplies)));
            }
        }
        out
    }
}

/// The nets of a part's supply pins, grounds left out
fn supplies(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    cx.pins()
        .of_part(cx.view(), part, |u| u == PinUse::Supply)
        .filter_map(|p| cx.board().pin(p).net)
        .filter(|n| !cx.power().is_ground(*n))
        .collect()
}

/// The finding on an output enable that floats, always or until firmware runs
fn floating(cx: &Ctx, pin: PinId) -> Option<Finding> {
    if may_be_open(cx, pin) {
        return None;
    }
    let name = pin_list(cx, &[pin]);
    let f = cx.finding(&META).pin(pin);
    let f = match control(cx, pin) {
        Control::Open => f.message(format!(
            "output enable {name} floats: nothing drives or pulls it"
        )),
        Control::Firmware(drivers) => f.related_pins(drivers.iter().copied()).message(format!(
            "output enable {name} floats until firmware sets {}: it has no pull",
            pin_list(cx, &drivers)
        )),
        Control::Held(_) | Control::Other => return None,
    };
    Some(
        f.fact("open output enable", "not allowed", open_source(cx, pin))
            .fix("a pull to the level that turns the outputs off")
            .build(),
    )
}

/// The converters and load switches on the way to a rail that stay off until a controller turns them on
fn switched_by(cx: &Ctx, rail: NetId) -> BTreeSet<PartId> {
    let tree = cx.power_tree();
    let mut out = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut next = Some(rail);
    while let Some(net) = next {
        if !seen.insert(net) {
            break;
        }
        let Some(converter) = tree.made_by(net) else {
            break;
        };
        let commanded = converter.enable.is_some_and(|enable| {
            let runs_high = cx.pins().what(enable).and_then(PinUse::runs_high);
            let pull = cx.pins().get(enable).and_then(|p| p.pull.as_ref());
            let pulled_on = pull.is_some_and(|p| Some(p.value.side == PullSide::Up) == runs_high);
            match control(cx, enable) {
                Control::Firmware(_) => !pulled_on,
                Control::Held(held) => held.firmware && runs_high == Some(!held.high),
                Control::Open | Control::Other => false,
            }
        });
        if commanded {
            out.insert(converter.part);
        }
        next = converter.power_input;
    }
    out
}

/// Whether the part data knows the part and does not call every signal pin safe without a supply
fn waits_for_supplies(cx: &Ctx, part: PartId) -> bool {
    let mut signals = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Data)
        .filter_map(|p| cx.pins().get(p));
    cx.part_data().get(part).is_some()
        && !signals.all(|p| p.fail_safe.as_ref().is_some_and(|f| f.value))
}

/// The finding on an output enable at its active level while one of the supplies comes up on command
fn early(cx: &Ctx, part: PartId, pin: PinId, supplies: &BTreeSet<NetId>) -> Option<Finding> {
    let b = cx.board();
    let Control::Held(held) = control(cx, pin) else {
        return None;
    };
    let active = cx.pins().what(pin).and_then(PinUse::runs_high)?;
    if held.high != active || !waits_for_supplies(cx, part) {
        return None;
    }
    let switches: Vec<(NetId, BTreeSet<PartId>)> = supplies
        .iter()
        .map(|net| (*net, switched_by(cx, *net)))
        .collect();
    let with_enable = if held.high {
        switched_by(cx, held.to)
    } else {
        BTreeSet::new()
    };
    let (late, by) = switches.iter().find_map(|(net, by)| {
        let alone: BTreeSet<PartId> = by
            .iter()
            .copied()
            .filter(|p| !with_enable.contains(p))
            .filter(|p| !switches.iter().all(|(_, other)| other.contains(p)))
            .collect();
        (!alone.is_empty()).then_some((*net, alone))
    })?;
    let rail = &b.net(late).name;
    let who = designators(cx, by.iter().copied());
    Some(
        cx.finding(&META)
            .pin(pin)
            .net(late)
            .related_parts(by.iter().copied())
            .related_nets([held.to])
            .related_parts(held.through.iter().copied())
            .message(format!(
                "output enable {} is {}, so the outputs are on before {rail} is up: a controller turns on {who}, which feeds it",
                pin_list(cx, &[pin]),
                held_text(cx, &held)
            ))
            .fact(
                format!("{rail} comes up"),
                format!("when {who} is enabled"),
                Provenance::Derived {
                    rule: "enable of the converters that feed the rail".into(),
                },
            )
            .fix("a pull to the level that turns the outputs off, and a controller pin or the later rail's power-good to turn them on")
            .build(),
    )
}

inventory::submit!(Registered(&Lvl13));

#[cfg(test)]
mod tests {
    #[test]
    fn output_enables() {
        // U2 open, U3 on a GPIO alone, U4 tied to +1V8 while a GPIO turns on +3V3_SW. Right: U5 (pulled off, on a
        // GPIO), U6 (tied to the later rail), U7 (both rails always on), U8 (the part allows an open pin).
        // The bank digit first: U11 with 2~{OE} open
        let found = crate::testing::fingerprints(&super::Lvl13, "lvl-13_output_enables");
        assert_eq!(
            found,
            [
                "LVL-13:net +3V3_SW|pin U4.6",
                "LVL-13:pin U11.14",
                "LVL-13:pin U2.6",
                "LVL-13:pin U3.6"
            ],
            "{found:?}"
        );
    }
}
