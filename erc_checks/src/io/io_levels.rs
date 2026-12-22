//! What sets the level of a control net before firmware runs, for `IO-3`, `IO-12`, `IO-14` and `I2C-17`: pulls, pins
//! that drive all the time, and pins that are inputs or high-Z until firmware or an output enable turns them on

use super::net_pulls;
use crate::Ctx;
use erc_analysis::access::series_neighbours;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::{ResetState, WhenOpen};
use erc_model::{EcadPinType, Fact, NetId, PartClass, PartId, PinId};
use std::collections::BTreeMap;

/// The part property that states the level of a controller's pins from reset until firmware sets them
const DEFAULT_STATE: &str = "default_gpio_state";

/// What can set the level of a net
#[derive(Debug, Default)]
pub(crate) struct Control {
    /// A resistor pulls it high
    pub up: bool,
    /// A resistor pulls it low
    pub down: bool,
    /// Something else sets it: a rail, an output that always drives, an internal pull, or a path through a
    /// transistor, diode, switch or connector that these checks do not judge
    pub held: bool,
    /// The pins that drive it only once firmware or an output enable has turned them on
    pub loose: Vec<PinId>,
}

impl Control {
    /// Nothing at all sets the level
    pub fn is_open(&self) -> bool {
        !self.up && !self.down && !self.held && self.loose.is_empty()
    }
}

/// What a pin does for the level of its net
enum Role {
    Idle,
    Loose,
    Sets,
}

/// What can set the level of `net` and of the nets one series part away; `readers` are the control inputs asked about
pub(crate) fn control(cx: &Ctx, net: NetId, readers: &[PinId]) -> Control {
    let b = cx.board();
    let power = cx.power();
    let mut out = Control::default();
    if power.is_power_net(net) {
        out.held = true;
        return out;
    }
    let mut nets = vec![net];
    nets.extend(
        series_neighbours(cx.view(), cx.classes(), power, net)
            .into_iter()
            .map(|(_, far)| far),
    );
    for n in &nets {
        let pulls = net_pulls(cx, *n);
        out.up |= pulls.pulled_up();
        out.down |= !pulls.down.is_empty();
        let pulling: Vec<PartId> = pulls.parts().collect();
        out.held |= cx
            .conduction()
            .edges_at(*n)
            .any(|e| !pulling.contains(&e.part) && leads_on(e, *n, &nets));
        for pin in net_pins(b, *n).filter(|p| !readers.contains(p)) {
            match role(cx, pin) {
                Role::Idle => {}
                Role::Loose => out.loose.push(pin),
                Role::Sets => out.held = true,
            }
        }
    }
    out.loose.sort();
    out.loose.dedup();
    out
}

/// Whether a channel at `net` may set its level from a net outside `nets`
fn leads_on(edge: &Edge, net: NetId, nets: &[NetId]) -> bool {
    match edge.element {
        Element::Capacitor(_) | Element::Coupled | Element::Clamp => false,
        Element::Resistor(_)
        | Element::Inductor
        | Element::Ferrite
        | Element::Short
        | Element::Fuse => !nets.contains(&edge.far(net)),
        _ => true,
    }
}

fn role(cx: &Ctx, pin: PinId) -> Role {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    // The channels of these parts are judged as edges
    let passive = class.is_resistor()
        || class.is_thermistor()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_dc_tie()
        || class.is_mechanical()
        || matches!(class, PartClass::Inductor | PartClass::TestPoint);
    if !cx.fitted(p.part)
        || passive
        || p.no_connect
        || p.etype.get() == Some(&EcadPinType::NoConnect)
    {
        return Role::Idle;
    }
    if is_loose(cx, pin) {
        return Role::Loose;
    }
    let pulled = cx.pins().get(pin).is_some_and(|f| f.pull.is_some());
    if cx.pins().drive(pin) == Some(Drive::Input) && !pulled {
        Role::Idle
    } else {
        Role::Sets
    }
}

/// A port of a controller, an FPGA or an I/O expander, or a tri-state output whose own output enable is not tied
fn is_loose(cx: &Ctx, pin: PinId) -> bool {
    let pins = cx.pins();
    let part = cx.board().pin(pin).part;
    let drive = pins.drive(pin);
    if matches!(drive, None | Some(Drive::Input)) {
        return false;
    }
    let switched = matches!(drive, Some(Drive::Bidirectional | Drive::Tristate));
    if pins.what(pin) == Some(PinUse::Gpio) || switched && cx.classes().get(part).is_programmable()
    {
        return true;
    }
    drive == Some(Drive::Tristate)
        && pins
            .of_part(cx.view(), part, |u| {
                matches!(u, PinUse::OutputEnable { .. })
            })
            .filter_map(|p| cx.board().pin(p).net)
            .any(|n| !cx.power().is_power_net(n))
}

