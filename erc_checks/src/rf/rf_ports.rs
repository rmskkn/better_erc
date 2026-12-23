//! The RF side of a board: the RF ports of radios and front-end parts, antennas and coaxial connectors, and the
//! network between them through capacitors, inductors and small resistors. Shared by the `RF` checks.
//!
//! No analysis has a use for an RF pin, so a port is known by its name on a part that is a radio by its part data,
//! description or library. What is not certain is left out.

use crate::Ctx;
use crate::meta::Param;
use crate::package_pins::from_entry;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::class::ConnectorKind;
use erc_model::part_data::{ModuleAntenna, PartEntry, RadioData};
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) const SERIES_MAX: Param = Param {
    name: "series_max",
    default: 100.0,
    unit: "ohm",
    doc: "the largest series resistor an RF signal is followed through",
    choices: &[],
};

pub(super) const PARTS_MAX: Param = Param {
    name: "parts_max",
    default: 8.0,
    unit: "parts",
    doc: "the most parts in series an RF signal is followed through",
    choices: &[],
};

/// Radio systems that transmit, as a symbol's description names them
const SYSTEMS: &[&str] = &[
    "bluetooth",
    "ble",
    "wi-fi",
    "wifi",
    "lora",
    "lorawan",
    "zigbee",
    "802.15.4",
    "802.11",
    "802.11b",
    "2.4ghz",
    "2.4 ghz",
    "sub-ghz",
    "sub-1ghz",
    "sub-1 ghz",
    "wireless mcu",
    "uwb",
    "ultra wideband",
    "ultra wide band",
    "lte",
    "lte-m",
    "nb-iot",
    "gsm",
    "sigfox",
];

/// Parts that transmit, in general
const TRANSMITTERS: &[&str] = &["transceiver", "transmitter"];

/// Parts that receive only, unless a word of the lists above says otherwise
const RECEIVERS: &[&str] = &["receiver", "gnss", "gps"];

/// Magnetic coupling: the "antenna" is a coil, with rules of its own
const NEAR_FIELD: &[&str] = &["nfc", "rfid"];

/// Parts on the way to an antenna, whose description often names it
const ON_THE_WAY: &[&str] = &[
    "filter",
    "balun",
    "diplexer",
    "duplexer",
    "splitter",
    "coupler",
    "attenuator",
    "limiter",
];

const FRONT_ENDS: &[&str] = &[
    "rf switch",
    "antenna switch",
    "spst",
    "spdt",
    "sp3t",
    "sp4t",
    "front-end module",
    "front end module",
    "rf front-end",
    "range extender",
    "low-noise amplifier",
    "low noise amplifier",
    "power amplifier",
    "rf amplifier",
];

/// Port names that only radios have, letters and digits only
const RADIO_PORTS: &[&str] = &[
    "RFIO", "RFO", "RFOLF", "RFOHF", "RFOLP", "RFOHP", "RFI", "RFIP", "RFILF", "RFIHF", "LNAIN",
    "PABOOST",
];

/// Port names that other parts may have too
const PORTS: &[&str] = &[
    "ANT",
    "ANT1",
    "ANT2",
    "ANTP",
    "ANTN",
    "ANTP1",
    "ANTENNA",
    "ANTMAIN",
    "MAINANT",
    "AUXANT",
    "GNSSANT",
    "ANTGNSS",
    "ANTTRX",
    "ANTDRX",
    "ANTWIFI",
    "ANTWIFIBT",
    "GSMANT",
    "BTANT",
    "LORAANT",
    "24GANT",
    "RF",
    "RF1",
    "RFP",
    "RFN",
    "RFIN",
    "RFOUT",
    "RFANT",
    "BTRF",
    "PAOUT",
    "PA",
    "LNA",
    "LNAP",
    "LNAN",
];

/// The ports of a sub-GHz transceiver without any of the names above (Si446x); other parts have pins of these names for
/// a serial line, so they count only together and on a part that names a radio system
const SPLIT_PORTS: &[&str] = &["TX", "RXP", "RXN"];

/// The pins of the reference crystal of a radio chip, letters and digits only
const CRYSTAL_PINS: &[&str] = &[
    "XTA", "XC1", "XOSCQ1", "XTAL1", "XTALP", "XTALN", "XIN", "OSC1", "OSCIN",
];

