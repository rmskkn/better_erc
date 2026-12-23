//! `CONN-7` Reverse or flipped insertion: a pinout without power shorts

use super::conn_18_rows::{Rows, is_unshrouded, own_pinout};
use super::{connectors, contacts, position};
use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::power::RailKind;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Conn7;

static META: CheckMeta = CheckMeta {
    id: "CONN-7",
    category: "CONN",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "pins_min",
            default: 4.0,
            unit: "",
            doc: "the fewest pins of a header whose order is worth a change",
            choices: &[],
        },
        Param {
            name: "logic_max",
            default: 3.6,
            unit: "V",
            doc: "the highest supply that a signal pin is taken to survive",
            choices: &[],
        },
        Param {
            name: "rails_apart_min",
            default: 0.5,
            unit: "V",
            doc: "the difference between two supplies from which joining them is a fault",
            choices: &[],
        },
    ],
};

/// Most pairs of pins a message names
const PAIRS_SHOWN: usize = 4;

impl Check for Conn7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted pin headers and sockets with a pinout of the designer's own and at least one signal: what each supply
    /// lands on when the plug goes on turned round, so pin n meets pin N + 1 - n
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        connectors(cx)
            .into_iter()
            .filter(|part| is_unshrouded(cx, *part) && own_pinout(cx, *part))
            .filter_map(|part| turned(cx, part))
            .collect()
    }
}

/// What a supply lands on
enum Clash {
    Ground,
    /// A rail of another voltage
    Rail,
    Signal,
}

fn turned(cx: &Ctx, part: PartId) -> Option<Finding> {
    let b = cx.board();
    Rows::of(cx, part)?;
    let size = full_size(cx, part)?;
    if f64::from(size) < cx.param(&META, "pins_min") {
        return None;
    }
    let by_number: BTreeMap<u32, (PinId, NetId)> = contacts(cx, part)
        .into_iter()
        .filter_map(|(pin, net)| Some((position(cx, pin)?, (pin, net))))
        .collect();
    // With supplies and grounds alone there is no other place for them
    if by_number
        .values()
        .all(|(_, net)| cx.power().is_power_net(*net))
    {
        return None;
    }
    let mut pins = Vec::new();
    let mut nets = Vec::new();
    let mut pairs = Vec::new();
    // Those whose voltage decides
    let mut rails = BTreeSet::new();
    for (number, (pin, net)) in &by_number {
        let mirrored = size + 1 - number;
        let Some((other_pin, other)) = by_number.get(&mirrored) else {
            continue;
        };
        let Some(clash) = clash(cx, *net, *other) else {
            continue;
        };
        // Two rails meet twice
        if matches!(clash, Clash::Rail) && *number > mirrored {
            continue;
        }
        pins.extend([*pin, *other_pin]);
        nets.extend([*net, *other]);
        match clash {
            Clash::Ground => {}
            Clash::Rail => rails.extend([*net, *other]),
            Clash::Signal => rails.extend([*net]),
        }
        let what = match clash {
            Clash::Ground => "the ground",
            Clash::Rail => "the supply",
            Clash::Signal => "the signal",
        };
        pairs.push(format!(
            "{} of pin {number} onto {what} {} of pin {mirrored}",
            b.net(*net).name,
            b.net(*other).name
        ));
    }
    if pairs.is_empty() {
        return None;
    }
    let mut f = cx.finding(&META).part(part);
    for net in rails {
        if let Some(volts) = cx.power_tree().voltage(net) {
            f = f.fact(
                &b.net(net).name,
                format_si(volts.value.0.nominal, Unit::Volt),
                volts.source.clone(),
            );
        }
    }
    Some(
        f.related_pins(pins)
            .related_nets(nets)
            .message(format!(
                "header {} fits a plug turned round, which puts {}",
                b.part(part).designator,
                first_of(&pairs, PAIRS_SHOWN)
            ))
            .fix(format!(
                "a shrouded, keyed connector, or an order that a turn does not change: pin n meets pin {} - n, so give those two places the same supply, both ground, or leave the one opposite a supply open",
                size + 1
            ))
            .build(),
    )
}

/// The number of contacts when they are numbered from 1 without a gap. A header with a pin left out may be keyed by
/// it.
fn full_size(cx: &Ctx, part: PartId) -> Option<u32> {
    let b = cx.board();
    let mut numbers = b
        .part(part)
        .pins
        .iter()
        .filter(|p| !is_shell_pin(b.pin(**p)))
        .map(|p| position(cx, *p))
        .collect::<Option<Vec<u32>>>()?;
    numbers.sort_unstable();
    numbers.dedup();
    let size = u32::try_from(numbers.len()).ok()?;
    numbers.iter().copied().eq(1..=size).then_some(size)
}

/// What goes wrong when the supply `net` meets `other`; `None` for no supply, a harmless pair or an unknown voltage
fn clash(cx: &Ctx, net: NetId, other: NetId) -> Option<Clash> {
    let power = cx.power();
    let supply = power
        .rails
        .get(&net)
        .is_some_and(|r| r.kind != RailKind::Reference);
    if !supply || net == other {
        return None;
    }
    if power.is_ground(other) {
        return Some(Clash::Ground);
    }
    let span = |net: NetId| Some(cx.power_tree().voltage(net)?.value.0);
    let volts = span(net)?;
    if power.is_rail(other) {
        let gap = (volts.nominal - span(other)?.nominal).abs();
        return (gap > cx.param(&META, "rails_apart_min")).then_some(Clash::Rail);
    }
    // A negative supply is as bad for a signal as a high one
    let most = volts.max.max(-volts.min);
    (most > cx.param(&META, "logic_max")).then_some(Clash::Signal)
}

inventory::submit!(Registered(&Conn7));

#[cfg(test)]
mod tests {
    #[test]
    fn headers_turned_round() {
        // J1 with 5 V opposite a signal, J2 with 3.3 V opposite ground, J3 (two rows) with 5 V opposite 3.3 V.
        // Right: J4 the same turned round, J5 with 3.3 V opposite a signal, J6 with a shroud, J7 with pin 2 left
        // out as a key, J8 with supplies alone
        let found = crate::testing::fingerprints(&super::Conn7, "conn-7_turned_plugs");
        assert_eq!(
            found,
            ["CONN-7:part J1", "CONN-7:part J2", "CONN-7:part J3"],
            "{found:?}"
        );
    }
}
