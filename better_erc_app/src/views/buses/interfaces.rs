//! The interfaces besides I2C, read from the names of nets and pins: berc's analyses name the signal a name stands
//! for, and which signals belong together is worked out here.
//!
//! A net counts for an interface when its own name says so, or else a pin on it that has one function only. Nets
//! belong together when their names differ in the signal alone (`SPI1_SCK`, `SPI1_MOSI`), when one part has them as
//! one port (the four lines of a flash), or when a series resistor joins them.

use super::query::Here;
use better_erc::analysis::graph::net_pins;
use better_erc::analysis::interface::{SdPin, is_high_speed_lane, is_mdio, is_mipi_lane, sd_pins};
use better_erc::analysis::names::{Interface, Signal, base, name_signals};
use better_erc::analysis::pin_name::functions;
use better_erc::model::class::TransceiverKind;
use better_erc::model::system::primary_name;
use better_erc::model::{Board, NetId, NetKind, PartClass, PartId, PinId, natural_cmp};
use better_erc::workspace::query::Named;
use better_erc::workspace::{ItemRef, ProjectName};
use std::collections::{BTreeMap, BTreeSet};

/// An interface with its lines
#[derive(Clone, Debug, PartialEq)]
pub struct InterfaceRow {
    pub project: ProjectName,
    pub kind: InterfaceKind,
    /// What the names of its nets have in common (`SPI1`); `None` when that is nothing
    pub name: Option<String>,
    /// The parts and connectors on it, those in series with a line left out
    pub parts: Vec<Named>,
    pub lines: Vec<Line>,
}

/// A net of an interface
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The signal (`SCK`)
    pub signal: String,
    pub net: Named,
    /// The net on every board it runs over
    pub members: Vec<ItemRef>,
    /// The pins of [`InterfaceRow::parts`] on it, each with its own name
    pub pins: Vec<(Named, String)>,
    pub from: Source,
}

/// What says that a net is a line of an interface
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    NetName,
    PinName,
    /// A series resistor to another line
    Series,
}

/// The interfaces that the analyses tell by name
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterfaceKind {
    Spi,
    Uart,
    Can,
    Usb,
    Debug,
    Sd,
    Mdio,
    Mipi,
    HighSpeed,
}

impl InterfaceKind {
    pub fn name(self) -> &'static str {
        match self {
            InterfaceKind::Spi => "SPI",
            InterfaceKind::Uart => "UART",
            InterfaceKind::Can => "CAN",
            InterfaceKind::Usb => "USB",
            InterfaceKind::Debug => "SWD/JTAG",
            InterfaceKind::Sd => "SD/eMMC",
            InterfaceKind::Mdio => "MDIO",
            InterfaceKind::Mipi => "MIPI",
            InterfaceKind::HighSpeed => "High-speed pairs",
        }
    }
}

/// A signal as a name tells it
#[derive(Clone, Debug, PartialEq, Eq)]
struct Told {
    kind: InterfaceKind,
    signal: String,
    /// The rest of the name, which tells two ports of a kind apart (`SPI1`)
    port: String,
}

/// What a line shares with the others of its interface
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tie {
    /// The sheet and the rest of the net's name
    Name(InterfaceKind, String, String),
    /// A port of a part
    Port(InterfaceKind, PartId, String),
    /// A line on the other side of a series part
    Net(NetId),
}

/// A net found to be a line
struct Found {
    net: NetId,
    told: Told,
    from: Source,
    ties: BTreeSet<Tie>,
}

/// The interfaces of a circuit with a net on a selected board, by kind and name
pub(super) fn interfaces(here: &Here<'_>) -> Vec<InterfaceRow> {
    let reader = Reader::new(here);
    let nets = (0..here.circuit.on().nets.len()).map(NetId::from_index);
    let power = &here.circuit.analyses.power;
    let signals = nets.filter(|n| !power.is_power_net(*n));
    let mut found: Vec<Found> = signals.filter_map(|n| reader.line(n)).collect();
    reader.follow_series(&mut found);
    let mut rows: Vec<InterfaceRow> = together(found)
        .into_iter()
        .filter(|group| group.iter().any(|f| here.selects_net(f.net)))
        .filter_map(|group| reader.row(&group))
        .collect();
    rows.sort_by(|a, b| {
        let key = |r: &InterfaceRow| r.name.clone().unwrap_or_default();
        (a.kind.cmp(&b.kind)).then_with(|| natural_cmp(&key(a), &key(b)))
    });
    rows
}

