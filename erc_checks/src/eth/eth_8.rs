//! `ETH-8` MDI pair polarity or pair order against the jack's pinout

use super::eth_ports::joined;
use super::eth_straps::datasheet;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::names::pair_halves;
use erc_analysis::pins::named_pins;
use erc_model::class::ConnectorKind;
use erc_model::part_data::EthernetPhy;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Eth8;

static META: CheckMeta = CheckMeta {
    id: "ETH-8",
    category: "ETH",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_series",
        default: 22.0,
        unit: "ohm",
        doc: "the largest resistor in series with a line that the line is followed through",
        choices: &[],
    }],
};

/// The contacts of an 8P8C jack that each pair of the cable is on, the positive line first
const CONTACTS: [[&str; 2]; 4] = [["1", "2"], ["3", "6"], ["4", "5"], ["7", "8"]];

/// A line of a cable pair: the pair by its place in [`CONTACTS`], and whether it is the negative line
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Contact {
    pair: usize,
    negative: bool,
}

/// Where a pin on the PHY's side of a transformer leads to
#[derive(Clone, Copy)]
struct Landing {
    pin: PinId,
    /// The winding of the part that the pin is an end of
    winding: usize,
    /// The contact of the jack, where it is known
    contact: Option<Contact>,
    /// The pin's name in the jack's symbol says that it is a negative line
    negative: Option<bool>,
    /// The pin of a separate jack
    jack: Option<PinId>,
}

/// What is wrong with a pair
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    /// Its two lines are on two pairs of the cable
    Split,
    /// It is on a pair of the cable that Auto-MDIX does not exchange it with
    Misplaced,
    /// Its two lines are exchanged
    Reversed,
}

/// The two lines of one pair of a PHY, each with its landing
struct Pair {
    fault: Fault,
    lines: [(PinId, Landing); 2],
}

impl Check for Eth8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pairs of each PHY with part data, followed through the transformer to the contacts of the jack: by the part
    /// data of the transformer, or for a jack with one inside by its pin names. Pairs 1/2 and 3/6, and 4/5 and 7/8,
    /// may be exchanged: Auto-MDIX undoes that.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (phy, entry) in &cx.part_data().entries {
            let Some(data) = &entry.data.ethernet_phy else {
                continue;
            };
            if !cx.fitted(*phy) {
                continue;
            }
            let mut faults: BTreeMap<(Fault, PartId), Vec<Pair>> = BTreeMap::new();
            for (place, names) in data.lines.as_chunks::<2>().0.iter().enumerate() {
                let Some(pair) = judged(cx, *phy, place, names) else {
                    continue;
                };
                let magnetics = cx.board().pin(pair.lines[0].1.pin).part;
                let same = faults.entry((pair.fault, magnetics)).or_default();
                same.push(pair);
            }
            for ((fault, magnetics), pairs) in faults {
                out.push(finding(cx, *phy, data, fault, magnetics, &pairs));
            }
        }
        out
    }
}

/// The nets a line goes on to through chokes, beads, ties and small resistors, up to a transformer or a jack
fn followed(cx: &Ctx, pin: PinId) -> Option<BTreeSet<NetId>> {
    let ohms_max = cx.param(&META, "max_series");
    let start = connected(cx, pin).filter(|n| !cx.power().is_power_net(*n))?;
    let through = |edge: &Edge| {
        let class = cx.classes().get(edge.part);
        let line = match edge.element {
            Element::Resistor(ohms) => ohms.is_some_and(|ohms| ohms <= ohms_max),
            Element::Inductor | Element::Ferrite | Element::Short => true,
            _ => false,
        };
        line && class != PartClass::Transformer
            && !class.is_connector()
            && has_no_windings(cx, edge.part)
    };
    let nets = joined(cx, start, through, |net| cx.power().is_power_net(net));
    Some(
        nets.into_iter()
            .filter(|net| !cx.power().is_power_net(*net))
            .collect(),
    )
}

fn has_no_windings(cx: &Ctx, part: PartId) -> bool {
    let entry = cx.part_data().get(part);
    entry.is_none_or(|e| e.data.magnetics.is_none())
}