/// The pins of fitted parts that `wanted` takes, by net, without those the part holds itself: a pin the datasheet
/// allows open, and a net that an internal pull of one of the pins holds
pub(crate) fn control_pins(
    cx: &Ctx,
    wanted: impl Fn(PinId, PinUse) -> bool,
) -> BTreeMap<NetId, Vec<PinId>> {
    let b = cx.board();
    let pins = cx.pins();
    let mut out: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        for pin in &b.part(part).pins {
            if let Some(net) = b.pin(*pin).net
                && pins.what(*pin).is_some_and(|what| wanted(*pin, what))
            {
                out.entry(net).or_default().push(*pin);
            }
        }
    }
    out.retain(|_, found| {
        let pulled = |p: &PinId| pins.get(*p).is_some_and(|f| f.pull.is_some());
        if found.iter().any(pulled) {
            return false;
        }
        found.retain(|p| when_open(cx, *p) != Some(WhenOpen::Allowed));
        !found.is_empty()
    });
    out
}

/// What the datasheet says of the pin left open
pub(crate) fn when_open(cx: &Ctx, pin: PinId) -> Option<WhenOpen> {
    cx.pins()
        .get(pin)?
        .when_open
        .as_ref()
        .map(|open| open.value)
}

/// Whether a part has an I2C data pin
pub(crate) fn on_i2c(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .any(|p| b.pin(*p).name.to_uppercase().contains("SDA"))
}

/// The level all of `drivers` give their net from reset until firmware sets them (`true` for high), by the part
/// property [`DEFAULT_STATE`] or the part data; `None` when one of them states none or they disagree
pub(crate) fn reset_level(cx: &Ctx, drivers: &[PinId]) -> Option<Fact<bool>> {
    let mut levels = drivers.iter().map(|p| pin_reset_level(cx, *p));
    let first = levels.next()??;
    levels
        .all(|l| l.is_some_and(|l| l.value == first.value))
        .then_some(first)
}

fn pin_reset_level(cx: &Ctx, pin: PinId) -> Option<Fact<bool>> {
    let part = cx.board().pin(pin).part;
    if let Some(text) = cx.view().field_fact(part, DEFAULT_STATE)
        && let Some(state) = state_named(&text.value)
    {
        let high = is_high(state)?;
        return Some(text.clone().map(|_| high));
    }
    let reset = cx.pins().get(pin)?.reset.as_ref()?;
    let high = is_high(reset.value)?;
    Some(reset.clone().map(|_| high))
}

/// A state as the part database writes it
fn state_named(text: &str) -> Option<ResetState> {
    Some(match text.trim().to_lowercase().as_str() {
        "high_z" => ResetState::HighZ,
        "low" => ResetState::Low,
        "high" => ResetState::High,
        "pull_up" => ResetState::PullUp,
        "pull_down" => ResetState::PullDown,
        "analog" => ResetState::Analog,
        _ => return None,
    })
}

fn is_high(state: ResetState) -> Option<bool> {
    match state {
        ResetState::High | ResetState::PullUp => Some(true),
        ResetState::Low | ResetState::PullDown => Some(false),
        ResetState::HighZ | ResetState::Analog => None,
    }
}

/// When `drivers` do not drive: `from power-up and through every reset of U1 until its firmware sets the pin`
pub(crate) fn phase(cx: &Ctx, drivers: &[PinId]) -> String {
    let b = cx.board();
    let mut phases: Vec<String> = drivers
        .iter()
        .map(|pin| {
            let part = b.pin(*pin).part;
            let name = &b.part(part).designator;
            if cx.classes().get(part).is_programmable() {
                format!(
                    "from power-up and through every reset of {name} until its firmware sets the pin"
                )
            } else if cx.pins().what(*pin) == Some(PinUse::Gpio) {
                format!("from power-up until firmware sets up {name}")
            } else {
                format!("while the outputs of {name} are off")
            }
        })
        .collect();
    phases.sort();
    phases.dedup();
    phases.join(", and ")
}

/// The level that turns the part of an enable on, `true` for high
pub(crate) fn on_level(cx: &Ctx, pin: PinId) -> Option<bool> {
    cx.pins().what(pin)?.runs_high()
}

/// `high` or `low`
pub(crate) fn level_name(high: bool) -> &'static str {
    if high { "high" } else { "low" }
}
