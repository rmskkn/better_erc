//! `LOGIC-5` Dependency loops in bring-up, update or recovery

use crate::boot::boot_6_exit::{Exit, HeldOff, causes, exit, held_off};
use crate::dbg::debug_pins::{DebugLine, DebugPort};
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::Cause as StateCause;
use erc_model::{PartId, PinId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Logic5;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-5",
    category: "LOGIC",
    severity: Severity::Error,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &["SEQ-2"],
    params: &[],
};

impl Check for Logic5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two loops. Controllers that cannot start before their own firmware, or that of each other, has turned on their
    /// supply or released their reset: one finding for the controllers of a loop. And a controller whose debug port
    /// leaves the board only through a part that its own firmware has to wake.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let waits = waits(cx);
        let mut out: Vec<Finding> = loops(&waits)
            .iter()
            .map(|parts| start_finding(cx, parts, &waits))
            .collect();
        out.extend(controllers(cx).filter_map(|mcu| debug_finding(cx, mcu)));
        out
    }
}

/// The fitted MCUs, SoCs and FPGAs
fn controllers<'c>(cx: &'c Ctx) -> impl Iterator<Item = PartId> + 'c {
    cx.view()
        .fitted_components()
        .filter(|part| cx.classes().get(*part).is_programmable())
}

/// What a controller cannot start without: a pin that another part's firmware, or its own, has to drive
struct Wait {
    held: HeldOff,
    /// The pin turns on the controller's supply; else it is the controller's reset
    supply: bool,
}

/// What each controller waits for, by the part whose firmware ends the wait
type Waits = BTreeMap<PartId, BTreeMap<PartId, Vec<Wait>>>;

fn waits(cx: &Ctx) -> Waits {
    let mut out = Waits::new();
    let mut add = |waiting: PartId, held: HeldOff, supply: bool| {
        let by = held
            .driver_part(cx)
            .filter(|p| cx.classes().get(*p).is_programmable());
        if let Some(by) = by {
            out.entry(waiting)
                .or_default()
                .entry(by)
                .or_default()
                .push(Wait { held, supply });
        }
    };
    for part in controllers(cx) {
        let resets = cx
            .pins()
            .of_part(cx.view(), part, |what| matches!(what, PinUse::Reset { .. }));
        for held in resets.filter_map(|pin| held_off(cx, pin)) {
            add(part, held, false);
        }
    }
    let enables: BTreeSet<PinId> = cx
        .power_tree()
        .converters
        .iter()
        .filter_map(|c| c.enable)
        .collect();
    for enable in enables {
        let Some(held) = held_off(cx, enable) else {
            continue;
        };
        for part in without_supply(cx, &held.drivers) {
            add(part, held.clone(), true);
        }
    }
    out
}

/// The controllers without any supply while one of `drivers` switches off what it switches
fn without_supply(cx: &Ctx, drivers: &[PinId]) -> BTreeSet<PartId> {
    let states = cx.power_states();
    states
        .states
        .iter()
        .filter(|state| {
            state.causes.len() == 1
                && state.causes.iter().all(
                    |cause| matches!(cause, StateCause::SwitchedOff(pin) if drivers.contains(pin)),
                )
        })
        .flat_map(|state| states.unpowered(state, cx.power_tree(), cx.board()))
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_programmable())
        .collect()
}

/// The shortest loops of controllers that wait for each other, each once, in the order of the wait
fn loops(waits: &Waits) -> Vec<Vec<PartId>> {
    let mut seen = BTreeSet::new();
    waits
        .keys()
        .filter_map(|start| loop_from(waits, *start))
        .filter(|parts| seen.insert(parts.iter().copied().collect::<BTreeSet<PartId>>()))
        .collect()
}

