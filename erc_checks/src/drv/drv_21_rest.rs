//! The voltage a net rests at while no output drives it: what `DRV-21` and `BOOT-11` know of a gate or a strap that
//! resistors hold.
//!
//! The nets joined to it through resistors form a small network whose ends are rails and grounds. Buttons, switches
//! and transistors are open, except one that the caller closes. A network with anything else on it that could set a
//! voltage is not judged.

use super::drv_gate::{JOINT_OHMS, NETS_MAX, eliminate, volts};
use crate::Ctx;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::ResetState;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

struct Branch {
    edge: Edge,
    ohms: f64,
}

/// The resistor network around a net
pub(crate) struct Network {
    /// The net it was asked for first; rails and grounds not
    nets: Vec<NetId>,
    branches: Vec<Branch>,
}

/// What a net's network gives it
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rest {
    /// With the rails at their highest
    pub volts: f64,
    /// The resistance the net sees towards the rails and grounds that hold it
    pub ohms: f64,
}

/// The capacitors at a net
pub(crate) struct Charge {
    pub parts: BTreeSet<PartId>,
    pub farads: f64,
    /// Where they take the net when the rails rise at once
    pub volts: f64,
}

impl Network {
    /// The network around `net` with `closed` conducting. `idle` names pins the caller knows to leave their net
    /// alone. `None` for a rail or ground, a network that is too large, a resistor without a value, or something that
    /// could set a voltage.
    pub fn around(
        cx: &Ctx,
        net: NetId,
        closed: Option<&Edge>,
        idle: impl Fn(PinId) -> bool,
    ) -> Option<Network> {
        if cx.power().is_power_net(net) {
            return None;
        }
        let mut out = Network {
            nets: vec![net],
            branches: Vec::new(),
        };
        let mut next = 0;
        while let Some(&at) = out.nets.get(next) {
            next += 1;
            for edge in cx.conduction().edges_at(at) {
                let ohms = match edge.element {
                    _ if closed == Some(edge) => 0.0,
                    Element::Resistor(Some(ohms)) => ohms,
                    Element::Short | Element::Fuse | Element::Ferrite | Element::Inductor => 0.0,
                    Element::Capacitor(_)
                    | Element::Switch
                    | Element::Transistor { .. }
                    | Element::BodyDiode
                    | Element::Clamp => continue,
                    Element::Resistor(None)
                    | Element::Diode
                    | Element::Zener
                    | Element::PassGate
                    | Element::Buffered
                    | Element::Isolated
                    | Element::Coupled => return None,
                };
                out.join(cx, at, edge, ohms);
            }
            let mut pins = net_pins(cx.board(), at);
            if out.nets.len() > NETS_MAX || !pins.all(|p| idle(p) || lets_go(cx, at, p)) {
                return None;
            }
        }
        Some(out)
    }

    /// The resistors, ferrites, fuses and closed joints between `nets` and from them to rails and grounds, whatever
    /// else is on the nets. `None` for a resistor without a value.
    pub fn of_resistors(cx: &Ctx, net: NetId, nets: &BTreeSet<NetId>) -> Option<Self> {
        let mut out = Self {
            nets: vec![net],
            branches: Vec::new(),
        };
        for at in nets {
            for edge in cx.conduction().edges_at(*at) {
                let far = edge.far(*at);
                if !nets.contains(&far) && !cx.power().is_power_net(far) {
                    continue;
                }
                match edge.element {
                    Element::Resistor(ohms) => out.join(cx, *at, edge, ohms?),
                    Element::Short | Element::Fuse | Element::Ferrite | Element::Inductor => {
                        out.join(cx, *at, edge, 0.0);
                    }
                    _ => {}
                }
            }
            if !out.nets.contains(at) {
                out.nets.push(*at);
            }
        }
        Some(out)
    }

    /// The share of the rails' voltage the net stands at, with every rail at the same one
    pub fn share(&self, cx: &Ctx) -> Option<f64> {
        let held: BTreeMap<NetId, f64> = self
            .power_nets(cx)
            .into_iter()
            .map(|net| (net, if cx.power().is_rail(net) { 1.0 } else { 0.0 }))
            .collect();
        self.solve(&held, 0.0)
    }

    fn join(&mut self, cx: &Ctx, at: NetId, edge: &Edge, ohms: f64) {
        if self.branches.iter().any(|b| b.edge == *edge) {
            return;
        }
        self.branches.push(Branch {
            edge: *edge,
            ohms: ohms.max(JOINT_OHMS),
        });
        let far = edge.far(at);
        if !cx.power().is_power_net(far) && !self.nets.contains(&far) {
            self.nets.push(far);
        }
    }

