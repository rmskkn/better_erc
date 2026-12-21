//! Pull resistors: the fitted resistors (thermistors counted the same way) from a net to a rail (pull-ups), to a
//! ground (pull-downs) and to a net that a controller or a transistor switches high (switched pull-ups), on the net
//! itself or behind one series part much smaller than the pull. What the IO and CLK checks ask of every input,
//! button, gate and reset net.

use crate::access::series_neighbours;
use crate::class::PartClasses;
use crate::feed::{Feeds, Link, LinkKind};
use crate::graph::net_pins;
use crate::power::Power;
use crate::value::Values;
use erc_model::{EcadPinType, NetId, PartId, View};
use std::collections::BTreeSet;

/// The largest series part, as a fraction of the pull behind it, through which the pull still holds the net: a
/// 1 kΩ series resistor in front of a 10 kΩ pull-up or larger passes it. Driven against the pull, the far side
/// then stays within a sixth of the rail of the driven level.
pub const SERIES_FRACTION_MAX: f64 = 0.2;

/// The fewest signal nets a driven net feeds through resistors to count as a switched pull-up supply ([`switched`])
pub const SWITCHED_FEEDS_MIN: usize = 2;

/// A fitted two-pin resistor from a net to a rail, a ground or a push-pull output that switches the pull, with
/// that net at its far end
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pull {
    pub part: PartId,
    pub to: NetId,
    /// The series resistor, ferrite, net tie or jumper between the net and the pull; `None` for a pull on the
    /// net itself
    pub via: Option<PartId>,
}

impl Pull {
    /// The resistance from the net to the rail or ground: the pull's value plus the series part's (0 Ω for a
    /// ferrite, net tie or jumper); `None` when a value does not read
    pub fn ohms(&self, classes: &PartClasses, values: &Values) -> Option<f64> {
        let own = values.get(self.part).value?;
        match self.via {
            None => Some(own),
            Some(s) => series_ohms(classes, values, s).map(|v| own + v),
        }
    }

    /// The pull resistor and the series part in front of it, if any
    pub fn parts(&self) -> impl Iterator<Item = PartId> {
        std::iter::once(self.part).chain(self.via)
    }
}

/// The pulls on one net
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pulls {
    /// To a rail
    pub up: Vec<Pull>,
    /// To a ground
    pub down: Vec<Pull>,
    /// To a net a controller drives to feed pull-ups ([`switched`]) or a transistor switches onto a rail: a pull-up
    /// only while it is driven high, so the checks that ask for a pull at all count it and the checks of static
    /// levels do not
    pub switched: Vec<Pull>,
}

impl Pulls {
    pub fn is_empty(&self) -> bool {
        self.up.is_empty() && self.down.is_empty() && self.switched.is_empty()
    }

    /// Whether a pull-up holds the net high, from a rail or switched
    pub fn pulled_up(&self) -> bool {
        !self.up.is_empty() || !self.switched.is_empty()
    }

    /// The pull resistors and the series parts in front of them
    pub fn parts(&self) -> impl Iterator<Item = PartId> + '_ {
        self.up
            .iter()
            .chain(&self.down)
            .chain(&self.switched)
            .flat_map(Pull::parts)
    }
}

/// The fitted two-pin resistors from `net` to a rail or a ground, and those one series part away when the series
/// part is at most [`SERIES_FRACTION_MAX`] of the pull. A 0 Ω resistor ties the net to the rail, it does not pull
/// it, and is left out.
pub fn pulls(
    view: View,
    classes: &PartClasses,
    values: &Values,
    power: &Power,
    feeds: &Feeds,
    net: NetId,
) -> Pulls {
    let mut out = direct(view, classes, values, power, feeds, net);
    for (series, far) in series_neighbours(view, classes, power, net) {
        let Some(s) = series_ohms(classes, values, series) else {
            continue;
        };
        let behind = direct(view, classes, values, power, feeds, far);
        let holds = |p: &Pull| {
            values
                .get(p.part)
                .value
                .is_some_and(|v| s <= SERIES_FRACTION_MAX * v)
        };
        let through = |p: &Pull| Pull {
            via: Some(series),
            ..*p
        };
        out.up
            .extend(behind.up.iter().filter(|p| holds(p)).map(through));
        out.down
            .extend(behind.down.iter().filter(|p| holds(p)).map(through));
        out.switched
            .extend(behind.switched.iter().filter(|p| holds(p)).map(through));
    }
    out.up.sort();
    out.up.dedup();
    out.down.sort();
    out.down.dedup();
    out.switched.sort();
    out.switched.dedup();
    out
}

/// The resistance of a series part: a resistor's value, 0 Ω for a ferrite, net tie or jumper
fn series_ohms(classes: &PartClasses, values: &Values, part: PartId) -> Option<f64> {
    if classes.get(part).is_dc_tie() {
        Some(0.0)
    } else {
        values.get(part).value
    }
}

