//! Channels of diodes and transistors: each diode of an array from its anode to its cathode, each transistor's main
//! path with the net that controls it, and a MOSFET's body diode.

use super::Element;
use super::reader::{Channel, NOT_CONNECTED, Reader, Term, affixes, by_tag, per_net};
use crate::pins::PinUse;
use erc_model::EcadPinType;
use erc_model::class::{Channel as Polarity, DiodeKind, PartClass};
use std::collections::BTreeSet;

/// Pins with what tells their channel apart
type Tagged<'t> = Vec<(String, &'t Term)>;

/// The anodes and cathodes of a part
type Poles<'t> = (Tagged<'t>, Tagged<'t>);

const COMMON: &[&str] = &["COM", "COMMON"];

/// Whether a pin name is an anode's (`A`, `A1`, `RA`: true) or a cathode's (`K`, `2K`, `GK`: false), with its number
/// or colour
fn pole(name: &str) -> Option<(bool, String)> {
    let (before, middle, after) = affixes(name);
    let (colour, letter) = match middle {
        "A" | "ANODE" => ("", true),
        "K" | "CATHODE" => ("", false),
        _ => {
            let letter = middle.strip_prefix(['R', 'G', 'B', 'W', 'Y'])?;
            let colour = &middle[..middle.len() - letter.len()];
            match letter {
                "A" => (colour, true),
                "K" => (colour, false),
                _ => return None,
            }
        }
    };
    Some((letter, format!("{before}{colour}{after}")))
}

/// The anodes and cathodes by pin name, else by the pin model
fn poles<'r>(r: &'r Reader) -> Poles<'r> {
    let (mut anodes, mut cathodes) = (Vec::new(), Vec::new());
    for t in &r.terms {
        match pole(&t.name) {
            Some((true, tag)) => anodes.push((tag, t)),
            Some((false, tag)) => cathodes.push((tag, t)),
            None => {}
        }
    }
    if anodes.is_empty() && cathodes.is_empty() {
        let used = |what: PinUse| -> Tagged {
            r.terms
                .iter()
                .filter(|t| r.pins.what(t.id) == Some(what))
                .map(|t| (String::new(), t))
                .collect()
        };
        return (used(PinUse::Anode), used(PinUse::Cathode));
    }
    // `C` is a cathode beside an anode, when no pin is named `K`
    if cathodes.is_empty() {
        cathodes = r
            .terms
            .iter()
            .filter(|t| t.name == "C")
            .map(|t| (String::new(), t))
            .collect();
    }
    (anodes, cathodes)
}

pub(super) fn diodes(r: &Reader, kind: Option<DiodeKind>) -> Vec<Channel> {
    let (anodes, cathodes) = poles(r);
    let tvs = matches!(kind, Some(DiodeKind::Tvs { .. }));
    if tvs && cathodes.is_empty() {
        return match r.ends() {
            Some((a, b)) => vec![(Element::Clamp, a.id, b.id)],
            None if anodes.is_empty() => clamps_to_ground(r, kind),
            None => two_way_clamps(r, &anodes),
        };
    }
    if anodes.is_empty() && cathodes.is_empty() {
        let pairs = bridge(r).or_else(|| known_dual(r)).unwrap_or_default();
        return pairs
            .into_iter()
            .map(|(a, k)| (Element::Diode, a.id, k.id))
            .collect();
    }
    let other: Vec<&Term> = r
        .terms
        .iter()
        .filter(|t| {
            !t.is(NOT_CONNECTED)
                && !t.is(COMMON)
                && !anodes.iter().chain(&cathodes).any(|(_, p)| p.id == t.id)
        })
        .collect();
    // An adjustable shunt regulator conducts from cathode to anode above its set voltage, as a Zener does
    let shunt = matches!(other[..], [t] if t.is(&["REF", "ADJ"]));
    let element = match kind {
        Some(DiodeKind::Tvs {
            bidirectional: Some(true),
        }) => Element::Clamp,
        Some(DiodeKind::Zener | DiodeKind::Tvs { .. }) => Element::Zener,
        _ if shunt => Element::Zener,
        _ => Element::Diode,
    };
    let pairs = match by_tags(&anodes, &cathodes) {
        None if other.is_empty() || shunt => {
            by_unit(r, &anodes, &cathodes).or_else(|| by_common_pin(r, &anodes, &cathodes))
        }
        pairs => pairs,
    };
    pairs
        .unwrap_or_default()
        .into_iter()
        .map(|(a, k)| (element, a.id, k.id))
        .collect()
}