    /// The nets of the network, rails and grounds not
    pub fn nets(&self) -> &[NetId] {
        &self.nets
    }

    /// Its resistors
    pub fn resistors(&self) -> impl Iterator<Item = PartId> + '_ {
        self.branches
            .iter()
            .filter(|b| matches!(b.edge.element, Element::Resistor(_)))
            .map(|b| b.edge.part)
    }

    /// The rails and grounds at its ends
    pub fn power_nets(&self, cx: &Ctx) -> BTreeSet<NetId> {
        self.branches
            .iter()
            .flat_map(|b| [b.edge.a, b.edge.b])
            .filter(|n| cx.power().is_power_net(*n))
            .collect()
    }

    /// Where the net rests; `None` when nothing holds it or a rail has no voltage
    pub fn rest(&self, cx: &Ctx) -> Option<Rest> {
        let held: BTreeMap<NetId, f64> = self
            .power_nets(cx)
            .into_iter()
            .map(|net| Some((net, volts(cx, net)?.max)))
            .collect::<Option<_>>()?;
        if held.is_empty() {
            return None;
        }
        // One ampere into the net with every rail at 0 V gives the resistance it sees
        let grounded: BTreeMap<NetId, f64> = held.keys().map(|net| (*net, 0.0)).collect();
        Some(Rest {
            volts: self.solve(&held, 0.0)?,
            ohms: self.solve(&grounded, 1.0)?,
        })
    }

    /// The voltage of the first net with the rails held at these voltages and `amps` fed into it
    fn solve(&self, held: &BTreeMap<NetId, f64>, amps: f64) -> Option<f64> {
        let index: BTreeMap<NetId, usize> =
            self.nets.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        let last = self.nets.len();
        let mut rows = vec![vec![0.0; last + 1]; last];
        rows.first_mut()?[last] = amps;
        for branch in &self.branches {
            let (a, b) = (branch.edge.a, branch.edge.b);
            for (near, far) in [(a, b), (b, a)] {
                let Some(row) = index.get(&near) else {
                    continue;
                };
                let conductance = 1.0 / branch.ohms;
                rows[*row][*row] += conductance;
                match index.get(&far) {
                    Some(column) => rows[*row][*column] -= conductance,
                    None => rows[*row][last] += conductance * held.get(&far)?,
                }
            }
        }
        eliminate(rows)?.first().copied()
    }

    /// The capacitors between the net and rails or grounds. `None` without one, and when one has no value, leads to a
    /// signal or sits elsewhere in the network.
    pub fn charge(&self, cx: &Ctx) -> Option<Charge> {
        let first = *self.nets.first()?;
        let mut parts = BTreeSet::new();
        let (mut farads, mut coulombs) = (0.0, 0.0);
        for net in &self.nets {
            for edge in cx.conduction().edges_at(*net) {
                let Element::Capacitor(value) = edge.element else {
                    continue;
                };
                let far = edge.far(*net);
                if *net != first || !cx.power().is_power_net(far) {
                    return None;
                }
                let value = value?;
                farads += value;
                coulombs += value * volts(cx, far)?.max;
                parts.insert(edge.part);
            }
        }
        (farads > 0.0).then(|| Charge {
            parts,
            farads,
            volts: coulombs / farads,
        })
    }
}

/// Whether a pin leaves its net alone while no firmware runs and nothing is told to conduct: an input, a gate, an
/// open drain, a port of an MCU in reset
fn lets_go(cx: &Ctx, net: NetId, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if !cx.fitted(part)
        || class.is_capacitor()
        || class.is_switch()
        || class == PartClass::TestPoint
        || cx.conduction().edges_at(net).any(|e| e.part == part)
    {
        return true;
    }
    if class.is_mosfet() {
        return cx.pins().what(pin) == Some(PinUse::Gate);
    }
    let Some(model) = cx.pins().get(pin).filter(|_| class.is_ic()) else {
        return false;
    };
    let released = matches!(
        model.reset.as_ref().map(|r| r.value),
        None | Some(ResetState::HighZ | ResetState::Analog)
    );
    model.pull.is_none()
        && released
        && match model.drive.as_ref().map(|d| d.value) {
            Some(Drive::Input | Drive::OpenDrain) => true,
            Some(Drive::Bidirectional | Drive::Tristate) => class.is_programmable(),
            Some(Drive::PushPull | Drive::OpenSource) | None => false,
        }
}