/// Control inputs of front-end parts, letters and digits only and without a number at the end
const CONTROLS: &[&str] = &[
    "CTRL", "CONTROL", "CTL", "CTRLA", "CTRLB", "CTLA", "CTLB", "VCTL", "VCTRL", "PAEN", "LNAEN",
    "HGM", "CTX", "CRX", "CPS", "CSD", "CHL", "TXEN", "RXEN", "TXRX", "RXTX", "TR", "EN",
];

/// Whether a radio is a chip or a module, which has the matching network inside
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Build {
    Chip,
    Module,
    /// The symbol does not say
    Unknown,
}

pub(super) struct Radio<'c> {
    pub part: PartId,
    /// Its RF pins, in pin order
    pub ports: Vec<PinId>,
    pub build: Build,
    /// It never transmits
    pub receive_only: bool,
    /// The part data, when it says where the RF signal goes
    pub data: Option<(&'c PartEntry, &'c RadioData)>,
}

impl Radio<'_> {
    /// Where the RF signal goes by the part data
    pub fn antenna(&self) -> Option<ModuleAntenna> {
        self.data.map(|(_, radio)| radio.antenna)
    }

    /// Whether the module radiates by itself or has its own connector: its RF pins carry nothing
    pub fn is_complete(&self) -> bool {
        matches!(
            self.antenna(),
            Some(ModuleAntenna::Onboard | ModuleAntenna::Connector)
        )
    }

    /// Where it is known from which pins are the RF ports
    pub fn source(&self) -> Provenance {
        self.data.map_or_else(
            || Provenance::Derived {
                rule: "RF port by the pin's name on a radio".into(),
            },
            |(entry, _)| from_entry(entry),
        )
    }
}

/// An RF switch, amplifier or front-end module
pub(super) struct FrontEnd {
    pub part: PartId,
    pub ports: Vec<PinId>,
    /// The inputs that select its path, gain or mode
    pub controls: Vec<PinId>,
}

/// What a symbol says about its part, in lower case
fn text(cx: &Ctx, part: PartId) -> String {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    format!(
        "{} {} {} {}",
        p.lib_id,
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    )
    .to_lowercase()
}

/// Whether one of `words` is in `text`, not inside a longer word
fn says(text: &str, words: &[&str]) -> bool {
    let inside = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    words.iter().any(|word| {
        text.match_indices(word).any(|(at, _)| {
            !inside(text[..at].chars().next_back())
                && !inside(text[at + word.len()..].chars().next())
        })
    })
}

/// A pin name's letters and digits, in upper case
fn bare(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn is_port_name(name: &str) -> bool {
    RADIO_PORTS.contains(&name) || PORTS.contains(&name)
}

/// The pins of a part that `wanted` takes by their bare name; supply inputs and pins without a connection inside are
/// none
fn pins_named(cx: &Ctx, part: PartId, wanted: impl Fn(&str) -> bool) -> Vec<PinId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|p| {
            let pin = b.pin(*p);
            !matches!(
                pin.etype.get(),
                Some(EcadPinType::PowerIn | EcadPinType::NoConnect)
            ) && wanted(&bare(&pin.name))
        })
        .collect()
}

/// The pins of a part with the name of an RF port. Pins named `RF0`, `RF1`, `RF2` are those of a microcontroller's port
/// F, and none of them is.
fn ports_named(cx: &Ctx, part: PartId, wanted: impl Fn(&str) -> bool) -> Vec<PinId> {
    let is_bit = |n: &str| {
        n.strip_prefix("RF")
            .is_some_and(|bit| bit.parse::<u8>().is_ok())
    };
    let port_f = cx.classes().get(part).is_programmable() && pins_named(cx, part, is_bit).len() > 1;
    pins_named(cx, part, |n| wanted(n) && !(port_f && is_bit(n)))
}

/// The ports of a radio with an input pair and an output of its own, all named as a serial line's
fn split_ports(cx: &Ctx, part: PartId, text: &str) -> Vec<PinId> {
    let ports = pins_named(cx, part, |n| SPLIT_PORTS.contains(&n));
    if says(text, SYSTEMS) && ports.len() == SPLIT_PORTS.len() {
        ports
    } else {
        Vec::new()
    }
}