/// The shortest way over the waits from a controller back to it
fn loop_from(waits: &Waits, start: PartId) -> Option<Vec<PartId>> {
    let mut reached = BTreeSet::new();
    let mut queue = VecDeque::from([vec![start]]);
    while let Some(way) = queue.pop_front() {
        let at = way.last()?;
        for next in waits.get(at).into_iter().flat_map(BTreeMap::keys) {
            if *next == start {
                return Some(way);
            }
            if reached.insert(*next) {
                let mut longer = way.clone();
                longer.push(*next);
                queue.push_back(longer);
            }
        }
    }
    None
}

fn start_finding(cx: &Ctx, parts: &[PartId], waits: &Waits) -> Finding {
    let mut f = cx.finding(&META).parts(parts.iter().copied());
    let mut reasons = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let next = parts[(i + 1) % parts.len()];
        let own = waits.get(part).and_then(|by| by.get(&next));
        for wait in own.into_iter().flatten() {
            let held = &wait.held;
            f = f
                .related_pins([held.pin])
                .related_pins(held.drivers.iter().copied())
                .related_parts(held.pulls.iter().copied())
                .related_parts([cx.board().pin(held.pin).part]);
            let what = if wait.supply {
                format!("which leaves {} without a supply", designators(cx, [*part]))
            } else {
                format!("which leaves {} in reset", designators(cx, [*part]))
            };
            reasons.push(format!("{}, {what}", held.text(cx)));
        }
    }
    let who = if let [part] = parts {
        format!(
            "{} waits for its own firmware and never starts",
            designators(cx, [*part])
        )
    } else {
        format!(
            "{} wait for each other's firmware and never start",
            designators(cx, parts.iter().copied())
        )
    };
    f.message(format!("{who}: {}", and_list(&reasons)))
        .fix("a pull to the level that lets the controller start, or a start by something else such as a button or a supervisor")
        .candidate()
        .build()
}

/// The finding on a controller whose data and clock lines of the debug port reach no probe before its firmware runs
fn debug_finding(cx: &Ctx, mcu: PartId) -> Option<Finding> {
    let port = DebugPort::of(cx, mcu)?;
    let one = |line| {
        let mut pins = port.of_line(line);
        let pin = pins.next()?;
        pins.next().is_none().then_some(pin)
    };
    let lines = [one(DebugLine::Data)?, one(DebugLine::Clock)?];
    let Exit::Blocked(parts) = exit(cx, mcu, &lines) else {
        return None;
    };
    let who = designators(cx, [mcu]);
    let mut f = cx
        .finding(&META)
        .part(mcu)
        .parts(parts.iter().copied())
        .related_pins(lines);
    let mut reasons = Vec::new();
    for part in &parts {
        for cause in causes(cx, *part, mcu) {
            f = f.related_pins(cause.pins()).related_parts(cause.parts());
            reasons.push(cause.text(cx, *part, mcu));
        }
    }
    Some(
        f.message(format!(
            "the debug port of {who}, {}, leaves the board only through {}, which the firmware of {who} has to turn on: {}. Without working firmware no probe reaches {who}",
            pin_list(cx, &lines),
            designators(cx, parts.iter().copied()),
            and_list(&reasons)
        ))
        .fix("a pull that keeps the part on the debug lines on, or a debug connector in front of it")
        .candidate()
        .build(),
    )
}

inventory::submit!(Registered(&Logic5));

#[cfg(test)]
mod tests {
    #[test]
    fn controllers_that_wait_for_themselves() {
        // U1 turns on the regulator of its own supply, U3 and U4 hold each other in reset, U5 has its debug port
        // behind a switch that it enables itself. Right: U6 with a button that starts its regulator too, U8 held in
        // reset by U9 alone, U10 with its debug port behind a switch that is on by default
        let found = crate::testing::fingerprints(&super::Logic5, "logic-5_waiting_controllers");
        assert_eq!(
            found,
            [
                "LOGIC-5:part U1",
                "LOGIC-5:part U3|part U4",
                "LOGIC-5:part U5|part U7"
            ],
            "{found:?}"
        );
    }
}
