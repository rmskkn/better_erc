//! `HS-10` Differential pair P and N swapped between two parts of a link that cannot invert polarity

use super::pair_links::{MAX_HOPS, end_net, is_endpoint, is_usb_connector, line_paths, usb_half};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Mode, Path};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::{is_high_speed_lane, usb_data};
use erc_analysis::names::{Half, pair_halves};
use erc_analysis::pins::named_pins;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs10;

static META: CheckMeta = CheckMeta {
    id: "HS-10",
    category: "HS",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[MAX_HOPS],
};

/// One line of a pair at a part that ends it
#[derive(Clone, Copy)]
pub(super) struct End {
    pub net: NetId,
    pub half: Half,
    pub usb: bool,
    /// The pair among the part's own, the same for its two pins; 0 for USB, whose halves say enough
    pub pair: usize,
}

/// A pin and the pin of the other part it reaches
type Joined = (PinId, PinId);

/// A pair of one part on its way to a pair of another
#[derive(Default)]
struct Joint {
    /// From a P pin to an N pin, and from an N pin to a P pin
    from_pos: Vec<Joined>,
    from_neg: Vec<Joined>,
    /// A line that arrives as it left
    straight: bool,
}

impl Check for Hs10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Pairs of USB 2.0, HDMI and DisplayPort by the names of the pins at both ends, followed through series parts:
    /// P arrives on N and N on P. PCIe and USB 3 receivers invert by themselves, and of other links nothing says
    /// whether they can. A USB pair that `HS-7` follows, and a pair with an end the part data gives a polarity
    /// setting, are left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        // By the two parts and what runs between them
        let mut crossed: BTreeMap<(PartId, PartId, &str), Vec<Joined>> = BTreeMap::new();
        for ((from, to, link, ..), joint) in joints(cx) {
            if joint.straight || joint.from_pos.is_empty() || joint.from_neg.is_empty() {
                continue;
            }
            let lines = joint.from_pos.into_iter().chain(joint.from_neg);
            crossed.entry((from, to, link)).or_default().extend(lines);
        }
        crossed
            .into_iter()
            .map(|((from, to, link), lines)| {
                let what: Vec<String> = lines
                    .iter()
                    .map(|(p, q)| format!("{} reaches {}", shown(b, *p), shown(b, *q)))
                    .collect();
                cx.finding(&META)
                    .parts([from, to])
                    .pins(lines.iter().flat_map(|(p, q)| [*p, *q]))
                    .message(format!(
                        "{link} pair crossed between {} and {}: {}",
                        b.part(from).designator,
                        b.part(to).designator,
                        and_list(&what)
                    ))
                    .fix("exchange the two lines at one end: the receiver cannot invert them")
                    .build()
            })
            .collect()
    }
}