/// The fitted radios with an RF pin
pub(super) fn radios<'c>(cx: &'c Ctx) -> Vec<Radio<'c>> {
    cx.view()
        .fitted_components()
        .filter_map(|part| radio(cx, part))
        .collect()
}

fn radio<'c>(cx: &'c Ctx, part: PartId) -> Option<Radio<'c>> {
    let class = cx.classes().get(part);
    let text = text(cx, part);
    let stated = cx
        .part_data()
        .get(part)
        .and_then(|entry| Some((entry, entry.data.radio.as_ref()?)));
    let ports = match stated {
        Some((_, radio)) => named_pins(cx.view(), part, &radio.ports),
        None => {
            if !(class.is_ic() || class == PartClass::Unknown) || is_front_end(cx, part, &text) {
                return None;
            }
            let near_field = says(&text, NEAR_FIELD) && !says(&text, SYSTEMS);
            let described = [SYSTEMS, TRANSMITTERS, RECEIVERS]
                .iter()
                .any(|words| says(&text, words));
            let own_ports = ports_named(cx, part, |n| {
                RADIO_PORTS.contains(&n) || (matches!(n, "RF" | "RF1") && class.is_programmable())
            });
            if near_field || !(described || !own_ports.is_empty()) {
                return None;
            }
            let ports = ports_named(cx, part, is_port_name);
            if ports.is_empty() {
                split_ports(cx, part, &text)
            } else {
                ports
            }
        }
    };
    if ports.is_empty() {
        return None;
    }
    let transmits = says(&text, SYSTEMS) || says(&text, TRANSMITTERS);
    Some(Radio {
        part,
        ports,
        build: if stated.is_some() {
            Build::Module
        } else {
            build(cx, part, &text)
        },
        receive_only: !transmits && says(&text, RECEIVERS),
        data: stated,
    })
}

/// Chip or module, by the words of the symbol and the pins for a crystal, which a module has inside
fn build(cx: &Ctx, part: PartId, text: &str) -> Build {
    if says(text, &["sip", "system in package"]) {
        return Build::Module;
    }
    // KiCad's description of some radio MCUs says "module"
    if text.starts_with("mcu_") {
        return Build::Chip;
    }
    if says(&text.replace('_', " "), &["module"]) {
        return Build::Module;
    }
    if pins_named(cx, part, |n| CRYSTAL_PINS.contains(&n)).is_empty() {
        Build::Unknown
    } else {
        Build::Chip
    }
}

/// Whether the library of a part holds only RF switches or amplifiers
fn in_front_end_library(text: &str) -> bool {
    let library = text.split(':').next().unwrap_or("");
    library.contains("rf_switch") || library.contains("rf_amplifier")
}

fn is_front_end(cx: &Ctx, part: PartId, text: &str) -> bool {
    let class = cx.classes().get(part);
    let own_library = in_front_end_library(text);
    (class.is_ic() || class.is_switch() || class == PartClass::Unknown)
        && !class.is_programmable()
        && !says(text, TRANSMITTERS)
        && (own_library || says(text, FRONT_ENDS) && !front_end_ports(cx, part, text).is_empty())
}

/// The RF pins of a switch, amplifier or front-end module. `J1`, `INPUT` and `OUTPUT2` are RF pins only on a part that
/// is for RF by its own text: an audio amplifier has an input too.
fn front_end_ports(cx: &Ctx, part: PartId, text: &str) -> Vec<PinId> {
    let for_rf = in_front_end_library(text) || says(text, &["rf", "gaas"]);
    pins_named(cx, part, |name| {
        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let plain = matches!(stem, "INPUT" | "OUTPUT") || (stem == "J" && name.len() == 2);
        is_front_end_port(name) || (for_rf && plain)
    })
}

/// `RFC`, `RF3`, `RF_IN`, `RF_OUT1`, `ANT`
fn is_front_end_port(name: &str) -> bool {
    let after = name.strip_prefix("RF").unwrap_or("");
    let numbered = after.len() == 1 && after.starts_with(|c: char| c.is_ascii_digit());
    is_port_name(name)
        || numbered
        || matches!(after, "C" | "COM")
        || after.starts_with("IN")
        || after.starts_with("OUT")
}

