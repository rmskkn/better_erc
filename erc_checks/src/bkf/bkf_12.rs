//! `BKF-12` Pull-up to a rail that can be off on a line that stays in use

use super::bkf_clamps::supply;
use crate::i2c::offbus_devices::{off_while, on_meanwhile};
use crate::io::net_pulls;
use crate::lvl::level_links::Network;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::BusIdx;
use erc_analysis::pins::Drive;
use erc_analysis::power_states::OffWhile;
use erc_model::{Fact, NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf12;

static META: CheckMeta = CheckMeta {
    id: "BKF-12",
    category: "BKF",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &["BKF-7"],
    params: &[Param {
        name: "high_min",
        default: 0.7,
        unit: "",
        doc: "the smallest share of its usual high level that a line still needs with the rail of a pull-up at 0 V: the high threshold of a CMOS input",
        choices: &[],
    }],
};

/// A pin on a line and the supply it refers to
struct User {
    pin: PinId,
    supply: Fact<NetId>,
}

/// A line that powered parts still use while the rail of one of its pull-ups is off
struct Line {
    /// The segment of an I2C bus it belongs to
    bus: Option<BusIdx>,
    /// The nets with the pins that use it
    nets: BTreeSet<NetId>,
    pulls: BTreeSet<PartId>,
    users: Vec<User>,
    why: Fact<OffWhile>,
    /// The high level that is left, as a share of the usual one
    share: f64,
}

impl Check for Bkf12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lines with a pull-up to a rail that can be off while two parts on the line keep their supply, one of them
    /// able to pull it low only: an open-drain output, or any part on an I2C bus. The lines of one I2C segment make
    /// one finding per rail, the other lines on a rail another one. A line with a resistor to ground is a divider and
    /// left out, and so is one that a powered push-pull output holds.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut groups: BTreeMap<(Option<BusIdx>, NetId), Vec<Line>> = BTreeMap::new();
        let mut done: BTreeSet<NetId> = BTreeSet::new();
        for i in 0..cx.board().nets.len() {
            let net = NetId::from_index(i);
            if done.contains(&net)
                || cx.power().is_power_net(net)
                || net_pulls(cx, net).up.is_empty()
            {
                continue;
            }
            let Some(network) = Network::around(cx, net) else {
                continue;
            };
            done.extend(&network.nets);
            if network.grounded(cx) {
                continue;
            }
            for rail in network.pull_up_rails(cx) {
                if let Some(line) = line(cx, &network, rail) {
                    groups.entry((line.bus, rail)).or_default().push(line);
                }
            }
        }
        groups
            .iter()
            .filter_map(|((bus, rail), lines)| finding(cx, *bus, *rail, lines))
            .collect()
    }
}

/// What `rail` being off does to a line that is pulled up to it; `None` when it keeps its level or nobody uses it
fn line(cx: &Ctx, network: &Network, rail: NetId) -> Option<Line> {
    let b = cx.board();
    let bus = segment_of(cx, network);
    let users: Vec<User> = network
        .nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            cx.fitted(part) && cx.classes().get(part).is_ic()
        })
        .filter_map(|pin| {
            Some(User {
                pin,
                supply: supply(cx, pin)?,
            })
        })
        .collect();
    let why = users.iter().find_map(|user| {
        let why = off_while(cx, rail, user.supply.value)?;
        in_use(cx, &users, &why.value, bus.is_some()).then_some(why)
    })?;
    let on = |net: NetId| net != rail && on_meanwhile(cx, &why.value, net);
    let users: Vec<User> = users
        .into_iter()
        .filter(|user| on(user.supply.value))
        .collect();
    let at = b.pin(users.first()?.pin).net?;
    let level = |off_too: bool| {
        let volts = |net: NetId| {
            if off_too && !on(net) {
                Some(0.0)
            } else {
                cx.power_tree().volts(net)
            }
        };
        network.level_with(cx, None, at, &volts)
    };
    let (usual, _) = level(false)?;
    let (left, _) = level(true)?;
    if usual <= 0.0 || left >= cx.param(&META, "high_min") * usual {
        return None;
    }
    let pulls = network
        .nets
        .iter()
        .flat_map(|net| net_pulls(cx, *net).up)
        .filter(|pull| pull.to == rail && pull.via.is_none())
        .map(|pull| pull.part)
        .collect();
    Some(Line {
        bus,
        nets: users
            .iter()
            .filter_map(|user| b.pin(user.pin).net)
            .collect(),
        pulls,
        users,
        why,
        share: left / usual,
    })
}