/// The pair of the PHY that `names` are the lines of, when something is wrong with it
fn judged(cx: &Ctx, phy: PartId, place: usize, names: &[String]) -> Option<Pair> {
    let pin = |name: &String| match named_pins(cx.view(), phy, std::slice::from_ref(name))[..] {
        [pin] => Some(pin),
        _ => None,
    };
    let (positive, negative) = (pin(&names[0])?, pin(&names[1])?);
    let (one, other) = (landing(cx, phy, positive)?, landing(cx, phy, negative)?);
    let part_of = |landing: &Landing| cx.board().pin(landing.pin).part;
    if part_of(&one) != part_of(&other) || one.pin == other.pin {
        return None;
    }
    let fault = match (one.contact, other.contact) {
        (Some(p), Some(n)) if p.pair != n.pair => Fault::Split,
        (Some(p), Some(_)) if p.pair != place && p.pair != place ^ 1 => Fault::Misplaced,
        (Some(p), Some(n)) if p.negative && !n.negative => Fault::Reversed,
        (Some(_), Some(_)) => return None,
        _ if one.winding != other.winding => Fault::Split,
        _ if one.negative == Some(true) && other.negative == Some(false) => Fault::Reversed,
        _ => return None,
    };
    Some(Pair {
        fault,
        lines: [(positive, one), (negative, other)],
    })
}

/// The one end of a transformer's winding that a line of the PHY is on; `None` for none and for several
fn landing(cx: &Ctx, phy: PartId, pin: PinId) -> Option<Landing> {
    let b = cx.board();
    let nets = followed(cx, pin)?;
    let parts: BTreeSet<PartId> = nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|p| b.pin(p).part)
        .filter(|p| *p != phy && cx.fitted(*p))
        .collect();
    let mut found = parts
        .into_iter()
        .flat_map(|part| ends(cx, part))
        .filter(|end| b.pin(end.pin).net.is_some_and(|net| nets.contains(&net)));
    let only = found.next()?;
    found.next().is_none().then_some(only)
}

/// The ends of the windings of a transformer, alone or in a jack: by its part data on the PHY's side, else by the
/// pins that its symbol names as pairs
fn ends(cx: &Ctx, part: PartId) -> Vec<Landing> {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let class = cx.classes().get(part);
    let data = cx.part_data().get(part);
    if let Some(magnetics) = data.and_then(|e| e.data.magnetics.as_ref()) {
        let pad = |number: &String| pins.iter().copied().find(|p| b.pin(*p).number == *number);
        let mut out = Vec::new();
        for (winding, pair) in magnetics.windings.iter().enumerate() {
            for (phy, cable) in pair.phy.iter().zip(&pair.cable) {
                let Some(pin) = pad(phy) else {
                    continue;
                };
                let (contact, jack) = if class.is_connector() {
                    (standard(cable), None)
                } else {
                    let found = pad(cable).and_then(|p| at_jack(cx, p));
                    (found.map(|(_, contact)| contact), found.map(|(pin, _)| pin))
                };
                out.push(Landing {
                    pin,
                    winding,
                    contact,
                    negative: None,
                    jack,
                });
            }
        }
        return out;
    }
    let jack = is_rj45(class);
    if !jack && class != PartClass::Transformer {
        return Vec::new();
    }
    let names: Vec<&str> = pins.iter().map(|p| b.pin(*p).name.as_str()).collect();
    let (pairs, _) = pair_halves(&names);
    pairs
        .iter()
        .enumerate()
        .flat_map(|(winding, pair)| {
            [(pair.pos, false), (pair.neg, true)].map(|(index, negative)| Landing {
                pin: pins[index],
                winding,
                contact: None,
                negative: jack.then_some(negative),
                jack: None,
            })
        })
        .collect()
}

fn is_rj45(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Connector {
            kind: Some(ConnectorKind::Rj45)
        }
    )
}

fn standard(number: &str) -> Option<Contact> {
    CONTACTS.iter().enumerate().find_map(|(pair, contacts)| {
        let line = contacts.iter().position(|c| *c == number)?;
        Some(Contact {
            pair,
            negative: line == 1,
        })
    })
}

/// The one contact of a jack without a transformer that a pad on the cable's side leads to
fn at_jack(cx: &Ctx, pad: PinId) -> Option<(PinId, Contact)> {
    let b = cx.board();
    let mut found = followed(cx, pad)?
        .into_iter()
        .flat_map(|net| net_pins(b, net))
        .filter(|p| {
            let part = b.pin(*p).part;
            cx.fitted(part) && is_plain_jack(cx, part)
        })
        .filter_map(|p| Some((p, standard(&b.pin(p).number)?)));
    let only = found.next()?;
    found.next().is_none().then_some(only)
}

