//! What sets the level of an enable, a gate or a base: the rails it is pulled to, the pins that drive it, the
//! transistors that pull it.

use super::{Control, Sources, pin_label};
use crate::conduction::{Edge, Element};
use crate::pins::{Drive, PinUse};
use erc_model::class::{BjtPolarity, Channel};
use erc_model::part_data::PullSide;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

/// What is on the line of a control pin: its net and the nets that resistors, links and diodes join to it
#[derive(Default)]
struct Line {
    nets: BTreeSet<NetId>,
    /// The rails it is pulled to, or whose power-good output is on it
    rails: BTreeSet<NetId>,
    /// It is pulled to a ground
    down: bool,
    drivers: BTreeSet<PinId>,
    /// The pins that may drive it: ports whose symbol states no direction
    ports: BTreeSet<PinId>,
    /// The transistors that pull it to a ground or a rail
    transistors: Vec<Edge>,
    /// What else may set its level
    unclear: Option<String>,
}

/// What a pin does to a line it is on
enum At {
    Reads,
    Drives,
    /// A port of a programmable part without a stated direction
    Port,
    /// High while these rails are on
    PowerGood(NetId),
    Unclear,
}

impl Sources<'_> {
    /// When the enable pin of a converter or load switch lets it run
    pub(super) fn enabled(self, pin: PinId) -> Fact<Control> {
        let what = self.pins.get(pin).and_then(|p| p.what.as_ref());
        let Some((what, high)) = what.and_then(|w| Some((w, w.value.runs_high()?))) else {
            return self.unknown(format!("{} has no known polarity", self.label(pin)));
        };
        let mut control = self.line_high(pin, high);
        // A driver reaches either level, so only a fixed level depends on the polarity
        if what.source.is_estimate() && !matches!(control.value, Control::Driven { .. }) {
            if control.value == Control::Never {
                return self.unknown(format!("{} has no certain polarity", self.label(pin)));
            }
            control.source = what.source.clone();
        }
        control
    }

    /// When a transistor's channel conducts
    pub(super) fn conducts(self, part: PartId, control: Option<PinId>) -> Fact<Control> {
        let name = &self.view.board.part(part).designator;
        let Some(pin) = control else {
            return self.unknown(format!("the control pin of {name} is not known"));
        };
        match self.on_high(part) {
            Some(high) => self.line_high(pin, high),
            None => self.unknown(format!("the polarity of {name} is not known")),
        }
    }

    /// Whether a transistor conducts with its gate or base high
    pub(super) fn on_high(self, part: PartId) -> Option<bool> {
        match self.classes.get(part) {
            PartClass::Mosfet { channel } => channel.map(|c| c == Channel::N),
            PartClass::Bjt { polarity } => polarity.map(|p| p == BjtPolarity::Npn),
            _ => None,
        }
    }

    fn line_high(self, pin: PinId, high: bool) -> Fact<Control> {
        match self.view.board.pin(pin).net {
            Some(net) => self.level(net, high, pin, &mut BTreeSet::new()),
            None => self.unknown(format!("{} is not connected", self.label(pin))),
        }
    }

    /// When the line of `net` is `high`, or low
    fn level(
        self,
        net: NetId,
        high: bool,
        pin: PinId,
        passed: &mut BTreeSet<NetId>,
    ) -> Fact<Control> {
        let line = self.line(net, pin);
        let label = self.label(pin);
        let first = line.drivers.first().or(line.ports.first()).copied();
        if let Some(driver) = first {
            let mut others: BTreeSet<PinId> = line.drivers.union(&line.ports).copied().collect();
            others.remove(&driver);
            let control = Control::Driven {
                driver,
                high,
                others,
                idle: self.idle(&line, high, pin),
            };
            let rule = format!("{} drives {label}", self.label(driver));
            return if line.drivers.is_empty() {
                Fact::new(control, Provenance::Assumed { rule })
            } else {
                Fact::new(control, Provenance::Derived { rule })
            };
        }
        match line.transistors[..] {
            [] => {}
            [edge] => {
                passed.extend(&line.nets);
                let pulls_up = self.power.is_rail(edge.a) || self.power.is_rail(edge.b);
                let control = self.through(edge, pulls_up == high, pin, passed);
                // One that never pulls the other way leaves the line to its pulls
                if pulls_up == high || control.value != Control::Always {
                    return control;
                }
            }
            _ => return self.unknown(format!("several transistors set {label}")),
        }
        self.held(&line, high, pin)
    }

    /// What sets a driven line while its driver has no supply; `None` when nothing is known to
    fn idle(self, line: &Line, high: bool, pin: PinId) -> Option<Box<Control>> {
        if !line.transistors.is_empty() {
            return None;
        }
        let control = self.held(line, high, pin).value;
        (control != Control::Unknown).then(|| Box::new(control))
    }

    /// When the pulls of a line hold it `high`, or low
    fn held(self, line: &Line, high: bool, pin: PinId) -> Fact<Control> {
        let label = self.label(pin);
        if let Some(what) = &line.unclear {
            return self.unknown(format!("{what} may set {label}"));
        }
        let derived = |control, rule: String| Fact::new(control, Provenance::Derived { rule });
        if !line.rails.is_empty() {
            let names: Vec<&str> = line
                .rails
                .iter()
                .map(|r| self.view.board.net(*r).name.as_str())
                .collect();
            let rule = format!("{label} follows {}", names.join(", "));
            let control = Control::Rails {
                rails: line.rails.clone(),
                inverted: !high,
            };
            return derived(control, rule);
        }
        let inner = self.pins.get(pin).and_then(|p| p.pull.as_ref());
        let level = if line.down {
            Some((false, format!("{label} is tied to ground")))
        } else {
            inner.map(|pull| {
                let up = pull.value.side == PullSide::Up;
                (up, format!("{label} is held by its internal pull"))
            })
        };
        match level {
            Some((up, rule)) if up == high => derived(Control::Always, rule),
            Some((_, rule)) => derived(Control::Never, rule),
            None => self.unknown(format!("nothing sets {label}")),
        }
    }

    /// When a transistor on the line of `pin` conducts, or does not
    fn through(
        self,
        edge: Edge,
        conducting: bool,
        pin: PinId,
        passed: &mut BTreeSet<NetId>,
    ) -> Fact<Control> {
        let name = &self.view.board.part(edge.part).designator;
        let Element::Transistor {
            control: Some(gate),
        } = edge.element
        else {
            return self.unknown(format!("the control pin of {name} is not known"));
        };
        let Some(on_high) = self.on_high(edge.part) else {
            return self.unknown(format!("the polarity of {name} is not known"));
        };
        if passed.contains(&gate) {
            return self.unknown(format!("{name} sets {} in a loop", self.label(pin)));
        }
        self.level(gate, conducting == on_high, pin, passed)
    }

    /// Follows the line of `net` through everything that passes a level, up to rails and grounds
    fn line(self, net: NetId, own: PinId) -> Line {
        let mut line = Line::default();
        let mut open = vec![net];
        while let Some(net) = open.pop() {
            if self.power.is_ground(net) {
                line.down = true;
                continue;
            }
            if self.power.is_rail(net) {
                line.rails.insert(net);
                continue;
            }
            if !line.nets.insert(net) {
                continue;
            }
            for edge in self.conduction.edges_at(net) {
                self.follow(edge, net, &mut line, &mut open);
            }
            for pin in crate::graph::net_pins(self.view.board, net) {
                if pin == own || !self.view.fitted(self.view.board.pin(pin).part) {
                    continue;
                }
                match self.at(pin) {
                    At::Reads => {}
                    At::Drives => {
                        line.drivers.insert(pin);
                    }
                    At::Port => {
                        line.ports.insert(pin);
                    }
                    At::PowerGood(rail) => {
                        line.rails.insert(rail);
                    }
                    At::Unclear => line.unclear = Some(self.label(pin)),
                }
            }
        }
        // What the line switches does not set it: a pull to the common source of two transistors leads there
        let Line {
            nets, transistors, ..
        } = &mut line;
        transistors.retain(|e| {
            !matches!(e.element, Element::Transistor { control: Some(gate) } if nets.contains(&gate))
        });
        line
    }

    /// Goes on from `net` through one channel
    fn follow(self, edge: &Edge, net: NetId, line: &mut Line, open: &mut Vec<NetId>) {
        let far = edge.far(net);
        let power = self.power.is_power_net(far);
        let name = &self.view.board.part(edge.part).designator;
        match edge.element {
            Element::Resistor(_)
            | Element::Inductor
            | Element::Ferrite
            | Element::Short
            | Element::Fuse => open.push(far),
            // A diode from a rail pulls up, one to a rail or from a ground is a clamp
            Element::Diode if !power => open.push(far),
            Element::Diode if self.power.is_rail(far) && far == edge.a => {
                line.unclear = Some(name.clone());
            }
            Element::Switch if !self.classes.get(edge.part).is_switch() => {
                line.unclear = Some(name.clone());
            }
            Element::Switch => {
                line.drivers.insert(edge.pin_at(net));
            }
            Element::Transistor { .. } if power => line.transistors.push(*edge),
            Element::Transistor { .. }
            | Element::PassGate
            | Element::Buffered
            | Element::Isolated => line.unclear = Some(name.clone()),
            Element::Diode
            | Element::Zener
            | Element::Clamp
            | Element::BodyDiode
            | Element::Capacitor(_)
            | Element::Coupled => {}
        }
    }

    fn at(self, pin: PinId) -> At {
        let part = self.view.board.pin(pin).part;
        let class = self.classes.get(part);
        if class.is_connector() {
            return At::Drives;
        }
        // What the conduction graph has as a channel, and parts without a level of their own
        if !class.is_ic() && class != PartClass::Unknown {
            return At::Reads;
        }
        let model = self.pins.get(pin);
        let what = model.and_then(|m| m.what.as_ref()).map(|f| f.value);
        let drive = model.and_then(|m| m.drive.as_ref()).map(|f| f.value);
        if what == Some(PinUse::PowerGood) {
            let mut outputs = self.tree.of_part(part).filter_map(|c| c.output);
            return match (outputs.next(), outputs.next()) {
                (Some(rail), None) => At::PowerGood(rail),
                _ => At::Unclear,
            };
        }
        if drive == Some(Drive::Input) || what.is_some_and(PinUse::is_enable) {
            return At::Reads;
        }
        // The output of a supervisor, a fault flag, a gate driver or an amplifier is no switch
        let regulates = matches!(
            what,
            Some(PinUse::Reset { .. } | PinUse::Interrupt | PinUse::Gate)
        ) || matches!(class, PartClass::Opamp | PartClass::Comparator);
        match drive {
            _ if regulates => At::Unclear,
            Some(_) => At::Drives,
            None if class.is_programmable() => At::Port,
            None if what == Some(PinUse::NoConnect) => At::Reads,
            None => At::Unclear,
        }
    }

    fn label(self, pin: PinId) -> String {
        pin_label(self.view.board, pin)
    }

    pub(super) fn unknown(self, rule: String) -> Fact<Control> {
        Fact::new(Control::Unknown, Provenance::Assumed { rule })
    }
}
