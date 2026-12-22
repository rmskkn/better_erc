//! `IO-2` Select inputs of an analog switch that only ports drive, with no pull: the path through the switch is
//! undefined during reset

use super::io_levels::{control, control_pins, on_level, phase, reset_level};
use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Io2;

static META: CheckMeta = CheckMeta {
    id: "IO-2",
    category: "IO",
    severity: Severity::Warning,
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

/// The select inputs of one switch that nothing holds, with their nets and the pins that drive them later
#[derive(Default)]
struct Loose {
    nets: BTreeSet<NetId>,
    selects: Vec<PinId>,
    drivers: BTreeSet<PinId>,
}

/// Whether a pin selects the channel of an analog switch or multiplexer
fn is_select(cx: &Ctx, pin: PinId, what: PinUse) -> bool {
    matches!(what, PinUse::Mode | PinUse::Address)
        && cx.classes().get(cx.board().pin(pin).part) == PartClass::AnalogSwitch
}

/// The level of an enable pin before firmware runs, `true` for high; `None` when it is not known
fn level_at_reset(cx: &Ctx, pin: PinId) -> Option<bool> {
    let net = cx.board().pin(pin).net?;
    if cx.power().is_power_net(net) {
        return Some(!cx.power().is_ground(net));
    }
    let c = control(cx, net, &[pin]);
    match (c.up, c.down) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        (true, true) => None,
        (false, false) => match &cx.pins().get(pin)?.pull {
            Some(pull) => Some(pull.value.side == PullSide::Up),
            None if c.held => None,
            None => reset_level(cx, &c.loose).map(|l| l.value),
        },
    }
}

/// Whether every enable of the switch is known to be at its on level before firmware runs. A switch that is off
/// joins nothing, and an undefined enable is IO-12's or IO-3's.
fn is_on(cx: &Ctx, part: PartId) -> bool {
    cx.pins()
        .of_part(cx.view(), part, |u| {
            u.is_enable() || matches!(u, PinUse::OutputEnable { .. })
        })
        .all(|pin| on_level(cx, pin).is_some_and(|on| level_at_reset(cx, pin) == Some(on)))
}

/// Whether only analog inputs read `net`, on the far side of the switch `part`, also behind one series part
fn is_measured(cx: &Ctx, net: NetId, part: PartId) -> bool {
    let b = cx.board();
    let mut nets = vec![net];
    nets.extend(
        series_neighbours(cx.view(), cx.classes(), cx.power(), net)
            .into_iter()
            .map(|(_, far)| far),
    );
    let mut others = nets
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| {
            let other = b.pin(*p).part;
            let class = cx.classes().get(other);
            let passive = class.is_resistor()
                || class.is_capacitor()
                || class.is_diode()
                || class.is_dc_tie()
                || class == PartClass::TestPoint;
            other != part && cx.fitted(other) && !passive
        })
        .peekable();
    others.peek().is_some() && others.all(|p| cx.pins().what(p) == Some(PinUse::AnalogInput))
}

/// Whether the undefined path can do harm: the switch has channels, and some channel leads to more than an analog
/// input that only firmware reads
fn matters(cx: &Ctx, part: PartId) -> bool {
    cx.conduction()
        .edges
        .iter()
        .filter(|e: &&Edge| e.part == part && e.element == Element::PassGate)
        .any(|e| !is_measured(cx, e.a, part) && !is_measured(cx, e.b, part))
}

impl Check for Io2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The select nets of analog switches that only ports or switched outputs drive, with no pull and no known
    /// reset level, one finding for each switch that is on by then
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut switches: BTreeMap<PartId, Loose> = BTreeMap::new();
        for (net, selects) in control_pins(cx, |pin, what| is_select(cx, pin, what)) {
            let c = control(cx, net, &selects);
            let held = c.held || c.up || c.down;
            if held || c.loose.is_empty() || reset_level(cx, &c.loose).is_some() {
                continue;
            }
            for pin in selects {
                let found = switches.entry(b.pin(pin).part).or_default();
                found.nets.insert(net);
                found.selects.push(pin);
                found.drivers.extend(c.loose.iter().copied());
            }
        }
        switches
            .into_iter()
            .filter(|(part, _)| is_on(cx, *part) && matters(cx, *part))
            .map(|(part, found)| {
                let drivers: Vec<PinId> = found.drivers.into_iter().collect();
                let nets: Vec<&str> = found.nets.iter().map(|n| b.net(*n).name.as_str()).collect();
                let switch = &b.part(part).designator;
                let message = format!(
                    "{} on {}: only {} can set the level and nothing pulls it, so it is undefined {}: {switch} may close any of its channels",
                    pin_list(cx, &found.selects),
                    and_list(&nets),
                    pin_list(cx, &drivers),
                    phase(cx, &drivers),
                );
                let mut f = cx
                    .finding(&META)
                    .nets(found.nets.iter().copied())
                    .pins(found.selects.iter().copied())
                    .related_pins(drivers.iter().copied())
                    .message(message)
                    .fix("a pull resistor on each select input to the channel that is safe without firmware; if the driver holds a level in reset, state it in its `default_gpio_state` property");
                for pin in &found.selects {
                    if let Some(what) = cx.pins().get(*pin).and_then(|p| p.what.as_ref()) {
                        f = f.fact(b.pin_name(*pin), "channel select", what.source.clone());
                    }
                }
                f.build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Io2));

#[cfg(test)]
mod tests {
    #[test]
    fn selects_without_pulls() {
        // U3 from a port. Right or not judged: U4 pulled, U5 only measured, U6 off by its enable, U8 driven by a
        // port that holds a level in reset
        let found = crate::testing::fingerprints(&super::Io2, "io-2_switch_selects");
        assert_eq!(
            found,
            ["IO-2:net /SEL_LOOSE|pin U3.3", "IO-2:net /USB_SEL|pin U7.3"],
            "{found:?}"
        );
    }
}
