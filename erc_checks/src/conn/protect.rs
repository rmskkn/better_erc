//! What `CONN-1`, `CONN-3`, `CONN-9`, `RATE-14` and `USB-18` share: the parts that clamp a line, which way each
//! conducts, the voltage up to which it stays off, the nets it sits on over small series parts, and the lines whose
//! signal goes below ground.

use crate::Ctx;
use crate::rate::rate_11_supply::{database, part_number};
use crate::usb::behind_protector;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::interface::can_line;
use erc_analysis::value::format_si;
use erc_model::class::{DiodeKind, TransceiverKind};
use erc_model::part_data::Figure;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use erc_parts::mpn::mpns;
use std::collections::{BTreeMap, BTreeSet};

/// For [`joined`]: only what has no resistance, so no resistor above 0 Ω
pub(crate) const NO_OHMS: f64 = f64::MIN_POSITIVE;

/// The nets joined to `net` by windings, ferrites, fuses, ties and resistors, `net` among them, each with the
/// resistance on the way where that is below `ohms_max`. A ground ends the way, and so does a rail unless `net` is
/// one.
pub(crate) fn joined(cx: &Ctx, net: NetId, ohms_max: f64) -> BTreeMap<NetId, f64> {
    let power = cx.power();
    let from_rail = power.is_power_net(net);
    let mut nets = BTreeMap::from([(net, 0.0)]);
    let mut open = vec![(net, 0.0)];
    while let Some((at, so_far)) = open.pop() {
        for edge in cx.conduction().edges_at(at) {
            let ohms = match edge.element {
                Element::Resistor(Some(ohms)) => ohms,
                Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => 0.0,
                _ => continue,
            };
            let far = edge.far(at);
            let total = so_far + ohms;
            let ends = power.is_ground(far)
                || power.switching_nodes.contains(&far)
                || (!from_rail && power.is_power_net(far));
            if ends || total >= ohms_max || nets.get(&far).is_some_and(|o| *o <= total) {
                continue;
            }
            nets.insert(far, total);
            open.push((far, total));
        }
    }
    nets
}

/// A TVS or zener between a line and a ground
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Clamp {
    pub part: PartId,
    pub line: NetId,
    /// Its anode is on the line: it conducts from a diode drop up
    pub reversed: bool,
}

/// The TVS and zener diodes from `net` to a ground
pub(crate) fn clamps_on(cx: &Ctx, net: NetId) -> Vec<Clamp> {
    cx.conduction()
        .edges_at(net)
        .filter(|e| matches!(e.element, Element::Zener | Element::Clamp))
        .filter(|e| cx.power().is_ground(e.far(net)))
        .map(|e| Clamp {
            part: e.part,
            line: net,
            reversed: e.element == Element::Zener && e.a == net,
        })
        .collect()
}

/// Every TVS and zener diode of the board from a net that is no ground to a ground, by its part
pub(crate) fn clamps(cx: &Ctx) -> Vec<Clamp> {
    let power = cx.power();
    let lines: BTreeSet<NetId> = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| matches!(e.element, Element::Zener | Element::Clamp))
        .flat_map(|e| [e.a, e.b])
        .filter(|n| !power.is_ground(*n))
        .collect();
    let mut all: Vec<Clamp> = lines.into_iter().flat_map(|n| clamps_on(cx, n)).collect();
    all.sort();
    all
}

/// Which way a clamp conducts below its breakdown voltage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// As a diode one way: it holds the line within a diode drop of ground on that side
    OneWay,
    /// Neither way
    BothWays,
}

/// Which way a TVS or zener conducts, by its symbol, description and part number; `None` when they do not say, or
/// disagree
pub(crate) fn way(cx: &Ctx, part: PartId) -> Option<Fact<Way>> {
    let PartClass::Diode { kind: Some(kind) } = cx.classes().get(part) else {
        return None;
    };
    let by_symbol = match kind {
        _ if says(cx, part, &["asymmetric"]) => Some((Way::BothWays, "described as asymmetrical")),
        DiodeKind::Zener => Some((Way::OneWay, "a zener diode")),
        DiodeKind::Tvs {
            bidirectional: Some(true),
        } => Some((Way::BothWays, "described as bidirectional")),
        DiodeKind::Tvs {
            bidirectional: Some(false),
        } => Some((Way::OneWay, "described as unidirectional")),
        DiodeKind::Tvs {
            bidirectional: None,
        } => has_poles(cx, part).then_some((Way::OneWay, "its pins are an anode and a cathode")),
        _ => return None,
    };
    let view = cx.view();
    let numbers: Vec<&str> = mpns(view, part).into_iter().map(|(_, mpn)| mpn).collect();
    let value = view.value_text(part).filter(|_| numbers.is_empty());
    let mut stated: Vec<(Way, &str)> = by_symbol.into_iter().collect();
    stated.extend(
        numbers
            .into_iter()
            .chain(value)
            .filter_map(suffix_way)
            .map(|way| (way, "by the ending of its part number")),
    );
    let (way, rule) = *stated.first()?;
    stated
        .iter()
        .all(|(other, _)| *other == way)
        .then(|| Fact::new(way, Provenance::Derived { rule: rule.into() }))
}

