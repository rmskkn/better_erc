//! Channels of passive parts: resistors, capacitors and their arrays, windings, fuses, net ties, jumpers, and pins
//! joined inside a part.

use super::Element;
use super::reader::{Channel, Reader, Term, per_net, stem};
use erc_model::{PinId, Unit};
use std::collections::BTreeMap;

/// Pins the part joins on its own copper: net-tie and jumper pad groups, and pins of one number where the symbol says
/// they are connected
pub(super) fn joined_pins(r: &Reader) -> Vec<Channel> {
    let b = r.view.board;
    let part = b.part(r.part);
    let mut groups: Vec<Vec<PinId>> = part
        .ties
        .iter()
        .map(|group| {
            part.pins
                .iter()
                .copied()
                .filter(|p| group.contains(&b.pin(*p).number))
                .collect()
        })
        .collect();
    let duplicates = part
        .symbol
        .is_some_and(|s| b.symbols[s.index()].duplicate_pins_are_jumpers);
    if duplicates {
        let mut by_number: BTreeMap<&str, Vec<PinId>> = BTreeMap::new();
        for pin in &part.pins {
            let number = b.pin(*pin).number.as_str();
            by_number.entry(number).or_default().push(*pin);
        }
        groups.extend(by_number.into_values());
    }
    groups.iter().flat_map(|g| star(g)).collect()
}

/// The first of `pins` shorted to each other one
fn star(pins: &[PinId]) -> Vec<Channel> {
    let Some((first, rest)) = pins.split_first() else {
        return Vec::new();
    };
    rest.iter()
        .map(|pin| (Element::Short, *first, *pin))
        .collect()
}

pub(super) fn resistors(r: &Reader) -> Vec<Channel> {
    elements(r, Element::Resistor(r.value(Unit::Ohm)))
}

pub(super) fn capacitors(r: &Reader) -> Vec<Channel> {
    elements(r, Element::Capacitor(r.value(Unit::Farad)))
}

pub(super) fn fuse(r: &Reader) -> Vec<Channel> {
    r.ends()
        .map(|(a, b)| (Element::Fuse, a.id, b.id))
        .into_iter()
        .collect()
}

/// The element of a two-terminal part, or each one of an array: isolated (`R1.1` with `R1.2`) or bussed (`common`
/// with every `R1`, `R2`)
fn elements(r: &Reader, element: Element) -> Vec<Channel> {
    if let Some((a, b)) = r.ends() {
        return vec![(element, a.id, b.id)];
    }
    isolated(&r.terms)
        .or_else(|| bussed(&r.terms))
        .unwrap_or_default()
        .into_iter()
        .map(|(a, b)| (element, a.id, b.id))
        .collect()
}

/// The element and end of an array's pin name: `R2.1`, `R2_1`, `R2A` (`R2`, first end)
fn element_end(name: &str) -> Option<(&str, bool)> {
    let end = name.chars().next_back()?;
    let head = &name[..name.len() - end.len_utf8()];
    let (key, first) = match end {
        '1' | '2' => (head.strip_suffix(['.', '_'])?, end == '1'),
        'A' | 'B' => (head.strip_suffix(['.', '_']).unwrap_or(head), end == 'A'),
        _ => return None,
    };
    is_element(key).then_some((key, first))
}

/// `R1`, `C12`: letters and a number
fn is_element(name: &str) -> bool {
    let letters = stem(name);
    letters.len() < name.len()
        && !letters.is_empty()
        && letters.chars().all(|c| c.is_ascii_uppercase())
}

fn isolated(terms: &[Term]) -> Option<Vec<(&Term, &Term)>> {
    let mut ends: BTreeMap<&str, (Option<&Term>, Option<&Term>)> = BTreeMap::new();
    for t in terms {
        let (key, first) = element_end(&t.name)?;
        let pair = ends.entry(key).or_default();
        let slot = if first { &mut pair.0 } else { &mut pair.1 };
        if slot.replace(t).is_some() {
            return None;
        }
    }
    ends.into_values().map(|(a, b)| Some((a?, b?))).collect()
}

