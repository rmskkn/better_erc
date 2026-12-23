//! `DBG-9` Suggest DNM 0R bypasses on power switches

use super::power_paths::supply;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::LinkKind;
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::ConverterKind;
use erc_model::part_data::ResetState;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Dbg9;

static META: CheckMeta = CheckMeta {
    id: "DBG-9",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// A load switch or a MOSFET between two rails
struct Switch {
    part: PartId,
    input: NetId,
    output: NetId,
    /// The net of its enable or gate, and whether a high level there turns it on
    control: Level,
}

/// A net and the level on it that turns the switch on
type Level = (NetId, bool);

impl Check for Dbg9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The switches whose output is the only supply of ICs on the board, that only firmware turns on, with no
    /// footprint across them
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        switches(cx)
            .into_iter()
            .filter_map(|s| judge(cx, &s))
            .collect()
    }
}

fn judge(cx: &Ctx, s: &Switch) -> Option<Finding> {
    let b = cx.board();
    let output = supply(cx, [s.output]);
    let input = supply(cx, [s.input]);
    let mut loads: BTreeSet<PartId> = output
        .iter()
        .filter_map(|n| cx.power_tree().loads.get(n))
        .flatten()
        .map(|p| b.pin(*p).part)
        .collect();
    loads.remove(&s.part);
    if loads.is_empty() || fed_otherwise(cx, s, &output) || bypassed(cx, s, &input, &output) {
        return None;
    }
    let drivers = firmware(cx, s)?;
    // A controller that holds its own supply on is started by something else
    if drivers.iter().any(|p| loads.contains(&b.pin(*p).part)) {
        return None;
    }
    let switch = &b.part(s.part).designator;
    Some(
        cx.finding(&META)
            .part(s.part)
            .related_nets([s.input, s.output])
            .related_parts(loads.iter().copied())
            .related_pins(drivers.iter().copied())
            .message(format!(
                "{} on {} has no supply until the firmware behind {} turns {switch} on, and no footprint bypasses {switch}",
                designators(cx, loads.iter().copied()),
                b.net(s.output).name,
                pin_list(cx, &drivers)
            ))
            .fix(format!(
                "an unfitted 0 Ω resistor sized for the current, or a solder jumper, from {} to {}; a test point on the enable helps too",
                b.net(s.input).name,
                b.net(s.output).name
            ))
            .build(),
    )
}

/// The load switches with an enable, and the MOSFETs whose body diode points from one rail back to another
fn switches(cx: &Ctx) -> Vec<Switch> {
    let b = cx.board();
    let mut out = Vec::new();
    for c in &cx.power_tree().converters {
        if c.kind != ConverterKind::LoadSwitch {
            continue;
        }
        if let (Some(input), Some(output), Some(enable)) = (c.power_input, c.output, c.enable)
            && let Some(high) = cx.pins().what(enable).and_then(PinUse::runs_high)
            && let Some(net) = b.pin(enable).net
        {
            out.push(Switch {
                part: c.part,
                input,
                output,
                control: (net, high),
            });
        }
    }
    let rail = |n: NetId| cx.power().is_rail(n) && !cx.power().switching_nodes.contains(&n);
    for e in &cx.conduction().edges {
        // The body diode of a high-side switch blocks: its cathode is on the input
        if e.element != Element::BodyDiode || !rail(e.a) || !rail(e.b) {
            continue;
        }
        let found = cx
            .pins()
            .transistors(cx.view(), e.part)
            .into_iter()
            .find_map(|t| {
                let p_channel = t.drain.contains(&e.pins.0) && t.source.contains(&e.pins.1);
                let n_channel = t.source.contains(&e.pins.0) && t.drain.contains(&e.pins.1);
                let net = b.pin(t.control).net?;
                (p_channel || n_channel).then_some((net, n_channel))
            });
        if let Some(control) = found {
            out.push(Switch {
                part: e.part,
                input: e.b,
                output: e.a,
                control,
            });
        }
    }
    out
}

/// Whether the switched supply has another source: a connector or regulator on it, or a diode, switch or second
/// transistor into it
fn fed_otherwise(cx: &Ctx, s: &Switch, output: &BTreeSet<NetId>) -> bool {
    output.iter().any(|net| {
        let source = cx
            .feeds()
            .sources_on(*net)
            .iter()
            .any(|source| source.part != s.part);
        source
            || cx.feeds().links_at(*net).any(|l| {
                l.part != s.part
                    && match l.kind {
                        LinkKind::Diode => l.forward == Some(*net),
                        LinkKind::Switch | LinkKind::Transistor => true,
                        _ => false,
                    }
            })
    })
}

/// Whether a part, fitted or not, joins input and output or can: a resistor, fuse, jumper or switch, or a header with
/// both on it
fn bypassed(cx: &Ctx, s: &Switch, input: &BTreeSet<NetId>, output: &BTreeSet<NetId>) -> bool {
    if input.contains(&s.output) {
        return true;
    }
    cx.view().components().any(|part| {
        let class = cx.classes().get(part);
        let joins = class.is_resistor()
            || class.is_dc_tie()
            || class.is_fuse()
            || class.is_switch()
            || class.is_connector();
        let nets = part_nets(cx.board(), part);
        joins && !nets.is_disjoint(input) && !nets.is_disjoint(output)
    })
}