/// The fitted RF switches, amplifiers and front-end modules
pub(super) fn front_ends(cx: &Ctx) -> Vec<FrontEnd> {
    cx.view()
        .fitted_components()
        .map(|part| (part, text(cx, part)))
        .filter(|(part, text)| is_front_end(cx, *part, text))
        .map(|(part, text)| FrontEnd {
            part,
            ports: front_end_ports(cx, part, &text),
            controls: controls(cx, part),
        })
        .collect()
}

fn controls(cx: &Ctx, part: PartId) -> Vec<PinId> {
    let named = pins_named(cx, part, |name| {
        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let numbered = stem.len() < name.len();
        CONTROLS.contains(&stem)
            || (numbered && matches!(stem, "V" | "VC"))
            || matches!(name, "A" | "B")
    });
    named
        .into_iter()
        .filter(|p| {
            let given = matches!(
                cx.board().pin(*p).etype.get(),
                Some(EcadPinType::Output | EcadPinType::PowerOut)
            );
            let supply = matches!(cx.pins().what(*p), Some(PinUse::Supply | PinUse::Ground));
            !given && !supply
        })
        .collect()
}

/// Whether a part is an antenna: by its symbol's name, its designator (`AE1`), or a description of a part with a few
/// pins
pub(crate) fn is_antenna(cx: &Ctx, part: PartId) -> bool {
    let p = cx.board().part(part);
    let class = cx.classes().get(part);
    if class.is_connector() {
        return false;
    }
    // A part to protect or tune an antenna line names the antenna too
    let beside = class.is_diode()
        || class.is_resistor()
        || class.is_capacitor()
        || class == PartClass::FerriteBead;
    let symbol = p
        .lib_id
        .split_once(':')
        .map_or(&*p.lib_id, |(_, name)| name);
    let prefix = p
        .designator
        .trim_end_matches(|c: char| !c.is_ascii_alphabetic());
    let text = text(cx, part);
    symbol.to_lowercase().starts_with("antenna")
        || matches!(prefix, "AE" | "ANT")
        || p.pins.len() <= 4
            && !beside
            && says(&text, &["antenna"])
            && !says(&text, ON_THE_WAY)
            && !is_front_end(cx, part, &text)
}

/// Whether a part is a coaxial connector at the end of a path: one with two signals is a test connector in line
fn is_coax(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part)
        == PartClass::Connector {
            kind: Some(ConnectorKind::Coax),
        }
        && signal_nets(cx, part).len() == 1
}

/// The nets of a part that are neither rails nor grounds and join another part
pub(super) fn signal_nets(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .filter_map(|p| b.pin(*p).net)
        .filter(|n| !cx.power().is_power_net(*n) && is_wired(cx, *n))
        .collect()
}

/// Whether a net joins pins of two parts, fitted or not
pub(super) fn is_wired(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let parts: BTreeSet<PartId> = net_pins(b, net).map(|p| b.pin(p).part).collect();
    parts.len() > 1
}

/// A fitted part in series with an RF signal
#[derive(Clone, Copy)]
pub(super) struct Hop {
    pub part: PartId,
    to: NetId,
    /// A capacitor, an inductor or a 0 Ω resistor: its footprint can take another part to match the impedance
    tunes: bool,
}

/// The nets an RF signal reaches from one of them, nearest first
pub(super) struct Walk {
    start: NetId,
    nets: Vec<(NetId, Vec<Hop>)>,
}

/// Whether a channel passes an RF signal on, and then whether its footprint can tune it
fn passes(edge: &Edge, series_max: f64) -> Option<bool> {
    match edge.element {
        Element::Capacitor(_) | Element::Inductor | Element::Coupled => Some(true),
        Element::Resistor(Some(ohms)) if ohms <= series_max => Some(ohms <= 0.0),
        Element::Ferrite | Element::Short => Some(false),
        _ => None,
    }
}