/// The LEDs inside a connector, by pin names in pairs: a colour or an LED's name with `A` and `K` (`GA`, `GK`), or an
/// LED's name with `+` and `-` (`LED1+`, `LED1-`). `1A` and `1K` alone are contacts of two rows.
pub(super) fn jack_leds(r: &Reader) -> Vec<Channel> {
    const COLOURS: &[&str] = &[
        "G", "Y", "R", "O", "B", "W", "GRN", "YEL", "GREEN", "YELLOW", "RED", "ORANGE", "BLUE",
    ];
    r.terms
        .iter()
        .filter_map(|anode| {
            let name = anode.name.to_uppercase();
            let (base, end) = [("A", "K"), ("+", "-")]
                .into_iter()
                .find_map(|(own, other)| Some((name.strip_suffix(own)?, other)))?;
            let colour = end == "K" && COLOURS.contains(&base.trim_end_matches('_'));
            if !colour && !base.contains("LED") {
                return None;
            }
            let partner = format!("{base}{end}");
            let cathode = r.terms.iter().find(|t| t.name.to_uppercase() == partner)?;
            Some((Element::Diode, anode.id, cathode.id))
        })
        .collect()
}

/// Several diodes paired by the number or colour in their pin names
fn by_tags<'t>(anodes: &Tagged<'t>, cathodes: &Tagged<'t>) -> Option<Vec<(&'t Term, &'t Term)>> {
    if anodes.iter().any(|(tag, _)| tag.is_empty()) {
        return None;
    }
    by_tag(anodes, cathodes)
}

/// Diodes drawn one per symbol unit
fn by_unit<'r>(
    r: &Reader,
    anodes: &Tagged<'r>,
    cathodes: &Tagged<'r>,
) -> Option<Vec<(&'r Term, &'r Term)>> {
    if r.terms.iter().any(|t| t.is(COMMON)) {
        return None;
    }
    let units = |poles: &Tagged<'r>| -> Tagged<'r> {
        poles
            .iter()
            .map(|(_, t)| (t.unit.to_string(), *t))
            .collect()
    };
    let (a, k) = (units(anodes), units(cathodes));
    let single = a.len() == 1;
    // With several diodes, unit 0 holds what they share or what a netlist does not say
    if !single && a.iter().chain(&k).any(|(unit, _)| unit == "0") {
        return None;
    }
    by_tag(&a, &k)
}

/// Dual diodes: a common anode or cathode, or two in series over their common pin. `None` when the symbol says one
/// and its pins another.
fn by_common_pin<'r>(
    r: &'r Reader,
    anodes: &Tagged<'r>,
    cathodes: &Tagged<'r>,
) -> Option<Vec<(&'r Term, &'r Term)>> {
    let common: Vec<&Term> = r.terms.iter().filter(|t| t.is(COMMON)).collect();
    if let [c] = common[..] {
        let ([(_, a)], [(_, k)]) = (&anodes[..], &cathodes[..]) else {
            return None;
        };
        return Some(vec![(*a, c), (c, *k)]);
    }
    let ends = |poles: &Tagged<'r>| per_net(&poles.iter().map(|(_, t)| *t).collect::<Vec<_>>());
    let (anode_ends, cathode_ends) = (ends(anodes), ends(cathodes));
    if !common.is_empty() || (anode_ends.len() > 1 && cathode_ends.len() > 1) {
        return None;
    }
    if anodes.len() + cathodes.len() == 3 {
        let symbol = r.symbol.to_lowercase();
        let says = |name: &str, words: &str| {
            symbol.contains(name) || (!symbol.contains("_common") && r.says(&[words]))
        };
        if r.says(&["in series", "dual series", "dual_series"])
            || (says("commoncathode", "common cathode") && cathodes.len() != 1)
            || (says("commonanode", "common anode") && anodes.len() != 1)
        {
            return None;
        }
    }
    Some(
        anode_ends
            .into_iter()
            .flat_map(|a| cathode_ends.iter().map(move |k| (a, *k)))
            .collect(),
    )
}

/// A diode bridge: from each AC pin to `+`, from `-` to each AC pin
fn bridge<'r>(r: &'r Reader) -> Option<Vec<(&'r Term, &'r Term)>> {
    let plus = r.terms.iter().find(|t| t.name == "+")?;
    let minus = r.terms.iter().find(|t| t.name == "-")?;
    let ac: Vec<&Term> = r
        .terms
        .iter()
        .filter(|t| t.is(&["", "AC", "AC1", "AC2"]))
        .collect();
    let [x, y] = ac[..] else {
        return None;
    };
    (r.terms.len() == 4 && r.says(&["bridge"]))
        .then(|| vec![(x, plus), (y, plus), (minus, x), (minus, y)])
}

/// How a dual diode in SOT23 or SOT323 is wired, each diode as the numbers of its anode and its cathode
type Wiring = [(&'static str, &'static str); 2];
const COMMON_CATHODE: Wiring = [("1", "3"), ("2", "3")];
const COMMON_ANODE: Wiring = [("3", "1"), ("3", "2")];
const SERIES: Wiring = [("1", "3"), ("3", "2")];

