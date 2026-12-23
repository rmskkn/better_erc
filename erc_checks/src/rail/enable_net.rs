//! What sets the level of a converter's control pin (EN, MODE, RT): the network of resistors on its net with the
//! rails and grounds it ends at, the pins that drive it, and the voltage it gives at the pin itself. Shared by
//! `RAIL-15`, `RAIL-17`, `RAIL-24` and `SEQ-2`.

use crate::Ctx;
use erc_analysis::conduction::{Edge, Element, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::WhenOpen;
use erc_model::{Fact, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The network on the net of a control pin
#[derive(Default)]
pub(crate) struct ControlNet {
    start: Option<NetId>,
    /// The rails and grounds the resistors end at, or the pin's own net when it is one
    pub ends: BTreeSet<NetId>,
    /// The nets that feed the network through a diode, a transistor or a switch
    pub feeds: BTreeSet<NetId>,
    /// The pins that can drive it high
    pub drivers: Vec<PinId>,
    /// The resistors, ferrites and links it is made of
    pub parts: BTreeSet<PartId>,
    /// Something only pulls it low: an open-drain output, a transistor or a button to a ground
    pub pulled_low: bool,
    /// The pins that do so
    pub sinks: BTreeSet<PinId>,
    /// A connector or a pin of unknown use is on it, so it may be set from elsewhere
    pub open_ended: bool,
    /// A part whose effect on the level is not known: a zener, a base, a resistor without a value
    unsure: bool,
}

/// The network seen from a net: the voltage without load, volts, and the resistance, ohms
#[derive(Clone, Copy)]
pub(crate) struct Level {
    pub volts: f64,
    pub ohms: f64,
}

/// The network has no level that can be computed
struct NotKnown;

impl ControlNet {
    /// The network of `pin`; `None` for a pin on no net
    pub fn of(cx: &Ctx, pin: PinId) -> Option<ControlNet> {
        let start = cx.board().pin(pin).net?;
        let mut out = ControlNet {
            start: Some(start),
            ..ControlNet::default()
        };
        if cx.power().is_ground(start) || has_voltage(cx, start) {
            out.ends.insert(start);
            return Some(out);
        }
        let mut seen = BTreeSet::from([start]);
        let mut open = vec![start];
        while let Some(net) = open.pop() {
            for edge in cx.conduction().edges_at(net) {
                if let Some(far) = out.add_edge(cx, net, edge)
                    && seen.insert(far)
                {
                    open.push(far);
                }
            }
            for other in net_pins(cx.board(), net).filter(|p| *p != pin) {
                out.add_pin(cx, net, other);
            }
        }
        Some(out)
    }

    /// Takes in a channel at `net`; the net behind it when the network goes on there
    fn add_edge(&mut self, cx: &Ctx, net: NetId, edge: &Edge) -> Option<NetId> {
        let far = edge.far(net);
        let ground = cx.power().is_ground(far);
        match edge.element {
            Element::Resistor(_)
            | Element::Inductor
            | Element::Ferrite
            | Element::Short
            | Element::Fuse => {
                self.unsure |= series_ohms(edge).is_none();
                self.parts.insert(edge.part);
                if is_end(cx, far) {
                    self.ends.insert(far);
                    return None;
                }
                return Some(far);
            }
            Element::Capacitor(_) | Element::Coupled => {}
            Element::Transistor { .. } | Element::Switch if ground => {
                let b = cx.board();
                self.pulled_low = true;
                self.sinks
                    .extend(net_pins(b, net).filter(|p| b.pin(*p).part == edge.part));
            }
            Element::BodyDiode if ground => {}
            _ => {
                self.unsure = true;
                if !ground && edge.passes(far, Mode::Logic) {
                    self.feeds.insert(far);
                }
            }
        }
        None
    }

    /// Takes in another pin on the network's `net`
    fn add_pin(&mut self, cx: &Ctx, net: NetId, pin: PinId) {
        let part = cx.board().pin(pin).part;
        let class = cx.classes().get(part);
        if !cx.fitted(part) || class.is_capacitor() || class == PartClass::TestPoint {
            return;
        }
        if class.is_connector() {
            self.open_ended = true;
            return;
        }
        if cx.conduction().edges_at(net).any(|e| e.part == part) {
            return;
        }
        match cx.pins().what(pin) {
            Some(PinUse::Gate) => return,
            Some(PinUse::PowerGood | PinUse::Interrupt) => {
                self.pulled_low = true;
                self.sinks.insert(pin);
                return;
            }
            Some(what) if what.is_enable() => return,
            _ => {}
        }
        match cx.pins().drive(pin) {
            Some(Drive::Input) => {}
            Some(Drive::OpenDrain) => {
                self.pulled_low = true;
                self.sinks.insert(pin);
            }
            Some(Drive::PushPull | Drive::Tristate | Drive::Bidirectional) => {
                self.drivers.push(pin);
            }
            Some(Drive::OpenSource) | None => self.open_ended = true,
        }
    }

    /// Whether nothing at all sets the level
    pub fn floating(&self) -> bool {
        self.drivers.is_empty() && self.held_by_none()
    }

    /// Whether nothing sets the level while the drivers are off
    pub fn held_by_none(&self) -> bool {
        !self.pulled_low && self.held_by_no_level()
    }

    /// Whether something pulls it low and nothing sets the level once that lets go
    pub fn only_pulled_low(&self) -> bool {
        self.pulled_low && self.drivers.is_empty() && self.held_by_no_level()
    }

    fn held_by_no_level(&self) -> bool {
        self.ends.is_empty() && self.feeds.is_empty() && !self.open_ended && !self.unsure
    }

    /// The highest level the pin sees, every rail at its maximum: from the drivers driving high, and from the
    /// resistors alone when the drivers may be off. `None` when a rail's voltage or a part's effect is not known,
    /// and when nothing gives a level.
    pub fn highest(&self, cx: &Ctx) -> Option<Level> {
        if self.open_ended || self.unsure {
            return None;
        }
        let start = self.start?;
        let level = |driven: bool| self.seen_from(cx, start, driven, &mut BTreeSet::new());
        let driven = if self.drivers.is_empty() {
            None
        } else {
            level(true).ok()?
        };
        let always_driven = self
            .drivers
            .iter()
            .any(|p| cx.pins().drive(*p) == Some(Drive::PushPull));
        let idle = if always_driven {
            None
        } else {
            level(false).ok()?
        };
        [driven, idle]
            .into_iter()
            .flatten()
            .max_by(|a, b| a.volts.total_cmp(&b.volts))
    }

    /// The network seen from `net`, away from the nets in `seen`: the sources of all its branches in parallel, `None`
    /// when no branch has one. Branches that meet again are not computed.
    fn seen_from(
        &self,
        cx: &Ctx,
        net: NetId,
        driven: bool,
        seen: &mut BTreeSet<NetId>,
    ) -> Result<Option<Level>, NotKnown> {
        if self.ends.contains(&net) {
            return end_volts(cx, net).map(|volts| Some(Level { volts, ohms: 0.0 }));
        }
        seen.insert(net);
        let mut branches: Vec<Level> = Vec::new();
        if driven {
            for pin in &self.drivers {
                if cx.board().pin(*pin).net == Some(net) {
                    let supply = driver_supply(cx, *pin).ok_or(NotKnown)?;
                    let volts = end_volts(cx, supply)?;
                    branches.push(Level { volts, ohms: 0.0 });
                }
            }
        }
        let from: BTreeSet<NetId> = seen.clone();
        for edge in cx.conduction().edges_at(net) {
            let Some(ohms) = series_ohms(edge) else {
                continue;
            };
            let far = edge.far(net);
            if from.contains(&far) {
                continue;
            }
            if seen.contains(&far) {
                return Err(NotKnown);
            }
            if let Some(level) = self.seen_from(cx, far, driven, seen)? {
                branches.push(Level {
                    ohms: level.ohms + ohms,
                    ..level
                });
            }
        }
        Ok(parallel(&branches))
    }

    /// The nets that can raise the level: rails behind resistors, what feeds it through a diode or a switch, and the
    /// supplies of the drivers. `None` when one of them is not known.
    pub fn raised_by(&self, cx: &Ctx) -> Option<BTreeSet<NetId>> {
        if self.open_ended {
            return None;
        }
        let mut out: BTreeSet<NetId> = self
            .ends
            .iter()
            .chain(&self.feeds)
            .copied()
            .filter(|n| !cx.power().is_ground(*n))
            .collect();
        for pin in &self.drivers {
            out.insert(driver_supply(cx, *pin)?);
        }
        Some(out)
    }
}

/// That a part's data forbids an open pin, with the place it says so
pub(crate) fn forbidden(open: &Fact<WhenOpen>) -> String {
    match &open.note {
        Some(doc) => format!("not allowed ({doc})"),
        None => "not allowed".to_owned(),
    }
}

/// The net of the supply a driving pin's high level comes from
pub(crate) fn driver_supply(cx: &Ctx, pin: PinId) -> Option<NetId> {
    Some(cx.pins().get(pin)?.supply.as_ref()?.value)
}

/// The control pins of the converters on the board that `wanted` picks by their use, each once
pub(crate) fn converter_pins(cx: &Ctx, wanted: fn(PinUse) -> bool) -> Vec<PinId> {
    let parts: BTreeSet<PartId> = cx.power_tree().converters.iter().map(|c| c.part).collect();
    parts
        .into_iter()
        .flat_map(|p| cx.pins().of_part(cx.view(), p, wanted))
        .collect()
}

fn has_voltage(cx: &Ctx, net: NetId) -> bool {
    cx.power_tree().voltage(net).is_some() || cx.power_tree().made_by(net).is_some()
}

/// Whether the resistor network ends at a net: a rail, a ground or a converter's output
fn is_end(cx: &Ctx, net: NetId) -> bool {
    cx.power().is_power_net(net) || has_voltage(cx, net)
}

/// The highest voltage of a net the network ends at
fn end_volts(cx: &Ctx, net: NetId) -> Result<f64, NotKnown> {
    if cx.power().is_ground(net) {
        return Ok(0.0);
    }
    cx.power_tree().volts_max(net).ok_or(NotKnown)
}

/// The DC resistance of a channel that a level passes without a drop but its own; `None` for any other channel and
/// for a resistor without a value
fn series_ohms(edge: &Edge) -> Option<f64> {
    match edge.element {
        Element::Resistor(ohms) => ohms,
        Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => Some(0.0),
        _ => None,
    }
}

/// Several sources on one net; of those without a resistance the highest wins
fn parallel(branches: &[Level]) -> Option<Level> {
    let stiff = branches
        .iter()
        .filter(|l| l.ohms <= 0.0)
        .max_by(|a, b| a.volts.total_cmp(&b.volts));
    if stiff.is_some() {
        return stiff.copied();
    }
    if branches.is_empty() {
        return None;
    }
    let siemens: f64 = branches.iter().map(|l| 1.0 / l.ohms).sum();
    let amperes: f64 = branches.iter().map(|l| l.volts / l.ohms).sum();
    Some(Level {
        volts: amperes / siemens,
        ohms: 1.0 / siemens,
    })
}

#[cfg(test)]
mod tests {
    use super::{Level, parallel};

    fn level(volts: f64, ohms: f64) -> Level {
        Level { volts, ohms }
    }

    #[test]
    fn sources_in_parallel() {
        assert!(parallel(&[]).is_none());
        let divider = parallel(&[level(12.0, 30e3), level(0.0, 10e3)]).unwrap();
        assert!((divider.volts - 3.0).abs() < 1e-9);
        assert!((divider.ohms - 7500.0).abs() < 1e-6);
        let tied = parallel(&[level(5.0, 0.0), level(0.0, 10e3)]).unwrap();
        assert!((tied.volts - 5.0).abs() < 1e-9);
    }
}
