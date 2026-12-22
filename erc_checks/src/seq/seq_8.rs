//! `SEQ-8` Reset of a multi-rail part released by an RC alone

use crate::meta::*;
use crate::rail::enable_net::ControlNet;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::part_data::{PinData, PullSide};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Seq8;

static META: CheckMeta = CheckMeta {
    id: "SEQ-8",
    category: "SEQ",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Seq8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The reset pins a datasheet wants held until every supply is valid, on parts with several supplies, that only
    /// resistors, capacitors, diodes and buttons act on
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            if !cx.fitted(*part) {
                continue;
            }
            for data in &entry.data.pins {
                if data.held_until_powered != Some(true) {
                    continue;
                }
                let rails = supplies(cx, *part);
                let [pin] = named_pins(cx.view(), *part, &data.names)[..] else {
                    continue;
                };
                if rails.len() < 2 {
                    continue;
                }
                if let Some(hold) = hold(cx, pin, data)
                    && nothing_waits(cx, &rails, &hold)
                {
                    out.push(finding(cx, pin, &rails, &hold, &data.doc));
                }
            }
        }
        out
    }
}

/// A supply of the part: the net its pins are on, with the nets joined to it
struct Supply {
    net: NetId,
    joined: BTreeSet<NetId>,
}

/// The part's supplies, those behind ferrites, fuses and small resistors of one another counted once
fn supplies(cx: &Ctx, part: PartId) -> Vec<Supply> {
    let b = cx.board();
    let mut out: Vec<Supply> = Vec::new();
    for pin in cx.pins().of_part(cx.view(), part, |u| u == PinUse::Supply) {
        let Some(net) = b.pin(pin).net else { continue };
        if cx.power().is_ground(net) || out.iter().any(|s| s.joined.contains(&net)) {
            continue;
        }
        out.push(Supply {
            net,
            joined: joined(cx, net),
        });
    }
    out
}

/// The nets that rise together with `net`
fn joined(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let passes = |l: &Link| match l.kind {
        LinkKind::Ferrite | LinkKind::Fuse | LinkKind::Inductor => true,
        LinkKind::Resistor => l.ohms.is_some_and(|ohms| ohms <= MAX_FEED_OHMS),
        _ => l.transparent(),
    };
    cx.feeds().region([net], &passes).into_keys().collect()
}

/// What acts on a reset that nothing else drives
#[derive(Default)]
struct Hold {
    /// The rails its pull-ups lead to
    up: BTreeSet<NetId>,
    resistors: BTreeSet<PartId>,
    capacitors: BTreeSet<PartId>,
}

/// `None` when a part that may wait for a supply, or whose effect is not known, is on the reset
fn hold(cx: &Ctx, pin: PinId, data: &PinData) -> Option<Hold> {
    let b = cx.board();
    let own = b.pin(pin).part;
    let mut out = Hold::default();
    let start = b.pin(pin).net?;
    // Tied to a rail it is no RC, and a ground keeps the part in reset
    if cx.power().is_power_net(start) {
        return None;
    }
    let mut seen = BTreeSet::from([start]);
    let mut open = vec![start];
    let mut clamps: BTreeSet<NetId> = BTreeSet::new();
    while let Some(net) = open.pop() {
        for other in net_pins(b, net).map(|p| b.pin(p).part) {
            let passive = matches!(
                cx.classes().get(other),
                PartClass::Resistor
                    | PartClass::Capacitor { .. }
                    | PartClass::Diode { .. }
                    | PartClass::Switch { .. }
                    | PartClass::TestPoint
            );
            if other != own && cx.fitted(other) && !passive {
                return None;
            }
        }
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            match edge.element {
                Element::Capacitor(_) => {
                    out.capacitors.insert(edge.part);
                }
                Element::Diode | Element::Zener if !cx.power().is_ground(far) => {
                    clamps.insert(far);
                }
                Element::Resistor(_) | Element::Short => {
                    out.resistors.insert(edge.part);
                    if cx.power().is_rail(far) {
                        out.up.insert(far);
                    } else if !cx.power().is_ground(far) && seen.insert(far) {
                        open.push(far);
                    }
                }
                _ => {}
            }
        }
    }
    // A diode to the rail of the pull-up empties the capacitor; one to another net may hold the reset down
    let pulled = !out.up.is_empty()
        || data
            .pull
            .as_ref()
            .is_some_and(|pull| pull.side == PullSide::Up);
    (pulled && clamps.is_subset(&out.up)).then_some(out)
}