/// A jack whose pads are its contacts: it has the pads 1 to 8 and names no pairs, as one with a transformer does
fn is_plain_jack(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let pins: Vec<_> = b.part(part).pins.iter().map(|p| b.pin(*p)).collect();
    let names: Vec<&str> = pins.iter().map(|p| p.name.as_str()).collect();
    is_rj45(cx.classes().get(part))
        && has_no_windings(cx, part)
        && pair_halves(&names).0.is_empty()
        && CONTACTS
            .iter()
            .flatten()
            .all(|contact| pins.iter().any(|p| p.number == *contact))
}

/// `U1.29 TXP reaches contact 3`
fn way(cx: &Ctx, (pin, landing): &(PinId, Landing)) -> String {
    let b = cx.board();
    let shown = |pin: PinId| format!("{} {}", b.pin_name(pin), b.pin(pin).name);
    let to = match (landing.contact, landing.jack) {
        (Some(contact), jack) => {
            let number = CONTACTS[contact.pair][usize::from(contact.negative)];
            let jack = b.pin(jack.unwrap_or(landing.pin)).part;
            format!("contact {number} of {}", b.part(jack).designator)
        }
        (None, _) => shown(landing.pin),
    };
    format!("{} reaches {to}", shown(*pin))
}

fn finding(
    cx: &Ctx,
    phy: PartId,
    data: &EthernetPhy,
    fault: Fault,
    magnetics: PartId,
    pairs: &[Pair],
) -> Finding {
    let lines = || pairs.iter().flat_map(|pair| &pair.lines);
    let ways: Vec<String> = lines().map(|line| way(cx, line)).collect();
    let (what, effect, fix) = match fault {
        Fault::Split => (
            "a pair is split over two pairs of the cable",
            "the link does not come up, or fails on a longer cable",
            "both lines of each pair on one pair of the cable: contacts 1 and 2, 3 and 6, 4 and 5, 7 and 8",
        ),
        Fault::Misplaced => (
            "a pair is on the wrong pair of the cable",
            "Auto-MDIX exchanges only pair 1/2 with 3/6 and pair 4/5 with 7/8",
            "the pairs in the order of the contacts 1/2, 3/6, 4/5 and 7/8",
        ),
        Fault::Reversed => (
            "the two lines of a pair are exchanged",
            "10BASE-T then works only where the receiver at the other end corrects the polarity, and Auto-MDIX does not",
            "exchange the two lines, or note on the sheet that the polarity is reversed on purpose",
        ),
    };
    let mut f = cx
        .finding(&META)
        .part(phy)
        .pins(lines().map(|(pin, _)| *pin))
        .related_parts([magnetics])
        .related_parts(
            lines()
                .filter_map(|(_, l)| l.jack)
                .map(|pin| cx.board().pin(pin).part),
        )
        .related_pins(lines().flat_map(|(_, l)| [Some(l.pin), l.jack].into_iter().flatten()))
        .message(format!(
            "Ethernet PHY {} on {}: {what}: {}; {effect}",
            designators(cx, [phy]),
            designators(cx, [magnetics]),
            and_list(&ways)
        ))
        .fact(
            "pairs of the PHY",
            data.lines.join(", "),
            datasheet(&data.doc),
        );
    let entry = cx.part_data().get(magnetics);
    f = match entry.and_then(|e| e.data.magnetics.as_ref()) {
        Some(windings) => f.fact(
            "pairs of the transformer",
            windings
                .windings
                .iter()
                .map(|w| format!("{} to {}", w.phy.join("/"), w.cable.join("/")))
                .collect::<Vec<String>>()
                .join(", "),
            datasheet(&windings.doc),
        ),
        None => f.fact(
            "pairs of the transformer",
            "by the pin names of its symbol",
            Provenance::Assumed {
                rule: "pins named as a pair are the ends of one winding".into(),
            },
        ),
    };
    f.fix(fix).build()
}

inventory::submit!(Registered(&Eth8));

#[cfg(test)]
mod tests {
    #[test]
    fn pairs_at_the_jack() {
        // Right: U1 straight on J1, U2 with its two pairs exchanged on J2, U6 through T1 to J6, U8 through T3 to J8
        let found = crate::testing::fingerprints(&super::Eth8, "eth-8_pair_order");
        assert_eq!(
            found,
            [
                "ETH-8:part U3|pin U3.1|pin U3.2",
                "ETH-8:part U4|pin U4.1|pin U4.2|pin U4.3|pin U4.4",
                "ETH-8:part U5|pin U5.3|pin U5.4",
                "ETH-8:part U7|pin U7.1|pin U7.2|pin U7.3|pin U7.4",
            ],
            "{found:?}"
        );
    }
}