fn bussed(terms: &[Term]) -> Option<Vec<(&Term, &Term)>> {
    let named_common = |t: &Term| t.is(&["COM", "COMMON"]);
    // KiCad's split arrays name the common pin `R1` and the elements' own ends `R1.2`, `R2.2`
    let split = terms.iter().filter(|t| is_element(&t.name)).count() == 1;
    let is_common = |t: &Term| named_common(t) || (split && is_element(&t.name));
    let (common, rest): (Vec<&Term>, Vec<&Term>) = terms.iter().partition(|t| is_common(t));
    let [common] = common[..] else {
        return None;
    };
    let own_end = |t: &Term| {
        if split {
            element_end(&t.name).is_some_and(|(_, first)| !first)
        } else {
            is_element(&t.name)
        }
    };
    (rest.len() > 1 && rest.iter().all(|t| own_end(t)))
        .then(|| rest.into_iter().map(|t| (common, t)).collect())
}

/// The windings of an inductor, ferrite bead or choke. The windings of a common-mode choke are lines of their own:
/// no coupling between them, a signal passes along its winding.
pub(super) fn windings(r: &Reader) -> Vec<Channel> {
    let element = if r.class == erc_model::PartClass::FerriteBead {
        Element::Ferrite
    } else {
        Element::Inductor
    };
    let single = elements(r, element);
    if !single.is_empty() {
        return single;
    }
    library_windings(r)
        .or_else(|| drawn_windings(r))
        .unwrap_or_default()
        .into_iter()
        .map(|(a, b)| (element, a.id, b.id))
        .collect()
}

/// The windings of KiCad's own coupled inductors: the digits at the end of the name are the pins of each winding in
/// turn (`L_Coupled_1423`: 1 with 4, 2 with 3), without them pin 1 goes with 2 and 3 with 4
fn library_windings<'r>(r: &'r Reader) -> Option<Vec<(&'r Term, &'r Term)>> {
    let own = (r.symbol.starts_with("L_") && r.symbol.contains("_Coupled"))
        || r.symbol.starts_with("Filter_EMI_LL")
        || r.symbol == "Filter_EMI_CommonMode";
    let count = r.terms.len();
    if !own || !(4..=8).contains(&count) || !count.is_multiple_of(2) {
        return None;
    }
    let digits = &r.symbol[stem(r.symbol).len()..];
    let order: Vec<String> = if digits.is_empty() {
        (1..=count).map(|n| n.to_string()).collect()
    } else {
        digits.chars().map(String::from).collect()
    };
    if order.len() != count {
        return None;
    }
    order
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| Some((r.numbered(&pair[0])?, r.numbered(&pair[1])?)))
        .collect()
}

/// The windings as the symbol draws them: straight across, from a pin on one side to the pin opposite it. `None`
/// unless every pin has exactly one pin opposite.
fn drawn_windings<'r>(r: &'r Reader) -> Option<Vec<(&'r Term, &'r Term)>> {
    let board = r.view.board;
    let [unit] = &board.part(r.part).units[..] else {
        return None;
    };
    let symbol = board
        .geometry
        .as_ref()?
        .sheets
        .iter()
        .flat_map(|s| &s.symbols)
        .find(|s| s.uuid == unit.uuid)?;
    let drawn = |t: &Term| symbol.pins.iter().find(|p| p.number == t.number);
    let mut out: Vec<(&Term, &Term)> = Vec::new();
    for t in &r.terms {
        let at = drawn(t)?;
        let mut opposite = r.terms.iter().filter(|other| {
            drawn(other).is_some_and(|o| {
                let level = if at.outward.is_horizontal() {
                    at.at.y == o.at.y
                } else {
                    at.at.x == o.at.x
                };
                level && o.outward == at.outward.opposite()
            })
        });
        let other = opposite.next()?;
        if opposite.next().is_some() {
            return None;
        }
        if !out.iter().any(|(a, b)| a.id == t.id || b.id == t.id) {
            out.push((t, other));
        }
    }
    Some(out)
}