struct Reader<'a> {
    here: &'a Here<'a>,
    /// Card sockets and eMMC, where `CMD` and `D0` mean nothing else
    cards: BTreeSet<PartId>,
}

impl<'a> Reader<'a> {
    fn new(here: &'a Here<'a>) -> Self {
        let board = here.circuit.on();
        let is_card = |part: &PartId| {
            let pins = board.part(*part).pins.iter();
            let functions: Vec<SdPin> = pins.flat_map(|p| sd_pins(&board.pin(*p).name)).collect();
            let class = here.class(*part);
            (class.is_connector() || matches!(class, PartClass::Memory { .. }))
                && [SdPin::Cmd, SdPin::Clk, SdPin::Dat(0)]
                    .iter()
                    .all(|f| functions.contains(f))
        };
        let parts = (0..board.parts.len()).map(PartId::from_index);
        Reader {
            here,
            cards: parts.filter(is_card).collect(),
        }
    }

    /// A part that sends or receives, or leads off the board
    fn is_end(&self, part: PartId) -> bool {
        let class = self.here.class(part);
        class.is_ic() || class.is_connector() || class == PartClass::Mated
    }

    /// What a net's name or its pins say it is
    fn line(&self, net: NetId) -> Option<Found> {
        let board = self.here.circuit.on();
        let n = board.net(net);
        if n.kind == NetKind::Unconnected {
            return None;
        }
        let name = primary_name(&n.name);
        let pins: Vec<(PartId, Told)> = net_pins(board, net)
            .filter_map(|p| Some((board.pin(p).part, self.pin(p)?)))
            .collect();
        let named = match n.kind {
            NetKind::Named => told(base(name)),
            _ => None,
        };
        // A part with one use for its pin says more than a controller's
        let pin = pins
            .iter()
            .min_by_key(|(part, _)| self.here.class(*part).is_programmable());
        // The logic side of a CAN transceiver is no UART, whatever its net is called
        let can = pins.iter().find(|(part, told)| {
            told.kind == InterfaceKind::Can && transceiver(self.here.class(*part)).is_some()
        });
        let (told, from) = match (can, named) {
            (Some((_, told)), _) => (told.clone(), Source::PinName),
            (None, Some(told)) => (told, Source::NetName),
            (None, None) => (pin?.1.clone(), Source::PinName),
        };
        let mut ties = BTreeSet::new();
        if n.kind == NetKind::Named {
            let sheet = name[..name.len() - base(name).len()].to_owned();
            if let Some(t) = self::told(base(name)).filter(|t| t.kind == told.kind) {
                ties.insert(Tie::Name(t.kind, sheet, t.port));
            }
        }
        for (part, pin) in pins.iter().filter(|(_, t)| t.kind == told.kind) {
            // A controller's pins without a port's name can be of any two ports,
            // but it has one debug port
            if pin.kind == InterfaceKind::Debug {
                ties.insert(Tie::Port(pin.kind, *part, String::new()));
            } else if !pin.port.is_empty() || !self.here.class(*part).is_programmable() {
                ties.insert(Tie::Port(pin.kind, *part, pin.port.clone()));
            }
        }
        ties.insert(Tie::Net(net));
        Some(Found {
            net,
            told,
            from,
            ties,
        })
    }