impl Walk {
    /// Follows the signal from `start` through the fitted parts; rails and grounds end it
    pub fn from(cx: &Ctx, start: NetId, series_max: f64, parts_max: f64) -> Walk {
        let mut nets: Vec<(NetId, Vec<Hop>)> = Vec::new();
        let mut seen = BTreeSet::from([start]);
        let mut queue: VecDeque<(NetId, Vec<Hop>)> = VecDeque::from([(start, Vec::new())]);
        while let Some((net, path)) = queue.pop_front() {
            if (path.len() as f64) < parts_max {
                for edge in cx.conduction().edges_at(net) {
                    let far = edge.far(net);
                    let Some(tunes) = passes(edge, series_max) else {
                        continue;
                    };
                    if cx.power().is_power_net(far) || !seen.insert(far) {
                        continue;
                    }
                    let mut longer = path.clone();
                    longer.push(Hop {
                        part: edge.part,
                        to: far,
                        tunes,
                    });
                    queue.push_back((far, longer));
                }
            }
            nets.push((net, path));
        }
        Walk { start, nets }
    }

    /// Every net reached, the start first, with the parts on the way
    pub fn nets(&self) -> impl Iterator<Item = (NetId, &[Hop])> {
        self.nets.iter().map(|(net, path)| (*net, path.as_slice()))
    }

    /// The footprints on `path` that can match the impedance
    pub fn matching(&self, cx: &Ctx, path: &[Hop]) -> Matching {
        let mut parts: BTreeSet<PartId> = BTreeSet::new();
        // Whether something is shunted to ground before the first tuning part, between two of them, after the last
        let mut shunted = vec![false];
        let mut at = |net: NetId, shunted: &mut Vec<bool>| {
            let found = shunts(cx, net);
            if let Some(last) = shunted.last_mut() {
                *last |= !found.is_empty();
            }
            parts.extend(found);
        };
        at(self.start, &mut shunted);
        for hop in path {
            if hop.tunes {
                shunted.push(false);
            }
            at(hop.to, &mut shunted);
        }
        parts.extend(path.iter().filter(|h| h.tunes).map(|h| h.part));
        let pi = shunted.windows(2).any(|w| w[0] && w[1]);
        let tee = shunted.len() > 2 && shunted[1..shunted.len() - 1].contains(&true);
        Matching {
            parts,
            complete: pi || tee,
        }
    }

    /// Where the signal ends besides the parts it passes, `own` left out
    pub fn ends(&self, cx: &Ctx, own: PartId, series_max: f64) -> Vec<End> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, path) in &self.nets {
            for part in net_pins(b, *net).map(|p| b.pin(p).part) {
                if part == own || !cx.fitted(part) || is_passed(cx, *net, part, series_max) {
                    continue;
                }
                let kind = if is_antenna(cx, part) {
                    EndKind::Antenna
                } else if is_coax(cx, part) {
                    EndKind::Coax
                } else {
                    EndKind::Other
                };
                out.push(End {
                    part,
                    kind,
                    path: path.clone(),
                });
            }
        }
        out
    }
}

/// Whether a part at `net` is on the way or beside it, not an end: one the signal passes, or a passive
fn is_passed(cx: &Ctx, net: NetId, part: PartId, series_max: f64) -> bool {
    let class = cx.classes().get(part);
    class.is_resistor()
        || class.is_capacitor()
        || class.is_diode()
        || matches!(
            class,
            PartClass::Inductor | PartClass::FerriteBead | PartClass::NetTie
        )
        || cx
            .conduction()
            .edges_at(net)
            .any(|e| e.part == part && passes(e, series_max).is_some())
}