/// The pulls on `net` itself
fn direct(
    view: View,
    classes: &PartClasses,
    values: &Values,
    power: &Power,
    feeds: &Feeds,
    net: NetId,
) -> Pulls {
    let b = view.board;
    let mut out = Pulls::default();
    for pin in net_pins(b, net) {
        let r = b.pin(pin).part;
        let class = classes.get(r);
        if !view.fitted(r)
            || !(class.is_resistor() || class.is_thermistor())
            || b.part(r).pins.len() != 2
            || values.get(r).value == Some(0.0)
        {
            continue;
        }
        let far = b
            .part(r)
            .pins
            .iter()
            .filter(|p| **p != pin)
            .find_map(|p| b.pin(*p).net);
        let pull = |to| Pull {
            part: r,
            to,
            via: None,
        };
        match far {
            Some(to) if to != net && power.is_rail(to) => out.up.push(pull(to)),
            Some(to) if to != net && power.is_ground(to) => out.down.push(pull(to)),
            Some(to)
                if to != net
                    && signal(view, classes, power, net)
                    && !switched(view, classes, power, net)
                    && (switched(view, classes, power, to)
                        || behind_switch(view, power, feeds, to)) =>
            {
                out.switched.push(pull(to))
            }
            _ => {}
        }
    }
    out
}

/// A net that a push-pull output drives to feed pull-ups: the far end of a switched pull-up, such as I2C pull-ups
/// fed from a controller's enable pin. The driver is an output pin, or a controller's I/O pin. Every other fitted pin
/// on the net is a two-pin resistor's, and they lead to at least [`SWITCHED_FEEDS_MIN`] [signal nets](signal),
/// so a GPIO with a series resistor to a gate or an LED does not feed pulls.
fn switched(view: View, classes: &PartClasses, power: &Power, net: NetId) -> bool {
    let b = view.board;
    if power.is_power_net(net) {
        return false;
    }
    let mut drivers = 0;
    let mut fed = BTreeSet::new();
    for pin in net_pins(b, net) {
        let p = b.pin(pin);
        if !view.fitted(p.part) {
            continue;
        }
        let class = classes.get(p.part);
        let drives = match p.etype.get() {
            Some(EcadPinType::Output) => true,
            Some(EcadPinType::Bidirectional | EcadPinType::TriState) => class.is_programmable(),
            _ => false,
        };
        if drives {
            drivers += 1;
        } else if class.is_resistor() && b.part(p.part).pins.len() == 2 {
            let far = b
                .part(p.part)
                .pins
                .iter()
                .filter(|q| **q != pin)
                .find_map(|q| b.pin(*q).net);
            if let Some(f) = far.filter(|f| *f != net && signal(view, classes, power, *f)) {
                fed.insert(f);
            }
        } else {
            return false;
        }
    }
    drivers == 1 && fed.len() >= SWITCHED_FEEDS_MIN
}

/// A net that carries a signal a pull can hold: not a power net, with a fitted IC's or connector's pin on it (a
/// gate, an LED or a lone resistor end is not one)
fn signal(view: View, classes: &PartClasses, power: &Power, net: NetId) -> bool {
    let b = view.board;
    !power.is_power_net(net)
        && net_pins(b, net).any(|pin| {
            let part = b.pin(pin).part;
            let class = classes.get(part);
            view.fitted(part) && (class.is_ic() || class.is_connector())
        })
}

/// A net a transistor switches onto a rail: the far end of a pull-up fed through a MOSFET's drain-source (or a
/// BJT's collector-emitter) path, as in a high-side switch that connects the pull-ups only when needed. Only a
/// transistor whose drain pins share one net and whose source pins share another counts: on a dual part the link
/// may pair the drain of one channel with the source of the other.
fn behind_switch(view: View, power: &Power, feeds: &Feeds, net: NetId) -> bool {
    let b = view.board;
    let one_net = |part: PartId, names: &[&str]| {
        let nets: BTreeSet<Option<NetId>> = b
            .part(part)
            .pins
            .iter()
            .map(|p| b.pin(*p))
            .filter(|p| names.contains(&p.name.to_uppercase().as_str()))
            .map(|p| p.net)
            .collect();
        nets.len() == 1
    };
    let single = |part: PartId| {
        one_net(part, &["D", "DRAIN", "C", "COLLECTOR"])
            && one_net(part, &["S", "SOURCE", "E", "EMITTER"])
    };
    let pass = |l: &Link| (l.kind == LinkKind::Transistor && single(l.part)) || l.transparent();
    feeds
        .region([net], &pass)
        .iter()
        .any(|(n, path)| power.is_rail(*n) && !path.is_empty())
}