    /// The one interface signal of a pin; `None` when it has several, as a pin of a controller mostly
    fn pin(&self, pin: PinId) -> Option<Told> {
        let p = self.here.circuit.on().pin(pin);
        let name = p.alt.as_deref().unwrap_or(&p.name);
        if self.cards.contains(&p.part) {
            let signal = match *sd_pins(name).first()? {
                SdPin::Cmd => "CMD".to_owned(),
                SdPin::Clk => "CLK".to_owned(),
                SdPin::Dat(n) => format!("D{n}"),
                SdPin::CardDetect => "card detect".to_owned(),
                SdPin::WriteProtect => "write protect".to_owned(),
            };
            return Some(Told {
                kind: InterfaceKind::Sd,
                signal,
                port: String::new(),
            });
        }
        if !self.is_end(p.part) {
            return None;
        }
        let mut told = told(name)?;
        if told.kind == InterfaceKind::Uart {
            match transceiver(self.here.class(p.part)) {
                Some(TransceiverKind::Can) => told.kind = InterfaceKind::Can,
                Some(TransceiverKind::Lin | TransceiverKind::EthPhy) => return None,
                _ => {}
            }
        }
        Some(told)
    }

    /// Adds the nets that a series resistor joins to a line and that lead to a part, and ties the lines that one joins
    fn follow_series(&self, found: &mut Vec<Found>) {
        let board = self.here.circuit.on();
        let power = &self.here.circuit.analyses.power;
        let is_series = |p: PartId| {
            let class = self.here.class(p);
            class == PartClass::Resistor || class.is_dc_tie()
        };
        let mut added: Vec<Found> = Vec::new();
        for i in 0..found.len() {
            let net = found[i].net;
            for part in net_pins(board, net).map(|p| board.pin(p).part) {
                let [a, b] = board.part(part).pins[..] else {
                    continue;
                };
                let ends = [board.pin(a).net, board.pin(b).net];
                let Some(far) = ends.into_iter().flatten().find(|n| *n != net) else {
                    continue;
                };
                if !is_series(part) || power.is_power_net(far) {
                    continue;
                }
                if let Some(other) = found.iter().position(|f| f.net == far) {
                    if found[other].told.kind == found[i].told.kind {
                        found[i].ties.insert(Tie::Net(far));
                    }
                } else if net_pins(board, far).any(|p| self.is_end(board.pin(p).part)) {
                    added.push(Found {
                        net: far,
                        told: found[i].told.clone(),
                        from: Source::Series,
                        ties: [Tie::Net(net), Tie::Net(far)].into(),
                    });
                }
            }
        }
        for f in added {
            if !found.iter().any(|known| known.net == f.net) {
                found.push(f);
            }
        }
    }

    /// The row of the lines in `group`; `None` when they are too few to be an interface
    fn row(&self, group: &[Found]) -> Option<InterfaceRow> {
        let kind = group[0].told.kind;
        let signals: BTreeSet<&str> = group.iter().map(|f| f.told.signal.as_str()).collect();
        // `CS`, `DIN` or `SS` alone can be anything
        if kind == InterfaceKind::Spi && !signals.contains("SCK") {
            return None;
        }
        let board = self.here.circuit.on();
        let mut parts: BTreeSet<PartId> = BTreeSet::new();
        let mut lines: Vec<Line> = Vec::new();
        for f in group {
            let ends: Vec<PinId> = net_pins(board, f.net)
                .filter(|p| self.is_end(board.pin(*p).part))
                .collect();
            parts.extend(ends.iter().map(|p| board.pin(*p).part));
            let pins = ends.iter().map(|p| {
                let pin = board.pin(*p);
                let name = pin.alt.as_deref().unwrap_or(&pin.name);
                let shown = if name.is_empty() || name == "~" {
                    pin.number.clone()
                } else {
                    name.to_owned()
                };
                (self.here.part(pin.part), shown)
            });
            lines.push(Line {
                signal: f.told.signal.clone(),
                net: self.here.net(f.net),
                members: self.here.members(f.net),
                pins: pins.collect(),
                from: f.from,
            });
        }
        lines.sort_by(|a, b| {
            (signal_order(&a.signal).cmp(&signal_order(&b.signal)))
                .then_with(|| natural_cmp(&a.signal, &b.signal))
                .then_with(|| natural_cmp(&a.net.name, &b.net.name))
        });
        let mut parts: Vec<Named> = parts.into_iter().map(|p| self.here.part(p)).collect();
        parts.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        Some(InterfaceRow {
            project: self.here.project().clone(),
            kind,
            name: common_name(board, group),
            parts,
            lines,
        })
    }
}