/// The footprints from `net` to ground that can tune it: fitted capacitors and inductors, and any of the two or a
/// resistor that is not fitted
fn shunts(cx: &Ctx, net: NetId) -> Vec<PartId> {
    let b = cx.board();
    let tuning = |net: NetId| {
        cx.conduction()
            .edges_at(net)
            .filter(|e| matches!(e.element, Element::Capacitor(_) | Element::Inductor))
    };
    // A capacitor and an inductor in series to ground, a trap for a harmonic, shunt the line as one part does
    let is_trap = |first: PartId, middle: NetId| {
        net_pins(b, middle).count() == 2
            && tuning(middle).any(|e| e.part != first && cx.power().is_ground(e.far(middle)))
    };
    let fitted = tuning(net)
        .filter(|e| cx.power().is_ground(e.far(net)) || is_trap(e.part, e.far(net)))
        .map(|e| e.part);
    let empty = net_pins(b, net).map(|p| b.pin(p).part).filter(|part| {
        let class = cx.classes().get(*part);
        let tunes = class.is_resistor() || class.is_capacitor() || class == PartClass::Inductor;
        let pins = &b.part(*part).pins;
        let grounded = pins
            .iter()
            .filter_map(|p| b.pin(*p).net)
            .any(|n| cx.power().is_ground(n));
        !cx.fitted(*part) && tunes && pins.len() == 2 && grounded
    });
    fitted.chain(empty).collect()
}

/// The matching footprints on a path
pub(super) struct Matching {
    pub parts: BTreeSet<PartId>,
    /// They make a π (shunt, series, shunt) or a T (series, shunt, series)
    pub complete: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EndKind {
    Antenna,
    Coax,
    /// Any other part: a filter, a switch, a header, a test point
    Other,
}

pub(super) struct End {
    pub part: PartId,
    pub kind: EndKind,
    pub path: Vec<Hop>,
}

impl End {
    /// An antenna or the cable to one
    pub fn is_feed(&self) -> bool {
        matches!(self.kind, EndKind::Antenna | EndKind::Coax)
    }
}

/// An RF pin that can feed an antenna
#[derive(Clone, Copy)]
pub(super) struct Source {
    pub pin: PinId,
    /// Of a radio chip, which needs a network of its own (`RF-1`)
    pub chip: bool,
    pub receive_only: bool,
}

/// The RF pins of radios and front-end parts by net; those of a module with its own antenna are `RF-7`'s
pub(super) fn sources(cx: &Ctx) -> BTreeMap<NetId, Vec<Source>> {
    let radios = radios(cx);
    let of_radios = radios.iter().filter(|r| !r.is_complete()).flat_map(|r| {
        r.ports.iter().map(move |pin| Source {
            pin: *pin,
            chip: r.build == Build::Chip,
            receive_only: r.receive_only,
        })
    });
    let of_front_ends = front_ends(cx).into_iter().flat_map(|f| {
        f.ports.into_iter().map(|pin| Source {
            pin,
            chip: false,
            receive_only: false,
        })
    });
    let mut out: BTreeMap<NetId, Vec<Source>> = BTreeMap::new();
    for source in of_radios.chain(of_front_ends) {
        if let Some(net) = cx.board().pin(source.pin).net {
            out.entry(net).or_default().push(source);
        }
    }
    out
}

/// The fitted antennas and coaxial connectors
pub(super) fn feeds(cx: &Ctx) -> Vec<(PartId, EndKind)> {
    cx.view()
        .fitted_components()
        .filter_map(|part| {
            if is_antenna(cx, part) {
                Some((part, EndKind::Antenna))
            } else {
                is_coax(cx, part).then_some((part, EndKind::Coax))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{RADIO_PORTS, bare, is_front_end_port, is_port_name, says};

    #[test]
    fn port_names() {
        for name in [
            "ANT",
            "RF_P",
            "LNA_IN",
            "RFO_HP",
            "RFI_N",
            "2.4G_Ant",
            "ANT-WIFI/BT",
        ] {
            assert!(is_port_name(&bare(name)), "{name}");
        }
        for name in ["VDD_RF", "ANT_DET", "PA10", "RF_SYNC", "ANT_NC"] {
            assert!(!is_port_name(&bare(name)), "{name}");
        }
        assert!(!RADIO_PORTS.contains(&bare("RF_IN").as_str()));
        assert!(is_front_end_port("RFC") && is_front_end_port("RFOUT2"));
        assert!(!is_front_end_port("CTRL") && !is_front_end_port("VDD"));
    }

    #[test]
    fn whole_words() {
        assert!(says("wi-fi 802.11b/g/n, ble 5", &["802.11b"]));
        assert!(says("wi-fi 802.11b/g/n, ble 5", &["ble"]));
        assert!(!says("programmable", &["ble"]));
    }
}
