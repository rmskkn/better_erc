//! `LIB-10` Exposed pad connected wrongly

use crate::meta::*;
use crate::package_pins::{ExposedPad, Wanted, connected, exposed_pads};
use crate::required::joined;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_analysis::power::{GroundKind, NameRole, read_name};
use erc_model::part_data::RequiredTo;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Lib10;

static META: CheckMeta = CheckMeta {
    id: "LIB-10",
    category: "LIB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &["WIRE-8"],
    params: &[],
};

/// The place the datasheet ties the pad to
struct Goal {
    /// `ground`, `a supply`, or the pins
    text: String,
    pins: Vec<PinId>,
}

impl Goal {
    /// `None` when the symbol lacks the pin the pad belongs on
    fn of(cx: &Ctx, part: PartId, to: &RequiredTo) -> Option<Goal> {
        Some(match to {
            RequiredTo::Ground => Goal {
                text: "ground".to_owned(),
                pins: Vec::new(),
            },
            RequiredTo::Supply => Goal {
                text: "a supply".to_owned(),
                pins: Vec::new(),
            },
            RequiredTo::Pin(name) => {
                let pins = named_pins(cx.view(), part, std::slice::from_ref(name));
                if pins.is_empty() {
                    return None;
                }
                Goal {
                    text: format!("the net of {}", pin_list(cx, &pins)),
                    pins,
                }
            }
        })
    }

    /// Whether `net` is there, directly or through a part without resistance
    fn reached(&self, cx: &Ctx, to: &RequiredTo, net: NetId) -> bool {
        joined(cx, [net], false).iter().any(|n| match to {
            RequiredTo::Ground => cx.power().is_ground(*n),
            RequiredTo::Supply => cx.power().is_rail(*n),
            RequiredTo::Pin(_) => self.pins.iter().any(|p| cx.board().pin(*p).net == Some(*n)),
        })
    }
}

/// A pad pin named as a ground: WIRE-14 reports it off the ground nets
fn ground_named(cx: &Ctx, pin: PinId) -> bool {
    match read_name(&cx.board().pin(pin).name, false).role {
        NameRole::Ground(kind) => !matches!(kind, GroundKind::Chassis | GroundKind::Earth),
        _ => false,
    }
}

/// The finding on `pins` of a pad, on `nets` when they are connected
fn finding(
    cx: &Ctx,
    part: PartId,
    pad: &ExposedPad,
    pins: Vec<PinId>,
    nets: BTreeSet<NetId>,
    goal: Option<&Goal>,
) -> Finding {
    let b = cx.board();
    let is = if pins.len() == 1 { "is" } else { "are" };
    let state = if nets.is_empty() {
        "not connected".to_owned()
    } else {
        let names: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
        format!("on {}", and_list(&names))
    };
    let (wants, stated, fix) = match goal {
        Some(goal) => (
            format!("the datasheet requires the exposed pad on {}", goal.text),
            format!("tied to {}", goal.text),
            "connect the pad where the datasheet asks, and solder it",
        ),
        None => (
            "the datasheet asks to leave the exposed pad open".to_owned(),
            "left open".to_owned(),
            "take the pad off the net and put a no-connect flag on it",
        ),
    };
    cx.finding(&META)
        .part(part)
        .message(format!("{} {is} {state}; {wants}", pin_list(cx, &pins)))
        .pins(pins)
        .nets(nets)
        .related_pins(goal.into_iter().flat_map(|g| g.pins.iter().copied()))
        .fact(
            "exposed pad",
            format!("{stated} ({})", pad.doc),
            pad.source.clone(),
        )
        .fix(fix)
        .build()
}

/// What is wrong with one pad
fn judge(cx: &Ctx, part: PartId, pad: &ExposedPad) -> Vec<Finding> {
    let mut open = Vec::new();
    let mut wrong = Vec::new();
    let mut nets = BTreeSet::new();
    let goal = match pad.wanted {
        Wanted::Free => return Vec::new(),
        Wanted::Open => {
            for pin in &pad.pins {
                if let Some(net) = connected(cx, *pin, &pad.pins) {
                    wrong.push(*pin);
                    nets.insert(net);
                }
            }
            None
        }
        Wanted::Tied(to) => {
            let Some(goal) = Goal::of(cx, part, to) else {
                return Vec::new();
            };
            for pin in &pad.pins {
                match connected(cx, *pin, &pad.pins) {
                    Some(net) if goal.reached(cx, to, net) => {}
                    Some(_) if *to == RequiredTo::Ground && ground_named(cx, *pin) => {}
                    Some(net) => {
                        wrong.push(*pin);
                        nets.insert(net);
                    }
                    // A pad with a no-connect flag is WIRE-9's
                    None if cx.board().pin(*pin).no_connect => {}
                    None => open.push(*pin),
                }
            }
            Some(goal)
        }
    };
    let mut out = Vec::new();
    if !open.is_empty() {
        out.push(finding(cx, part, pad, open, BTreeSet::new(), goal.as_ref()));
    }
    if !wrong.is_empty() {
        out.push(finding(cx, part, pad, wrong, nets, goal.as_ref()));
    }
    out
}

impl Check for Lib10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The exposed pads of fitted parts whose data says where the pad goes: open or on another net where it must be
    /// tied, on any net where it must stay open
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .flat_map(|part| {
                exposed_pads(cx, part)
                    .iter()
                    .flat_map(|pad| judge(cx, part, pad))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib10));

#[cfg(test)]
mod tests {
    #[test]
    fn pads_on_the_wrong_net() {
        // U1: open; U2: on a signal; U5: tied although it must stay open. Right: U3 on ground, U4 on ground through a
        // net tie's 0 Ω, U6 open. U7: open with a no-connect flag, which is WIRE-9's
        let found = crate::testing::fingerprints(&super::Lib10, "lib-10_exposed_pads");
        assert_eq!(
            found,
            [
                "LIB-10:net /PAD_NET|part U2|pin U2.17",
                "LIB-10:net GND|part U5|pin U5.29",
                "LIB-10:part U1|pin U1.17",
            ],
            "{found:?}"
        );
    }
}