/// What the lines are called besides their signals: what most names leave, else what the nets' names begin with
fn common_name(board: &Board, group: &[Found]) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for f in group.iter().filter(|f| f.from == Source::NetName) {
        *counts.entry(spoken(&f.told.port)).or_default() += 1;
    }
    let most = counts.values().max().copied().unwrap_or_default();
    let names = counts.iter().filter(|(name, _)| !name.is_empty());
    if let Some((name, _)) = names.clone().find(|(_, n)| **n == most) {
        return Some((*name).to_owned());
    }
    let named = group.iter().map(|f| board.net(f.net));
    let named = named.filter(|n| n.kind == NetKind::Named);
    let names: Vec<&str> = named.map(|n| base(primary_name(&n.name))).collect();
    let [first, rest @ ..] = &names[..] else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    let ends = first.char_indices().filter(|(_, c)| "_-. ".contains(*c));
    let begins = ends.map(|(i, _)| &first[..i]);
    let mut shared = begins.filter(|b| rest.iter().all(|n| n.starts_with(b)));
    shared
        .next_back()
        .map(spoken)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
}

/// A port's name, or nothing for a bare number, which says nothing without its part
fn spoken(port: &str) -> &str {
    match port.contains(|c: char| c.is_alphabetic()) {
        true => port,
        false => "",
    }
}

/// The lines by interface: those that share a tie, over others too
fn together(found: Vec<Found>) -> Vec<Vec<Found>> {
    let mut groups: Vec<(BTreeSet<Tie>, Vec<Found>)> = Vec::new();
    for f in found {
        let mut ties = f.ties.clone();
        let mut lines = vec![f];
        let mut apart = Vec::with_capacity(groups.len() + 1);
        for (other, mut others) in groups {
            if other.is_disjoint(&ties) {
                apart.push((other, others));
            } else {
                ties.extend(other);
                others.append(&mut lines);
                lines = others;
            }
        }
        apart.push((ties, lines));
        groups = apart;
    }
    groups.into_iter().map(|(_, lines)| lines).collect()
}

/// The clock first, then the data, then the rest
fn signal_order(signal: &str) -> usize {
    const FIRST: [&str; 11] = [
        "SCK", "CLK", "SWCLK", "TCK", "CMD", "MOSI", "MISO", "SWDIO", "TX", "RX", "CS",
    ];
    let place = FIRST.iter().position(|s| *s == signal);
    place.unwrap_or(FIRST.len())
}

fn transceiver(class: PartClass) -> Option<TransceiverKind> {
    match class {
        PartClass::Transceiver { kind } => kind,
        _ => None,
    }
}

/// The interface signal a name stands for; `None` when it stands for none or for several
fn told(name: &str) -> Option<Told> {
    let mut found: Option<Told> = None;
    for one in name.split('/') {
        for (kind, signal) in signals(one) {
            let known = Told {
                kind,
                signal,
                port: port(one),
            };
            match &mut found {
                // `SWDIO/TMS` is one line of the debug port, whichever it speaks
                Some(f) if f.kind == kind && kind == InterfaceKind::Debug => {
                    f.signal = format!("{}/{}", f.signal, known.signal);
                }
                Some(f) if f.kind == kind && f.signal == known.signal => {}
                Some(_) => return None,
                None => found = Some(known),
            }
        }
    }
    found
}

