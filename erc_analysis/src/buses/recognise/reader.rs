//! Which nets are lines, what told so and what each shares with others

use super::parts::{Use, read_as, uses};
use super::words::{self, DATA, Word};
use crate::buses::{Inputs, InterfaceKind, Told};
use crate::conduction::Element;
use crate::graph::net_pins;
use crate::names::base;
use erc_model::part_data::ResetRole;
use erc_model::system::primary_name;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// Largest resistor in series with a logic line, ohms
const SERIES_OHMS_MAX: f64 = 1000.0;
/// Largest resistor in series with a bus line, ohms; a larger one ends the bus
const BUS_SERIES_OHMS_MAX: f64 = 47.0;

/// What a line shares with the others of its interface
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Tie {
    /// The sheet and the rest of the net's name
    Name(InterfaceKind, String, String),
    /// A port of a part
    Port(InterfaceKind, PartId, String),
    /// A line, itself or one on the other side of a series part
    Net(NetId),
}

/// A net found to be a line
#[derive(Clone, Debug)]
pub(super) struct Found {
    pub(super) net: NetId,
    pub(super) word: Word,
    pub(super) told: Told,
    pub(super) ties: BTreeSet<Tie>,
    /// The resistors between the net and the line that led to it, ohms
    series_ohms: f64,
}

/// What a pin says of its net
#[derive(Clone, Debug)]
struct Reading {
    pin: PinId,
    part: PartId,
    word: Word,
    told: Told,
    /// It says more than the net's own name
    overrides_net: bool,
}

/// Reads the nets of the fitted parts
pub(super) struct Reader<'a> {
    pub(super) inputs: Inputs<'a>,
    uses: BTreeMap<PartId, Vec<Use>>,
}

/// The kinds whose lines are of one interface: a flash has the lines of SPI and of QSPI
pub(super) fn family(kind: InterfaceKind) -> InterfaceKind {
    match kind {
        InterfaceKind::Qspi => InterfaceKind::Spi,
        kind => kind,
    }
}

impl<'a> Reader<'a> {
    pub(super) fn new(inputs: Inputs<'a>) -> Self {
        let parts = inputs.view.fitted_components();
        let known = parts.map(|p| (p, uses(inputs.view, inputs.classes, p)));
        Reader {
            inputs,
            uses: known.filter(|(_, uses)| !uses.is_empty()).collect(),
        }
    }

    /// What a part is on its interfaces
    pub(super) fn uses(&self, part: PartId) -> &[Use] {
        self.uses.get(&part).map_or(&[], Vec::as_slice)
    }

    fn class(&self, part: PartId) -> PartClass {
        self.inputs.classes.get(part)
    }