/// The first bus of the I2C segment that a line belongs to
fn segment_of(cx: &Ctx, network: &Network) -> Option<BusIdx> {
    let i2c = cx.i2c();
    let bus = i2c
        .buses
        .iter()
        .position(|bus| network.nets.contains(&bus.scl) || network.nets.contains(&bus.sda))?;
    i2c.direct_segment(bus)?.first().copied()
}

/// Whether two parts with a supply in the state of `why` share the line, one of which only ever pulls it low, and none
/// drives it high
fn in_use(cx: &Ctx, users: &[User], why: &OffWhile, i2c: bool) -> bool {
    let powered: Vec<&User> = users
        .iter()
        .filter(|user| user.supply.value != why.off && on_meanwhile(cx, why, user.supply.value))
        .collect();
    let parts: BTreeSet<PartId> = powered
        .iter()
        .map(|user| cx.board().pin(user.pin).part)
        .collect();
    let drives = |wanted: &[Drive]| {
        powered.iter().any(|user| {
            cx.pins()
                .drive(user.pin)
                .is_some_and(|d| wanted.contains(&d))
        })
    };
    parts.len() > 1
        && (i2c
            || drives(&[Drive::OpenDrain])
                && !drives(&[Drive::PushPull, Drive::Tristate, Drive::OpenSource]))
}

fn finding(cx: &Ctx, bus: Option<BusIdx>, rail: NetId, lines: &[Line]) -> Option<Finding> {
    let b = cx.board();
    let first = lines.first()?;
    let name = &b.net(rail).name;
    let nets: BTreeSet<NetId> = match bus.and_then(|i| cx.i2c().direct_segment(i)) {
        Some(segment) => segment
            .iter()
            .map(|i| &cx.i2c().buses[*i])
            .flat_map(|bus| [bus.scl, bus.sda])
            .collect(),
        None => lines.iter().flat_map(|line| line.nets.clone()).collect(),
    };
    let names: Vec<&str> = nets.iter().map(|net| b.net(*net).name.as_str()).collect();
    let pulls: BTreeSet<PartId> = lines.iter().flat_map(|line| line.pulls.clone()).collect();
    let users: BTreeSet<PinId> = lines
        .iter()
        .flat_map(|line| line.users.iter().map(|user| user.pin))
        .collect();
    let users: Vec<PinId> = users.into_iter().collect();
    let share = lines.iter().map(|line| line.share).fold(f64::MAX, f64::min);
    let left = if share <= 0.0 {
        "nothing else pulls it up, so it reads low".to_owned()
    } else {
        format!(
            "its high level falls to {:.0} % of the usual one",
            share * 100.0
        )
    };
    let mut f = cx
        .finding(&META)
        .nets(nets.iter().copied())
        .net(rail)
        .related_parts(pulls.iter().copied())
        .related_pins(users.iter().copied())
        .input("high level", format!("{share:.2}"));
    for line in lines {
        let why = &line.why.value;
        f = f.related_parts(why.parts(b)).related_pins(why.pins());
        for user in &line.users {
            f = f.fact(
                format!("{} supply", b.pin_name(user.pin)),
                &b.net(user.supply.value).name,
                user.supply.source.clone(),
            );
        }
    }
    Some(
        f.message(format!(
            "{}: {} {} up to {name}, which is off when {}, while {} still use the line: {left}",
            and_list(&names),
            designators(cx, pulls.iter().copied()),
            if pulls.len() == 1 { "pulls" } else { "pull" },
            first.why.value.reason(b),
            pin_list(cx, &users),
        ))
        .fact(
            format!("{name} off"),
            &first.why.value.state,
            first.why.source.clone(),
        )
        .fact(
            format!("{name} while off"),
            "0 V",
            Provenance::Derived {
                rule: "a rail without supply is held low by what it feeds".to_owned(),
            },
        )
        .fix("pull up to a rail that stays on, that of the line's receiver, and isolate the parts that switch off")
        .build(),
    )
}

inventory::submit!(Registered(&Bkf12));

#[cfg(test)]
mod tests {
    #[test]
    fn pull_ups_to_a_switched_rail() {
        // /INT_N (R5 to the switched rail, U4 and the controller stay on) and the bus /A (R1, R2). Right: /INT_OK
        // (pulled to the rail that stays on), /INT_SENS (only the controller is left), /INT_TWO (a stronger pull-up
        // to the rail that stays on), /SENSE (a divider)
        let found = crate::testing::fingerprints(&super::Bkf12, "bkf-12_pull_ups_to_switched_rail");
        assert_eq!(
            found,
            [
                "BKF-12:net +3V3_SENS|net /A_SCL|net /A_SDA",
                "BKF-12:net +3V3_SENS|net /INT_N",
            ],
            "{found:?}"
        );
    }
}