/// Whether the graph knows an anode and a cathode of a part
fn has_poles(cx: &Ctx, part: PartId) -> bool {
    cx.conduction()
        .edges
        .iter()
        .any(|e| e.part == part && e.element == Element::Zener)
}

/// The way the ending of a TVS number states: `A` after the voltage is one way, `CA` both (`SMF12A`, `SMF12CA`)
fn suffix_way(number: &str) -> Option<Way> {
    let number = number.trim().to_ascii_uppercase();
    let head = number
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .next()?;
    let (stem, way) = match head.strip_suffix("CA") {
        Some(stem) => (stem, Way::BothWays),
        None => (head.strip_suffix('A')?, Way::OneWay),
    };
    stem.ends_with(|c: char| c.is_ascii_digit()).then_some(way)
}

/// Whether the symbol's or the part's description has one of `words`, given in lower case
pub(crate) fn says(cx: &Ctx, part: PartId, words: &[&str]) -> bool {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ]
    .iter()
    .any(|text| {
        let text = text.to_lowercase();
        words.iter().any(|w| text.contains(w))
    })
}

/// Whether something on `net` may take a surge: a TVS or zener, another diode that is no LED and leads it away, a
/// two-terminal part of no known class to a ground (a varistor, a spark gap), or an IC that is a protector
pub(crate) fn guarded(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net)
        .filter(|p| cx.fitted(b.pin(*p).part))
        .any(|pin| {
            let part = b.pin(pin).part;
            let class = cx.classes().get(part);
            let nets = || part_nets(b, part);
            match class {
                PartClass::Diode {
                    kind: Some(DiodeKind::Tvs { .. } | DiodeKind::Zener),
                } => true,
                PartClass::Diode { .. } => !class.is_led() && leads_away(cx, part, net),
                PartClass::Unknown => {
                    nets().len() == 2 && nets().into_iter().any(|n| cx.power().is_ground(n))
                }
                _ => class.is_ic() && is_protector(cx, pin),
            }
        })
}

/// Whether a diode on `net` takes a surge to a rail, a ground or a clamped net. One in series with the line, or to
/// another signal, passes it on.
fn leads_away(cx: &Ctx, diode: PartId, net: NetId) -> bool {
    part_nets(cx.board(), diode)
        .into_iter()
        .filter(|far| *far != net)
        .any(|far| cx.power().is_power_net(far) || !clamps_on(cx, far).is_empty())
}

/// Whether the IC of `pin` protects the line on it: a port protector, or a part whose description says ESD or
/// overvoltage protection
fn is_protector(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let words = ["esd", "ovp", "overvoltage", "port protect", "surge"];
    !behind_protector(cx, pin).is_empty()
        || (!cx.classes().get(part).is_programmable() && says(cx, part, &words))
}

/// Whether a diode conducts from a ground to `net`, so that `net` stays within a diode drop below ground; `except`
/// is left out. A clamp whose way is not known counts.
pub(crate) fn held_at_ground(cx: &Ctx, net: NetId, except: &BTreeSet<PartId>) -> bool {
    let power = cx.power();
    let holds = |e: &Edge| match e.element {
        Element::Diode | Element::Zener | Element::BodyDiode => e.b == net,
        Element::Clamp => way(cx, e.part).is_none_or(|w| w.value == Way::OneWay),
        _ => false,
    };
    cx.conduction()
        .edges_at(net)
        .filter(|e| !except.contains(&e.part) && power.is_ground(e.far(net)))
        .any(holds)
}