/// The controller pins that turn a switch on, when nothing else does: no pull that has it on from power-up, no
/// button, connector or test point to turn it on by hand, no other part. `None` in every other case.
fn firmware(cx: &Ctx, s: &Switch) -> Option<Vec<PinId>> {
    let b = cx.board();
    let mut drivers = Vec::new();
    let mut seen = BTreeSet::new();
    let mut open = vec![s.control];
    while let Some((net, high)) = open.pop() {
        if cx.power().is_power_net(net) {
            return None;
        }
        if !seen.insert(net) {
            continue;
        }
        for pin in net_pins(b, net).filter(|p| b.pin(*p).part != s.part) {
            match at(cx, pin, net, high)? {
                At::Nothing => {}
                At::Driver => drivers.push(pin),
                At::From(level) => open.push(level),
            }
        }
    }
    drivers.sort();
    (!drivers.is_empty()).then_some(drivers)
}

/// What a pin on the control line does to it
enum At {
    /// Does not turn the switch on
    Nothing,
    /// A GPIO that is not at the switch's on level from reset on
    Driver,
    /// The line goes on at another net
    From(Level),
}

/// `None` for a pin that may turn the switch on without firmware
fn at(cx: &Ctx, pin: PinId, net: NetId, high: bool) -> Option<At> {
    let b = cx.board();
    let part = b.pin(pin).part;
    let class = cx.classes().get(part);
    if class.is_capacitor() {
        return Some(At::Nothing);
    }
    if class.is_resistor() || class.is_dc_tie() {
        return resistor(cx, pin, high);
    }
    if !cx.fitted(part) || class.is_connector() {
        return None;
    }
    if class.is_diode() {
        // A clamp from the line to a supply
        let clamp = part_nets(b, part)
            .into_iter()
            .all(|n| n == net || cx.power().is_power_net(n));
        return clamp.then_some(At::Nothing);
    }
    if class.is_transistor() {
        return transistor(cx, pin, high);
    }
    let port = cx.pins().what(pin) == Some(PinUse::Gpio);
    if class.is_programmable() && !port {
        return None;
    }
    // Of a controller, or of an I/O expander that firmware sets up
    if port {
        let reset = cx.pins().get(pin)?.reset.as_ref().map(|r| r.value);
        let on = match reset {
            Some(ResetState::High | ResetState::PullUp) => high,
            Some(ResetState::Low | ResetState::PullDown) => !high,
            _ => false,
        };
        return (!on).then_some(At::Driver);
    }
    let through = cx
        .conduction()
        .edges_at(net)
        .find(|e| e.part == part && matches!(e.element, Element::Buffered | Element::Isolated));
    if let Some(e) = through {
        return Some(if e.b == net || class == PartClass::Isolator {
            At::From((e.far(net), high))
        } else {
            At::Nothing
        });
    }
    // The enable of another part on the same line only listens
    cx.pins()
        .what(pin)
        .is_some_and(PinUse::is_enable)
        .then_some(At::Nothing)
}

fn resistor(cx: &Ctx, pin: PinId, high: bool) -> Option<At> {
    let b = cx.board();
    let part = b.pin(pin).part;
    let mut others = b.part(part).pins.iter().filter(|p| **p != pin);
    let (far, None) = (b.pin(*others.next()?).net?, others.next()) else {
        return None;
    };
    if cx.power().is_power_net(far) {
        let pulls_on = cx.power().is_rail(far) == high;
        return (!pulls_on).then_some(At::Nothing);
    }
    // An unfitted one is an option to drive the line from elsewhere
    cx.fitted(part).then_some(At::From((far, high)))
}

/// A transistor that pulls the line to a rail or ground inverts it; one whose gate is on the line only listens
fn transistor(cx: &Ctx, pin: PinId, high: bool) -> Option<At> {
    let b = cx.board();
    let part = b.pin(pin).part;
    let found = cx.pins().transistors(cx.view(), part);
    if found.iter().any(|t| t.control == pin) {
        return Some(At::Nothing);
    }
    let (control, other) = found.iter().find_map(|t| {
        if t.drain.contains(&pin) {
            Some((t.control, *t.source.first()?))
        } else if t.source.contains(&pin) {
            Some((t.control, *t.drain.first()?))
        } else {
            None
        }
    })?;
    let to = b.pin(other).net?;
    let to_supply = cx.power().is_power_net(to);
    to_supply.then_some(At::From((b.pin(control).net?, !high)))
}

inventory::submit!(Registered(&Dbg9));

#[cfg(test)]
mod tests {
    #[test]
    fn switches_without_bypass() {
        let found = crate::testing::fingerprints(&super::Dbg9, "dbg-9_switch_bypass");
        assert_eq!(
            found,
            ["DBG-9:part Q1", "DBG-9:part U14", "DBG-9:part U2"],
            "{found:?}"
        );
    }
}