/// Two parts, the link between them, and the pair at each
type JointKey = (PartId, PartId, &'static str, usize, usize);

/// Every pair that runs between two parts, once for the two directions
fn joints(cx: &Ctx) -> BTreeMap<JointKey, Joint> {
    let b = cx.board();
    let max_hops = cx.param(&META, "max_hops") as usize;
    let ends = ends(cx);
    let mut out: BTreeMap<JointKey, Joint> = BTreeMap::new();
    for (&p, end) in &ends {
        let part = b.pin(p).part;
        let modes: &[Mode] = if end.usb {
            &[Mode::Logic]
        } else {
            &[Mode::Logic, Mode::Ac]
        };
        for path in line_paths(cx, end.net, modes, max_hops) {
            for q in net_pins(b, path.end) {
                let far = b.pin(q).part;
                let Some(far_end) = ends.get(&q).filter(|_| part < far) else {
                    continue;
                };
                let Some(link) = link(cx, (p, end), (q, far_end)) else {
                    continue;
                };
                if can_swap(cx, p) || can_swap(cx, q) || followed_by_hs_7(cx, p, q, &path) {
                    continue;
                }
                let joint = out
                    .entry((part, far, link, end.pair, far_end.pair))
                    .or_default();
                match (end.half, far_end.half) {
                    (Half::Pos, Half::Neg) => joint.from_pos.push((p, q)),
                    (Half::Neg, Half::Pos) => joint.from_neg.push((p, q)),
                    _ => joint.straight = true,
                }
            }
        }
    }
    out
}

/// The pins that end a line of a pair, on the connectors and ICs of the board
pub(super) fn ends(cx: &Ctx) -> BTreeMap<PinId, End> {
    let b = cx.board();
    let mut out = BTreeMap::new();
    for part in cx.view().fitted_components() {
        let class = cx.classes().get(part);
        if !class.is_connector() && !is_endpoint(class) {
            continue;
        }
        let pins = &b.part(part).pins;
        let names: Vec<&str> = pins.iter().map(|p| b.pin(*p).name.as_str()).collect();
        for (pair, halves) in pair_halves(&names).0.iter().enumerate() {
            for (at, half) in [(halves.pos, Half::Pos), (halves.neg, Half::Neg)] {
                if let Some(net) = end_net(cx, pins[at]) {
                    let usb = false;
                    out.insert(
                        pins[at],
                        End {
                            net,
                            half,
                            usb,
                            pair,
                        },
                    );
                }
            }
        }
        for &pin in pins {
            if let (Some(half), Some(net)) = (usb_half(cx, pin), end_net(cx, pin)) {
                out.insert(
                    pin,
                    End {
                        net,
                        half,
                        usb: true,
                        pair: 0,
                    },
                );
            }
        }
    }
    out
}

/// What runs between two pins, when it is a link whose receivers cannot invert polarity
pub(super) fn link(
    cx: &Ctx,
    (p, end): (PinId, &End),
    (q, far): (PinId, &End),
) -> Option<&'static str> {
    let b = cx.board();
    if end.usb || far.usb {
        return (end.usb && far.usb).then_some("USB 2.0");
    }
    let names = [p, q].map(|pin| b.pin(pin).name.as_str());
    let word = |starts: &[&str]| {
        names.iter().any(|name| {
            name.to_uppercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| starts.iter().any(|s| w.starts_with(s)))
        })
    };
    let hdmi_connector = [p, q].iter().any(|pin| {
        matches!(
            cx.classes().get(b.pin(*pin).part),
            PartClass::Connector {
                kind: Some(ConnectorKind::Hdmi | ConnectorKind::MicroHdmi)
            }
        )
    });
    if hdmi_connector || word(&["TMDS", "HDMI"]) {
        return Some("HDMI");
    }
    // Of the lanes, only DisplayPort's main link is called ML
    (word(&["ML"]) && names.iter().any(|n| is_high_speed_lane(n))).then_some("DisplayPort")
}

/// Whether the part data says a setting exchanges the pin with the other of its pair
pub(super) fn can_swap(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    cx.part_data().get(part).is_some_and(|entry| {
        entry.data.pins.iter().any(|data| {
            data.polarity_swap == Some(true)
                && named_pins(cx.view(), part, &data.names).contains(&pin)
        })
    })
}

/// Whether `HS-7` follows this line too: from a USB connector through parts of two pins to an IC pin whose name
/// says D+ or D-
pub(super) fn followed_by_hs_7(cx: &Ctx, p: PinId, q: PinId, path: &Path) -> bool {
    let b = cx.board();
    let is_connector = |pin: &PinId| is_usb_connector(cx.classes().get(b.pin(*pin).part));
    let named = [p, q]
        .iter()
        .filter(|pin| !is_connector(pin))
        .all(|pin| usb_data(&b.pin(*pin).name).is_some());
    let two_pins = cx
        .conduction()
        .parts(path)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .all(|part| b.part(part).pins.len() == 2);
    [p, q].iter().any(is_connector) && named && two_pins
}

inventory::submit!(Registered(&Hs10));

#[cfg(test)]
mod tests {
    #[test]
    fn pairs_crossed() {
        // The MCU U1 and the hub U2 on the board, the hub and J1 behind the switch U3, and one lane between U4 and
        // the HDMI connector J2. Right: the other HDMI lanes, the hub at J3, and a crossed PCIe pair, which inverts
        let found = crate::testing::fingerprints(&super::Hs10, "hs-10_pair_polarity");
        assert_eq!(
            found,
            [
                "HS-10:part J1|part U2|pin J1.2|pin J1.3|pin U2.3|pin U2.4",
                "HS-10:part J2|part U4|pin J2.10|pin J2.12|pin U4.1|pin U4.2",
                "HS-10:part U1|part U2|pin U1.32|pin U1.33|pin U2.1|pin U2.2",
            ],
            "{found:?}"
        );
    }
}