/// A voltage a datasheet states, with its place
#[derive(Clone, Debug)]
pub(crate) struct Stated {
    pub volts: f64,
    pub doc: String,
    pub source: Provenance,
}

impl Stated {
    /// `5.2 V (DS1234 p. 3)`
    pub(crate) fn shown(&self) -> String {
        format!("{} ({})", format_si(self.volts, Unit::Volt), self.doc)
    }
}

/// The voltage up to which a clamp surely stays off: a TVS's standoff voltage, a zener's lowest voltage. `None`
/// without part data.
pub(crate) fn stays_off(cx: &Ctx, part: PartId) -> Option<Stated> {
    let entry = cx.part_data().get(part)?;
    let stated = |figure: &Figure, volts: Option<f64>| {
        Some(Stated {
            volts: volts?,
            doc: figure.doc.clone(),
            source: database(entry),
        })
    };
    if let Some(standoff) = entry.data.figures.get("standoff") {
        return stated(standoff, standoff.max);
    }
    let zener = entry.data.figures.get("zener_voltage")?;
    stated(zener, zener.min)
}

/// Clamps of one part number as a message names them: `D1 and D2 (SMF12A)`
pub(crate) fn named(cx: &Ctx, parts: &BTreeSet<PartId>) -> String {
    let list = crate::text::designators(cx, parts.iter().copied());
    match parts.first() {
        Some(first) => format!("{list} ({})", part_number(cx, *first)),
        None => list,
    }
}

/// The names of nets, for a message
pub(crate) fn net_names(cx: &Ctx, nets: &BTreeSet<NetId>) -> String {
    let names: Vec<&str> = nets
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    crate::text::and_list(&names)
}

/// A bus whose lines go below ground
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Bus {
    Can,
    Rs485,
    Rs232,
}

impl Bus {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Bus::Can => "CAN",
            Bus::Rs485 => "RS-485",
            Bus::Rs232 => "RS-232",
        }
    }
}

/// The bus whose line a transceiver's pin drives or receives: CAN by the pin's name, RS-485 and RS-232 by the class
/// of the part and the pin's name
pub(crate) fn bus_of(cx: &Ctx, pin: PinId) -> Option<Bus> {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    if !class.is_ic() || class.is_programmable() {
        return None;
    }
    if can_line(&p.name).is_some() {
        return Some(Bus::Can);
    }
    let letters: String = p
        .name
        .chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    match class {
        PartClass::Transceiver {
            kind: Some(TransceiverKind::Rs485),
        } => matches!(letters.as_str(), "A" | "B" | "Y" | "Z").then_some(Bus::Rs485),
        PartClass::Transceiver {
            kind: Some(TransceiverKind::Rs232),
        } => matches!(
            letters.as_str(),
            "TOUT" | "TXOUT" | "TROUT" | "DOUT" | "RIN" | "RXIN"
        )
        .then_some(Bus::Rs232),
        _ => None,
    }
}

/// Why a line goes below ground in normal operation
#[derive(Clone, Debug)]
pub(crate) enum Below {
    /// It is a line of a bus, by this pin of a transceiver
    Bus(Bus, PinId),
    /// The project states the range of this net, volts
    Stated(NetId, Fact<(f64, f64)>),
}

/// Why one of the nets of a line goes both above and below ground; `None` when nothing says so
pub(crate) fn goes_below(cx: &Ctx, line: &BTreeMap<NetId, f64>) -> Option<Below> {
    let b = cx.board();
    line.keys().find_map(|net| {
        let range = cx
            .power()
            .rails
            .get(net)
            .and_then(|rail| rail.range.as_ref())
            .filter(|r| r.value.0 < 0.0 && r.value.1 > 0.0);
        if let Some(range) = range {
            return Some(Below::Stated(*net, range.clone()));
        }
        net_pins(b, *net)
            .filter(|p| cx.fitted(b.pin(*p).part))
            .find_map(|pin| Some(Below::Bus(bus_of(cx, pin)?, pin)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_by_number() {
        for (number, way) in [
            ("SMF12A", Some(Way::OneWay)),
            ("SMAJ5.0A-13-F", Some(Way::OneWay)),
            ("SMF5V0CA", Some(Way::BothWays)),
            ("smaj58ca", Some(Way::BothWays)),
            ("12V", None),
            ("PESD5V0S1BA", None),
            ("BIDIRECTIONALA", None),
        ] {
            assert_eq!(suffix_way(number), way, "{number}");
        }
    }
}