/// Dual diodes whose library symbols often leave their pins unnamed. Nexperia data sheets, table "Pinning
/// information": BAT54A Rev. 1 (table 2, page 2), BAT54C Rev. 1 (table 2, page 1), BAT54S Rev. 1 (table 2, page 1),
/// BAT54W series Rev. 3 (table 2, page 2), BAV70 series Rev. 8 (table 3, page 2), BAV99 Rev. 9 (table 2, page 2), BAW56
/// Rev. 7 (table 2, page 1).
const KNOWN_DUALS: &[(&str, Wiring)] = &[
    ("BAT54A", COMMON_ANODE),
    ("BAT54AW", COMMON_ANODE),
    ("BAT54C", COMMON_CATHODE),
    ("BAT54CW", COMMON_CATHODE),
    ("BAT54S", SERIES),
    ("BAT54SW", SERIES),
    ("BAV70", COMMON_CATHODE),
    ("BAV70W", COMMON_CATHODE),
    ("BAV99", SERIES),
    ("BAW56", COMMON_ANODE),
];

fn known_dual<'r>(r: &'r Reader) -> Option<Vec<(&'r Term, &'r Term)>> {
    let (_, wiring) = KNOWN_DUALS.iter().find(|(name, _)| *name == r.symbol)?;
    if r.terms.len() != 3 || r.terms.iter().any(|t| !t.name.is_empty()) {
        return None;
    }
    wiring
        .iter()
        .map(|(a, k)| Some((r.numbered(a)?, r.numbered(k)?)))
        .collect()
}

/// A dual TVS named by its anodes and a common pin: no direction is stated
fn two_way_clamps(r: &Reader, anodes: &Tagged) -> Vec<Channel> {
    let common: Vec<&Term> = r.terms.iter().filter(|t| t.is(COMMON)).collect();
    let [common] = common[..] else {
        return Vec::new();
    };
    anodes
        .iter()
        .map(|(_, a)| (Element::Clamp, a.id, common.id))
        .collect()
}

/// An ESD array: each named line to the ground pin. The diodes to a supply pin such an array may have are not stated
/// by its pins and are left out.
fn clamps_to_ground(r: &Reader, kind: Option<DiodeKind>) -> Vec<Channel> {
    let is_ground = |t: &Term| {
        t.is(&["GND", "VSS", "VN", "COM", "COMMON"]) || t.net.is_some_and(|n| r.power.is_ground(n))
    };
    let is_line = |t: &Term| {
        !t.name.is_empty()
            && !t.is(NOT_CONNECTED)
            && !t.name.starts_with('V')
            && !matches!(
                t.etype,
                Some(EcadPinType::PowerIn | EcadPinType::PowerOut | EcadPinType::Output)
            )
    };
    let (grounds, rest): (Vec<&Term>, Vec<&Term>) = r.terms.iter().partition(|t| is_ground(t));
    let lines: Vec<&Term> = rest.into_iter().filter(|t| is_line(t)).collect();
    let one_way = matches!(
        kind,
        Some(DiodeKind::Tvs {
            bidirectional: Some(false)
        })
    );
    let lines = per_net(&lines);
    per_net(&grounds)
        .into_iter()
        .flat_map(|g| {
            lines.iter().map(move |l| {
                if one_way {
                    (Element::Zener, g.id, l.id)
                } else {
                    (Element::Clamp, l.id, g.id)
                }
            })
        })
        .collect()
}

/// A transistor's terminal
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leg {
    /// Gate or base
    Control,
    /// Drain or collector
    High,
    /// Source or emitter
    Low,
}

struct LegPin<'t> {
    leg: Leg,
    tag: String,
    term: &'t Term,
}

/// The terminals a pin name states, each with its transistor's number: `G`, `D1`, `2S`, `S1/D2` for a pin two
/// transistors share
fn legs(name: &str, fet: bool) -> Vec<(Leg, String)> {
    name.split('/')
        .filter_map(|n| {
            let (before, middle, after) = affixes(n);
            let leg = match (middle, fet) {
                ("G" | "GATE", true) | ("B" | "BASE", false) => Leg::Control,
                ("D" | "DRAIN", true) | ("C" | "COLLECTOR", false) => Leg::High,
                ("S" | "SOURCE", true) | ("E" | "EMITTER", false) => Leg::Low,
                _ => return None,
            };
            Some((leg, format!("{before}{after}")))
        })
        .collect()
}