/// Whether the reset can rise before a supply does: for each rail that may pull it up, another supply of the part
/// does not have to be there first. With the part's own pull-up alone any of its supplies may be that rail.
fn nothing_waits(cx: &Ctx, rails: &[Supply], hold: &Hold) -> bool {
    let sources: BTreeSet<NetId> = if hold.up.is_empty() {
        rails.iter().map(|s| s.net).collect()
    } else {
        hold.up.clone()
    };
    sources.into_iter().all(|source| {
        before(cx, source).is_some_and(|earlier| {
            rails
                .iter()
                .any(|s| !s.joined.iter().any(|n| earlier.contains(n)))
        })
    })
}

/// The nets that have to be up before `rail` is, `rail` included: the inputs and enables of the converters that make
/// it, and so on. `None` when a power-good output or another part switches one of these converters.
fn before(cx: &Ctx, rail: NetId) -> Option<BTreeSet<NetId>> {
    let mut seen = joined(cx, rail);
    let mut open: Vec<NetId> = seen.iter().copied().collect();
    while let Some(net) = open.pop() {
        for converter in &cx.power_tree().converters {
            if converter.output != Some(net) {
                continue;
            }
            let mut needed: BTreeSet<NetId> = converter.inputs.clone();
            if let Some(enable) = converter.enable {
                let control = ControlNet::of(cx, enable)?;
                if control.pulled_low || control.open_ended || !control.drivers.is_empty() {
                    return None;
                }
                needed.extend(control.ends);
                needed.extend(control.feeds);
            }
            for net in needed.into_iter().filter(|n| !cx.power().is_ground(*n)) {
                for near in joined(cx, net) {
                    if seen.insert(near) {
                        open.push(near);
                    }
                }
            }
        }
    }
    Some(seen)
}

fn finding(cx: &Ctx, pin: PinId, rails: &[Supply], hold: &Hold, doc: &str) -> Finding {
    let b = cx.board();
    let name = pin_list(cx, &[pin]);
    let names: Vec<&str> = rails.iter().map(|s| b.net(s.net).name.as_str()).collect();
    let parts: BTreeSet<PartId> = hold.resistors.union(&hold.capacitors).copied().collect();
    let by = if parts.is_empty() {
        "nothing but its own pull-up".to_owned()
    } else {
        format!("{} alone", designators(cx, parts.iter().copied()))
    };
    let from = if hold.up.is_empty() {
        String::new()
    } else {
        let up: Vec<&str> = hold.up.iter().map(|n| b.net(*n).name.as_str()).collect();
        format!(" from {}", and_list(&up))
    };
    cx.finding(&META)
        .pin(pin)
        .related_parts(parts)
        .related_nets(rails.iter().map(|s| s.net))
        .related_nets(hold.up.iter().copied())
        .message(format!(
            "{name} is released by {by}{from}: nothing holds the reset until all of {} are valid",
            and_list(&names)
        ))
        .fact(
            format!("{name} held until every supply is valid"),
            "required",
            Provenance::Datasheet {
                doc: doc.to_owned(),
            },
        )
        .fix("a supervisor on the supply that comes up last, or the power-good outputs of the regulators wired together, on the reset; a capacitor may stay as a filter")
        .build()
}

inventory::submit!(Registered(&Seq8));

#[cfg(test)]
mod tests {
    #[test]
    fn resets_that_wait_for_one_rail() {
        // U1 on a resistor and a capacitor, U2 on a capacitor and its own pull-up. Right: U3 (a supervisor),
        // U4 (its reset rises with the rail that the other one enables), U5 (one supply), U6 (an MCU holds the reset)
        let found = crate::testing::fingerprints(&super::Seq8, "seq-8_reset_by_rc");
        assert_eq!(found, ["SEQ-8:pin U1.3", "SEQ-8:pin U2.3"], "{found:?}");
    }
}
