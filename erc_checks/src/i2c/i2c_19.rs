//! `I2C-19` Pull-ups of a segment to a rail that can be off while the rest of the bus is on

use super::offbus_devices::{off_while, on_meanwhile};
use super::{lines, names};
use crate::io::io_levels::control;
use crate::io::net_pulls;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::i2c::{BusIdx, Node, PullUp};
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::OffWhile;
use erc_model::part_data::PullSide;
use erc_model::{Fact, NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct I2c19;

static META: CheckMeta = CheckMeta {
    id: "I2C-19",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &["BKF-12"],
    params: &[],
};

/// A translator that still joins a segment without its pull-ups to one that is on
struct Joint {
    part: PartId,
    /// The pins that turn it on
    enables: Vec<PinId>,
    other: BTreeSet<BusIdx>,
    pull_up: PullUp,
    why: Fact<OffWhile>,
}

impl Check for I2c19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The segments behind a translator, buffer or isolator that stays on while the rail of all their pull-ups is off
    /// and the other side is pulled up. A part that firmware enables, or whose own supply goes off too, may open the
    /// bus and is left out; a pair of transistors is `BKF-3`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let mut out = Vec::new();
        for segment in &i2c.direct_segments {
            let pull_ups = i2c.pull_ups(segment);
            let Some((_, pull_up)) = pull_ups.first() else {
                continue;
            };
            if pull_ups.iter().any(|(_, other)| other.rail != pull_up.rail) {
                continue;
            }
            let joint = segment.iter().find_map(|bus| {
                i2c.buses[*bus].nodes.iter().find_map(|node| match node {
                    Node::Translator { part, other_side } => {
                        joint(cx, *bus, pull_up.rail, *part, *other_side)
                    }
                    _ => None,
                })
            });
            if let Some(joint) = joint {
                out.push(finding(cx, segment, pull_up, &joint));
            }
        }
        out
    }
}

/// The translator between `bus`, whose pull-ups go to `rail`, and `other_side`, when it passes signals in a state with
/// `rail` off and the other side's pull-ups on
fn joint(cx: &Ctx, bus: BusIdx, rail: NetId, part: PartId, other_side: BusIdx) -> Option<Joint> {
    let i2c = cx.i2c();
    let other = i2c.direct_segment(other_side)?;
    let (own, far) = (&i2c.buses[bus], &i2c.buses[other_side]);
    let element = cx
        .conduction()
        .edges_at(own.scl)
        .find(|edge| edge.part == part && edge.far(own.scl) == far.scl)?
        .element;
    i2c.pull_ups(other).into_iter().find_map(|(_, pull_up)| {
        let why = off_while(cx, rail, pull_up.rail)?;
        let enables = passes(cx, part, element, &why.value)?;
        Some(Joint {
            part,
            enables,
            other: other.clone(),
            pull_up,
            why,
        })
    })
}

/// The enables that hold a translator on in the state of `why`; `None` when it is off, or something not known decides.
/// A driving part needs all its supplies. A pass gate needs its gate high: one that shares its bias with a reference
/// pin follows the lower side, so only an enable that a rail or a pull-up alone sets counts.
fn passes(cx: &Ctx, part: PartId, element: Element, why: &OffWhile) -> Option<Vec<PinId>> {
    let b = cx.board();
    let supplies: BTreeSet<NetId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Supply)
        .filter_map(|pin| b.pin(pin).net)
        .collect();
    if !supplies.iter().all(|net| on_meanwhile(cx, why, *net)) {
        return None;
    }
    let enables: Vec<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |u| {
            u.is_enable() || matches!(u, PinUse::OutputEnable { .. })
        })
        .collect();
    let known = match element {
        Element::PassGate => !enables.is_empty(),
        Element::Buffered | Element::Isolated => !supplies.is_empty(),
        _ => false,
    };
    let on = enables.iter().all(|pin| {
        let active = cx.pins().what(*pin).and_then(PinUse::runs_high);
        active.is_some() && level(cx, *pin, why) == active
    });
    (known && on).then_some(enables)
}

/// The level that rails, a ground, pulls or the part itself give a control pin in the state of `why`
fn level(cx: &Ctx, pin: PinId, why: &OffWhile) -> Option<bool> {
    let power = cx.power();
    let inner = || {
        let pull = cx.pins().get(pin)?.pull.as_ref()?;
        Some(pull.value.side == PullSide::Up)
    };
    let Some(net) = cx.board().pin(pin).net else {
        return inner();
    };
    if power.is_ground(net) {
        return Some(false);
    }
    if power.is_rail(net) {
        return cx
            .power_states()
            .has_origin(net)
            .then(|| on_meanwhile(cx, why, net));
    }
    let set = control(cx, net, &[pin]);
    if set.is_open() {
        return inner();
    }
    if set.held || !set.loose.is_empty() || set.up == set.down {
        return None;
    }
    if set.down {
        return Some(false);
    }
    let pulls = net_pulls(cx, net);
    let known = pulls.switched.is_empty()
        && pulls
            .up
            .iter()
            .all(|pull| cx.power_states().has_origin(pull.to));
    known.then(|| pulls.up.iter().any(|pull| on_meanwhile(cx, why, pull.to)))
}

fn finding(cx: &Ctx, segment: &BTreeSet<BusIdx>, pull_up: &PullUp, joint: &Joint) -> Finding {
    let b = cx.board();
    let why = &joint.why.value;
    let (off, on) = (&b.net(pull_up.rail).name, &b.net(joint.pull_up.rail).name);
    cx.finding(&META)
        .nets(
            segment
                .iter()
                .flat_map(|i| lines(&cx.i2c().buses[*i])),
        )
        .net(pull_up.rail)
        .related_parts([pull_up.scl, pull_up.sda, joint.part])
        .related_pins(joint.enables.iter().copied())
        .related_nets(
            joint
                .other
                .iter()
                .flat_map(|i| lines(&cx.i2c().buses[*i])),
        )
        .related_nets([joint.pull_up.rail])
        .related_parts(why.parts(b))
        .related_pins(why.pins())
        .message(format!(
            "I2C bus {}: {} pull it up to {off}, which is off when {}, while {} stays on and joins it to {}, pulled up to {on}: the segment without pull-ups drags that side low",
            names(cx, segment),
            designators(cx, [pull_up.scl, pull_up.sda]),
            why.reason(b),
            designators(cx, [joint.part]),
            names(cx, &joint.other),
        ))
        .fact(
            format!("{off} off while {on} is on"),
            &why.state,
            joint.why.source.clone(),
        )
        .input("pull-up rail", off)
        .input("other side's rail", on)
        .fix("enable the translator from the rail that goes off, or pull the segment up to a rail that stays on")
        .build()
}

inventory::submit!(Registered(&I2c19));

#[cfg(test)]
mod tests {
    #[test]
    fn segments_whose_pull_ups_go_off() {
        // /B behind U4 (PCA9515B, its supply and enable on +3V3) and /C behind U5 (PCA9306, enable on +3V3). Right:
        // /D behind U6 (enabled by the switched rail) and /E behind U7 (enabled by the controller)
        let found = crate::testing::fingerprints(&super::I2c19, "i2c-19_segment_pull_ups_off");
        assert_eq!(
            found,
            [
                "I2C-19:net +3V3_SENS|net /B_SCL|net /B_SDA",
                "I2C-19:net +3V3_SENS|net /C_SCL|net /C_SDA",
            ],
            "{found:?}"
        );
    }
}