fn signals(name: &str) -> Vec<(InterfaceKind, String)> {
    if is_mipi_lane(name) {
        return vec![(InterfaceKind::Mipi, "lane".to_owned())];
    }
    if is_high_speed_lane(name) {
        return vec![(InterfaceKind::HighSpeed, "lane".to_owned())];
    }
    if is_mdio(name) {
        return vec![(InterfaceKind::Mdio, "MDIO".to_owned())];
    }
    let debug: Vec<(InterfaceKind, String)> = functions(name)
        .into_iter()
        .filter(|f| f.function.is_debug() && f.function.name() != "reset")
        .map(|f| (InterfaceKind::Debug, f.function.name().to_owned()))
        .collect();
    if !debug.is_empty() {
        return debug;
    }
    let words = || name.split(['_', '-', '.']).map(str::to_uppercase);
    let is_half = |w: String| matches!(w.as_str(), "P" | "N");
    let is_can = |w: String| w.trim_end_matches(|c: char| c.is_ascii_digit()) == "CAN";
    let half = words().next_back().unwrap_or_default();
    if matches!(half.as_str(), "H" | "L") && words().any(is_can) {
        return vec![(InterfaceKind::Can, format!("CAN{half}"))];
    }
    let known = name_signals(name).into_iter().filter_map(|s| {
        let kind = match s.interface() {
            Interface::I2c => return None,
            Interface::Spi => InterfaceKind::Spi,
            // `TX1_P`: a lane of USB-C or of another pair, no UART
            Interface::Uart if words().any(is_half) => {
                return Some((InterfaceKind::HighSpeed, "lane".to_owned()));
            }
            Interface::Uart => InterfaceKind::Uart,
            Interface::Usb => InterfaceKind::Usb,
            Interface::Can => InterfaceKind::Can,
        };
        let signal = match s {
            Signal::SpiData => "data",
            s => s.name(),
        };
        Some((kind, signal.to_owned()))
    });
    known.collect()
}

/// A name without its signal: `SPI1` of `SPI1_SCK`, `1` of `TXD1`
fn port(name: &str) -> String {
    /// The halves of a pair, and the words of a signal that mean one only beside another word
    const HALVES: [&str; 9] = ["P", "N", "H", "L", "D", "DP", "DM", "DN", "M"];
    let plain = name.replace(['~', '{', '}', '#', '+'], "");
    let words = plain.split(['_', '-', '.', ' ']).filter(|w| !w.is_empty());
    let mut out: Vec<String> = Vec::new();
    for word in words {
        let up = word.to_uppercase();
        let stem = up.trim_end_matches(|c: char| c.is_ascii_digit());
        if HALVES.contains(&stem) || !signals(&up).is_empty() {
            let number = &up[stem.len()..];
            if !number.is_empty() {
                out.push(number.to_owned());
            }
        } else {
            out.push(up);
        }
    }
    out.join("_")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Option<(InterfaceKind, String, String)> {
        told(name).map(|t| (t.kind, t.signal, t.port))
    }

    #[test]
    fn names_tell_the_signal_and_the_port() {
        let is = |name: &str, kind, signal: &str, port: &str| {
            let expected = Some((kind, signal.to_owned(), port.to_owned()));
            assert_eq!(read(name), expected, "{name}");
        };
        is("SPI1_SCK", InterfaceKind::Spi, "SCK", "SPI1");
        is("FLASH_~{CS}", InterfaceKind::Spi, "CS", "FLASH");
        is("TXD1", InterfaceKind::Uart, "TX", "1");
        is("USART1_TX", InterfaceKind::Uart, "TX", "USART1");
        is("CAN1_H", InterfaceKind::Can, "CANH", "CAN1");
        is("TX1_P", InterfaceKind::HighSpeed, "lane", "1");
        is("USB_D+", InterfaceKind::Usb, "D+", "USB");
        is("USB_DM", InterfaceKind::Usb, "D-", "USB");
        is("SWDIO", InterfaceKind::Debug, "SWDIO", "");
    }

    #[test]
    fn a_pin_with_several_functions_tells_none() {
        assert_eq!(read("PA2/USART2_TX/SPI1_SCK"), None);
        assert_eq!(read("PA2"), None);
        assert_eq!(read("I2C1_SCL"), None, "I2C has a table of its own");
    }
}