/// The terminals of a part's transistors by pin name, else by the pin model
fn leg_pins<'r>(r: &'r Reader, fet: bool) -> Vec<LegPin<'r>> {
    let named: Vec<LegPin> = r
        .terms
        .iter()
        .flat_map(|term| {
            legs(&term.name, fet)
                .into_iter()
                .map(move |(leg, tag)| LegPin { leg, tag, term })
        })
        .collect();
    if !named.is_empty() {
        return named;
    }
    r.terms
        .iter()
        .filter_map(|term| {
            let leg = match (r.pins.what(term.id)?, fet) {
                (PinUse::Gate, true) | (PinUse::Base, false) => Leg::Control,
                (PinUse::Drain, true) | (PinUse::Collector, false) => Leg::High,
                (PinUse::Source, true) | (PinUse::Emitter, false) => Leg::Low,
                _ => return None,
            };
            Some(LegPin {
                leg,
                tag: String::new(),
                term,
            })
        })
        .collect()
}

pub(super) fn transistors(r: &Reader) -> Vec<Channel> {
    let fet = match r.class {
        PartClass::Mosfet { .. } => true,
        PartClass::Bjt { .. } => false,
        // A `Q` of no stated kind: its pin names tell
        _ => leg_pins(r, true).iter().any(|p| p.leg == Leg::Control),
    };
    let pins = leg_pins(r, fet);
    let units: BTreeSet<u32> = pins.iter().map(|p| p.term.unit).collect();
    // Pins of unit 0 belong to every unit
    let own: Vec<u32> = units.iter().copied().filter(|u| *u > 0).collect();
    let units = if own.is_empty() { vec![0] } else { own };
    let polarity = body_polarity(r);
    units
        .into_iter()
        .flat_map(|unit| {
            let of_unit: Vec<&LegPin> = pins
                .iter()
                .filter(|p| p.term.unit == unit || p.term.unit == 0)
                .collect();
            split_transistors(&of_unit, fet)
        })
        .flat_map(|one| transistor(&one, fet, polarity))
        .collect()
}

/// The transistors of one symbol unit: one when it has one gate, else one per number in the pin names, a drain or
/// source without a number shared by all (one `S` for two gates); none when a number is without its gate or has two
fn split_transistors<'p, 't>(pins: &[&'p LegPin<'t>], fet: bool) -> Vec<Vec<&'p LegPin<'t>>> {
    let controls = pins.iter().filter(|p| p.leg == Leg::Control).count();
    if controls == 1 {
        return vec![pins.to_vec()];
    }
    let shared = |p: &LegPin| controls > 1 && p.leg != Leg::Control && p.tag.is_empty();
    let tags: BTreeSet<&str> = pins
        .iter()
        .filter(|p| !shared(p))
        .map(|p| p.tag.as_str())
        .collect();
    let groups: Vec<Vec<&LegPin>> = tags
        .iter()
        .map(|tag| {
            pins.iter()
                .copied()
                .filter(|p| p.tag == *tag || shared(p))
                .collect()
        })
        .collect();
    let count = |group: &[&LegPin], leg: Leg| group.iter().filter(|p| p.leg == leg).count();
    let whole = groups.iter().all(|g| {
        let gate = count(g, Leg::Control);
        // A phototransistor has no base pin; its collector and emitter then have to be single
        gate == 1
            || (gate == 0
                && !fet
                && controls == 0
                && count(g, Leg::High) == 1
                && count(g, Leg::Low) == 1)
    });
    if whole { groups } else { Vec::new() }
}

/// The main path of one transistor, and its body diode when the channel type is known
fn transistor(pins: &[&LegPin], fet: bool, polarity: Option<Polarity>) -> Vec<Channel> {
    let of = |leg: Leg| {
        let terms: Vec<&Term> = pins
            .iter()
            .filter(|p| p.leg == leg)
            .map(|p| p.term)
            .collect();
        per_net(&terms)
    };
    let control = of(Leg::Control).first().and_then(|t| t.net);
    let lows = of(Leg::Low);
    let mut out = Vec::new();
    for high in of(Leg::High) {
        for low in &lows {
            out.push((Element::Transistor { control }, high.id, low.id));
            match polarity.filter(|_| fet) {
                Some(Polarity::N) => out.push((Element::BodyDiode, low.id, high.id)),
                Some(Polarity::P) => out.push((Element::BodyDiode, high.id, low.id)),
                None => {}
            }
        }
    }
    out
}

/// The channel type of a MOSFET; `None` for a pair of both types, whose symbol does not say which is which
fn body_polarity(r: &Reader) -> Option<Polarity> {
    let PartClass::Mosfet { channel } = r.class else {
        return None;
    };
    let both = r.says(&[
        "complementary",
        "n- and p-",
        "p- and n-",
        "n/p",
        "p/n",
        "nmos_pmos",
    ]) || (r.says(&["n-channel", "n channel", "nmos"])
        && r.says(&["p-channel", "p channel", "pmos"]));
    channel.filter(|_| !both)
}