    /// The pins of fitted parts on a net
    pub(super) fn pins(&self, net: NetId) -> impl Iterator<Item = PinId> + '_ {
        let view = self.inputs.view;
        net_pins(view.board, net).filter(move |p| view.fitted(view.board.pin(*p).part))
    }

    /// A part that sends or receives, leads off the board or lets a probe on it; not one a line only passes
    pub(super) fn is_member(&self, part: PartId) -> bool {
        let class = self.class(part);
        class.is_ic()
            || class.is_connector()
            || matches!(
                class,
                PartClass::Mated | PartClass::TestPoint | PartClass::Unknown
            )
    }

    /// The members on a net
    fn members(&self, net: NetId) -> BTreeSet<PartId> {
        let board = self.inputs.view.board;
        let parts = self.pins(net).map(|p| board.pin(p).part);
        parts.filter(|p| self.is_member(*p)).collect()
    }

    /// The members on a net and on those that series parts join to it
    fn ends(&self, net: NetId) -> BTreeSet<PartId> {
        let mut nets = BTreeSet::from([net]);
        let mut open = vec![net];
        while let Some(net) = open.pop() {
            for edge in self.inputs.conduction.edges_at(net) {
                let far = edge.far(net);
                if passes(edge.element, SERIES_OHMS_MAX).is_some()
                    && !self.inputs.power.is_power_net(far)
                    && nets.insert(far)
                {
                    open.push(far);
                }
            }
        }
        nets.into_iter().flat_map(|n| self.members(n)).collect()
    }

    /// Every line of the board
    pub(super) fn lines(&self) -> Vec<Found> {
        let board = self.inputs.view.board;
        let nets = (0..board.nets.len()).map(NetId::from_index);
        let signals = nets.filter(|n| {
            board.net(*n).kind != NetKind::Unconnected && !self.inputs.power.is_power_net(*n)
        });
        let mut found: Vec<Found> = signals.filter_map(|n| self.line(n)).collect();
        self.follow_series(&mut found);
        found
    }

    /// What the net's own name says, and the sheet it is on
    fn named(&self, net: NetId) -> Option<(Word, String)> {
        let n = self.inputs.view.board.net(net);
        if n.kind != NetKind::Named {
            return None;
        }
        let name = primary_name(&n.name);
        let own = base(name);
        let sheet = name.strip_suffix(own).unwrap_or_default();
        Some((words::read(own)?, sheet.to_owned()))
    }

    /// What a net's name or its pins say it is
    fn line(&self, net: NetId) -> Option<Found> {
        // The variant may fit none of its parts
        self.pins(net).next()?;
        let mut readings: Vec<Reading> = self.pins(net).filter_map(|p| self.pin(net, p)).collect();
        // A part with one use for its pin says more than a controller's
        readings.sort_by_key(|r| (self.class(r.part).is_programmable(), r.part, r.pin));
        let named = self.named(net);
        let sure = readings.iter().find(|r| r.overrides_net);
        let (mut word, mut told) = match (sure, &named) {
            (Some(sure), Some((name, _))) if name.kind == sure.word.kind => {
                (name.clone(), Told::NetName)
            }
            (Some(sure), _) => (sure.word.clone(), sure.told),
            (None, Some((name, _))) => (name.clone(), Told::NetName),
            (None, None) => readings.first().map(|r| (r.word.clone(), r.told))?,
        };
        let kind = family(word.kind);
        readings.retain(|r| family(r.word.kind) == kind);
        if kind == InterfaceKind::Spi && (word.signal == DATA || told != Told::NetName) {
            self.settle_direction(&readings, &mut word, &mut told);
        }
        let mut ties = BTreeSet::from([Tie::Net(net)]);
        if let Some((name, sheet)) = named.filter(|(name, _)| family(name.kind) == kind) {
            ties.insert(Tie::Name(kind, sheet, name.port));
        }
        for r in readings {
            // A controller's pins without a port's name can be of any two ports, but it has one debug port
            if kind == InterfaceKind::Debug {
                ties.insert(Tie::Port(kind, r.part, String::new()));
            } else if !r.word.port.is_empty() || !self.class(r.part).is_programmable() {
                ties.insert(Tie::Port(kind, r.part, r.word.port));
            }
        }
        Some(Found {
            net,
            word,
            told,
            ties,
            series_ohms: 0.0,
        })
    }

    /// The direction of SPI data from the devices on it: one device's output into the next one's input, or both on one
    /// wire, stay without
    fn settle_direction(&self, readings: &[Reading], word: &mut Word, told: &mut Told) {
        let devices = readings.iter().filter(|r| {
            !self.class(r.part).is_programmable() && matches!(&*r.word.signal, "MOSI" | "MISO")
        });
        let devices: Vec<&Reading> = devices.collect();
        let Some(first) = devices.first() else {
            return;
        };
        if devices.iter().any(|r| r.word.signal != first.word.signal) {
            DATA.clone_into(&mut word.signal);
        } else if word.signal == DATA {
            word.signal.clone_from(&first.word.signal);
            *told = first.told;
        }
    }

    /// The one interface signal of a pin; `None` when it has several, as a pin of a controller mostly
    fn pin(&self, net: NetId, pin: PinId) -> Option<Reading> {
        let p = self.inputs.view.board.pin(pin);
        let part = p.part;
        let class = self.class(part);
        // A soft-start pin is called `SS` too
        let is_other = matches!(
            class,
            PartClass::Regulator { .. }
                | PartClass::LoadSwitch
                | PartClass::Opamp
                | PartClass::Comparator
                | PartClass::TestPoint
        );
        if is_other || !self.is_member(part) {
            return None;
        }
        let name = p.alt.as_deref().unwrap_or(&p.name);
        let own = words::read(name);
        let by_use = self
            .uses(part)
            .iter()
            .find_map(|u| Some((*u, read_as(*u, name)?)));
        let reading = |word: Word, told: Told, overrides_net: bool| Reading {
            pin,
            part,
            word,
            told,
            overrides_net,
        };
        if let Some((use_, word)) = by_use {
            let same = |own: &Word| own.kind == word.kind && own.signal == word.signal;
            let told = if own.as_ref().is_some_and(same) {
                Told::PinName(pin)
            } else {
                Told::Part(pin)
            };
            // `WP` and `HOLD` of a flash are data lines only where a controller has them
            let is_optional = matches!(&*word.signal, "IO2" | "IO3");
            if is_optional && !self.ends(net).iter().any(|p| self.drives(*p)) {
                return None;
            }
            return Some(reading(word, told, use_.overrides_net()));
        }
        let Some(word) = own else {
            let word = self.at_reset(net, pin)?;
            return Some(reading(word, Told::Part(pin), false));
        };
        // `TXD0` of a PHY without its bus is no UART
        if self.uses(part).contains(&Use::EthernetPhy) && word.kind == InterfaceKind::Uart {
            return None;
        }
        // A controller's pin named after a function may be a plain output: `PA13/SWDIO` on an LED
        if class.is_programmable() && self.ends(net).iter().all(|p| *p == part) {
            return None;
        }
        let word = self.named_by_controller(net, part, word);
        Some(reading(word, Told::PinName(pin), false))
    }

    /// A part that may start a transfer, or the way to one
    fn drives(&self, part: PartId) -> bool {
        let class = self.class(part);
        class.is_programmable() || class.is_connector() || class == PartClass::Mated
    }

    /// A UART line of a device as the controller on it names it: what a GPS sends is `RX`
    fn named_by_controller(&self, net: NetId, part: PartId, word: Word) -> Word {
        let class = self.class(part);
        if word.kind != InterfaceKind::Uart || !class.is_ic() || class.is_programmable() {
            return word;
        }
        let ends = self.ends(net);
        if !ends.iter().any(|p| self.class(*p).is_programmable()) {
            return word;
        }
        let signal = match &*word.signal {
            "TX" => "RX",
            "RX" => "TX",
            "RTS" => "CTS",
            "CTS" => "RTS",
            signal => signal,
        };
        Word {
            signal: signal.to_owned(),
            ..word
        }
    }

    /// The debug line a controller's port is from reset on (`PA13`), where the net leads off the board. The JTAG lines
    /// are ports like others, so they count only beside SWDIO or SWCLK on the same connector.
    fn at_reset(&self, net: NetId, pin: PinId) -> Option<Word> {
        let board = self.inputs.view.board;
        let role = |pin: PinId| {
            let mut roles = self.inputs.mcu.at_reset(pin).iter().copied();
            roles.find(|r| r.is_debug())
        };
        let part = board.pin(pin).part;
        let found = role(pin)?;
        let mut others = self.ends(net);
        others.remove(&part);
        let leads_off = |p: &PartId| {
            let class = self.class(*p);
            class.is_connector() || matches!(class, PartClass::Mated | PartClass::TestPoint)
        };
        if others.is_empty() || !others.iter().all(leads_off) {
            return None;
        }
        let is_main = |role: ResetRole| matches!(role, ResetRole::Swdio | ResetRole::Swclk);
        if !is_main(found) {
            let main = board.part(part).pins.iter().copied();
            let mut main = main.filter(|p| role(*p).is_some_and(is_main));
            let beside = |p: PinId| {
                let net = board.pin(p).net;
                net.is_some_and(|n| !self.ends(n).is_disjoint(&others))
            };
            if !main.any(beside) {
                return None;
            }
        }
        let signal = match found {
            ResetRole::Swdio => "SWDIO",
            ResetRole::Swclk => "SWCLK",
            ResetRole::Jtdi => "TDI",
            ResetRole::Jtdo => "TDO",
            ResetRole::Jtrst => "TRST",
            _ => return None,
        };
        Some(Word::of(InterfaceKind::Debug, signal))
    }

    /// Adds the nets that series parts join to a line and that lead to a member, and ties the lines that one joins
    fn follow_series(&self, found: &mut Vec<Found>) {
        let mut at: BTreeMap<NetId, usize> =
            found.iter().enumerate().map(|(i, f)| (f.net, i)).collect();
        let mut next = 0;
        while next < found.len() {
            let from = found[next].clone();
            let ohms_max = series_ohms_max(&from.word);
            // The coupling capacitor of a lane
            let is_coupled = from.word.kind == InterfaceKind::HighSpeed;
            for edge in self.inputs.conduction.edges_at(from.net) {
                let far = edge.far(from.net);
                let ohms = match edge.element {
                    Element::Capacitor(_) if is_coupled => Some(0.0),
                    element => passes(element, ohms_max),
                };
                let Some(ohms) = ohms else {
                    continue;
                };
                if self.inputs.power.is_power_net(far) {
                    continue;
                }
                if let Some(&other) = at.get(&far) {
                    if family(found[other].word.kind) == family(from.word.kind) {
                        // All of them, as the net between two series parts goes below
                        found[other].ties.extend(from.ties.iter().cloned());
                    }
                    continue;
                }
                let series_ohms = from.series_ohms + ohms;
                if series_ohms > ohms_max {
                    continue;
                }
                at.insert(far, found.len());
                let mut ties = from.ties.clone();
                ties.insert(Tie::Net(far));
                found.push(Found {
                    net: far,
                    word: from.word.clone(),
                    told: Told::Series(edge.part),
                    ties,
                    series_ohms,
                });
            }
            next += 1;
        }
        // The middle of a divider, or the gate behind a resistor
        found.retain(|f| !matches!(f.told, Told::Series(_)) || !self.members(f.net).is_empty());
    }
}

/// The most resistance in series with a line, ohms. The logic side of a CAN transceiver is no bus.
fn series_ohms_max(word: &Word) -> f64 {
    let is_logic = matches!(&*word.signal, "TX" | "RX");
    match word.kind {
        InterfaceKind::Can if is_logic => SERIES_OHMS_MAX,
        InterfaceKind::Can
        | InterfaceKind::Rs485
        | InterfaceKind::Lin
        | InterfaceKind::Usb
        | InterfaceKind::Mipi
        | InterfaceKind::HighSpeed => BUS_SERIES_OHMS_MAX,
        _ => SERIES_OHMS_MAX,
    }
}

/// The resistance a line passes an element with, ohms; `None` when it does not pass, or over a value that does not read
fn passes(element: Element, ohms_max: f64) -> Option<f64> {
    match element {
        Element::Resistor(ohms) => ohms.filter(|ohms| *ohms <= ohms_max),
        Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => Some(0.0),
        _ => None,
    }
}