/// The pin names of each winding of KiCad's transformers, from one end over the taps to the other
const WINDINGS: &[&[&str]] = &[
    &["AA", "AB"],
    &["PR1", "PM", "PR2"],
    &["IN+", "PM", "IN-"],
    &["SA", "SB"],
    &["SC", "SD"],
    &["S1", "S2"],
    &["OUT1A", "OUT1B"],
    &["OUT2A", "OUT2B"],
];

/// The windings of a transformer by pin name, each a DC short of its own, and the ends of the first coupled to those
/// of the others
pub(super) fn transformer(r: &Reader) -> Vec<Channel> {
    let named = |name: &str| {
        let mut with = r.terms.iter().filter(|t| t.name == name);
        with.next().filter(|_| with.next().is_none())
    };
    let mut windings: Vec<Vec<&Term>> = WINDINGS
        .iter()
        .filter_map(|names| names.iter().map(|n| named(n)).collect())
        .collect();
    // KiCad's split secondary has its tap on SC, its double secondary a second winding from SC to SD
    if let (Some(sa), Some(sc), Some(sb), None) =
        (named("SA"), named("SC"), named("SB"), named("SD"))
    {
        windings.retain(|w| w.first().is_none_or(|t| t.id != sa.id));
        windings.push(vec![sa, sc, sb]);
    }
    if windings.is_empty() {
        windings = signed_windings(r);
    }
    let mut out: Vec<Channel> = windings
        .iter()
        .flat_map(|w| w.windows(2).map(|p| (Element::Inductor, p[0].id, p[1].id)))
        .collect();
    let Some((primary, others)) = windings.split_first() else {
        return out;
    };
    for secondary in others {
        let ends = [
            (primary.first(), secondary.first()),
            (primary.last(), secondary.last()),
        ];
        for end in ends {
            if let (Some(p), Some(s)) = end {
                out.push((Element::Coupled, p.id, s.id));
            }
        }
    }
    out
}

/// Two windings named by their ends (`P+` and `P-`, `S+` and `S-`)
fn signed_windings<'r>(r: &'r Reader) -> Vec<Vec<&'r Term>> {
    let out: Vec<Vec<&Term>> = r
        .terms
        .iter()
        .filter_map(|plus| {
            let base = plus.name.strip_suffix('+')?;
            let minus = r
                .terms
                .iter()
                .find(|t| t.name.strip_suffix('-') == Some(base))?;
            Some(vec![plus, minus])
        })
        .collect();
    // With more, the names do not tell which couples to which
    if out.len() == 2 { out } else { Vec::new() }
}

/// A net tie whose pad groups are not known joins all its pins
pub(super) fn net_tie(r: &Reader) -> Vec<Channel> {
    let pins: Vec<PinId> = per_net(&r.terms.iter().collect::<Vec<_>>())
        .iter()
        .map(|t| t.id)
        .collect();
    star(&pins)
}

/// A jumper of two pins, or of three with the common pin in the middle: a short where the symbol says it is bridged,
/// else a switch, which may be open or closed
pub(super) fn jumper(r: &Reader) -> Vec<Channel> {
    let symbol = r.symbol.to_uppercase();
    let element = |closed: bool| {
        if closed {
            Element::Short
        } else {
            Element::Switch
        }
    };
    if let Some((a, b)) = r.ends() {
        let open = symbol.contains("OPEN") || symbol.contains("_NO");
        let closed = r.says(&["bridged", "closed"]);
        return vec![(element(closed && !open), a.id, b.id)];
    }
    let (Some(first), Some(middle), Some(last), 3) = (
        r.numbered("1"),
        r.numbered("2"),
        r.numbered("3"),
        r.terms.len(),
    ) else {
        return Vec::new();
    };
    // `SolderJumper_3_Bridged12`: the numbers of the pins bridged
    let bridged = symbol
        .split_once("BRIDGED")
        .map_or("", |(_, rest)| rest.split('_').next().unwrap_or(rest));
    let joins = |pin: char| bridged.contains(pin) && bridged.contains('2');
    vec![
        (element(joins('1')), first.id, middle.id),
        (element(joins('3')), middle.id, last.id),
    ]
}
