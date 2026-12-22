//! `HS-1` PCIe, USB 3 and DisplayPort lanes: AC coupling capacitors missing, on the wrong side or twice

use super::hs_12::{Bus, Direction, far_lane, lane, names_own_lanes, symbol_text};
use super::pair_links::{MAX_HOPS, end_net, is_usb_connector, line_paths};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode, Path};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_high_speed_lane;
use erc_model::{EcadPinType, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs1;

static META: CheckMeta = CheckMeta {
    id: "HS-1",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    /// A transmitter's line without a capacitor
    Missing,
    /// A transmitter's line with several in series
    Doubled,
    /// A capacitor between a receiver and a connector, whose other side has its own
    Receiver,
}

/// The part whose pins are judged, the part at the far end, the bus and what is wrong
type Link = (PartId, PartId, &'static str, Fault);

/// A line of a link: the pin at its far end and the capacitors on the way
struct Lane {
    far: PinId,
    caps: Vec<PartId>,
}

impl Check for Hs1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lane pins of the ICs by their names, followed through capacitors, resistors, chokes and switches to
    /// another IC's lane pin, a USB connector, or a connector whose contacts are named for PCIe or DisplayPort.
    /// A finding needs two lines of a link.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let max_hops = cx.param(&META, "max_hops") as usize;
        let mut wrong: BTreeMap<Link, BTreeMap<PinId, Lane>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            if !names_own_lanes(cx, part) {
                continue;
            }
            for &pin in &b.part(part).pins {
                let (Some((bus, direction)), Some(net)) = (own_lane(cx, pin), end_net(cx, pin))
                else {
                    continue;
                };
                for path in line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops) {
                    let caps = capacitors(cx, &path);
                    for far in net_pins(b, path.end) {
                        let to = b.pin(far).part;
                        if to == part || !cx.fitted(to) {
                            continue;
                        }
                        let Some(fault) = fault(cx, (pin, bus, direction), far, caps.len()) else {
                            continue;
                        };
                        let caps = caps.clone();
                        wrong
                            .entry((part, to, bus, fault))
                            .or_default()
                            .entry(pin)
                            .or_insert(Lane { far, caps });
                    }
                }
            }
        }
        wrong
            .into_iter()
            .filter(|(_, lanes)| lanes.len() >= 2)
            .map(|(link, lanes)| finding(cx, link, &lanes))
            .collect()
    }
}

/// The bus and direction of an IC's lane pin; a DisplayPort lane only when the symbol types it as an output
fn own_lane(cx: &Ctx, pin: PinId) -> Option<(&'static str, Direction)> {
    let p = cx.board().pin(pin);
    match lane(&p.name) {
        Some((Bus::Pcie, direction)) => return Some(("PCIe", direction)),
        Some((Bus::Usb3, direction)) => return Some(("USB 3", direction)),
        Some((Bus::Sata, _)) => return None,
        None => {}
    }
    let output = matches!(p.etype.get(), Some(EcadPinType::Output));
    (output && is_main_link(&p.name) && is_high_speed_lane(&p.name))
        .then_some(("DisplayPort", Direction::Tx))
}

/// Whether a pin name has a word of DisplayPort's main link: `ML0`, `ML_LANE0`
fn is_main_link(name: &str) -> bool {
    name.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| word.starts_with("ML"))
}

/// The capacitors on a path
fn capacitors(cx: &Ctx, path: &Path) -> Vec<PartId> {
    let edges = &cx.conduction().edges;
    path.edges
        .iter()
        .map(|i| &edges[*i])
        .filter(|e| matches!(e.element, Element::Capacitor(_)))
        .map(|e| e.part)
        .collect()
}

/// Whether a part is a chip, which has no coupling capacitors inside; a module may
fn is_chip(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part).is_ic() && !symbol_text(cx, part).contains("module")
}

/// What is wrong with a line from an IC's lane pin to `far` over so many capacitors
fn fault(
    cx: &Ctx,
    (pin, bus, direction): (PinId, &str, Direction),
    far: PinId,
    caps: usize,
) -> Option<Fault> {
    let b = cx.board();
    let (own, to) = (b.pin(pin).part, b.pin(far).part);
    let name = &b.pin(far).name;
    let connector = cx.classes().get(to).is_connector();
    let ends_there = if !connector {
        // Two ICs, seen from the transmitter
        let received =
            lane(name).is_some_and(|(far_bus, d)| far_bus.name() == bus && d == Direction::Rx);
        received && names_own_lanes(cx, to) && end_net(cx, far).is_some()
    } else if bus == "PCIe" {
        matches!(lane(name), Some((Bus::Pcie, _)))
    } else if bus == "USB 3" {
        is_usb_connector(cx.classes().get(to)) && far_lane(cx, far).is_some()
    } else {
        let text = symbol_text(cx, to);
        is_main_link(name) && (text.contains("displayport") || text.contains("display port"))
    };
    if !ends_there {
        return None;
    }
    if direction == Direction::Rx {
        return (connector && bus == "PCIe" && caps > 0).then_some(Fault::Receiver);
    }
    match caps {
        0 if is_chip(cx, own) && (connector || is_chip(cx, to)) => Some(Fault::Missing),
        0 | 1 => None,
        _ => Some(Fault::Doubled),
    }
}

fn finding(cx: &Ctx, (part, to, bus, fault): Link, lanes: &BTreeMap<PinId, Lane>) -> Finding {
    let b = cx.board();
    let ways: Vec<String> = lanes
        .iter()
        .map(|(pin, l)| format!("{} to {}", shown(b, *pin), shown(b, l.far)))
        .collect();
    let caps: BTreeSet<PartId> = lanes.values().flat_map(|l| l.caps.clone()).collect();
    let cap_names = designators(cx, caps.iter().copied());
    let (own, far) = (&b.part(part).designator, &b.part(to).designator);
    let ways = and_list(&ways);
    let (message, fix) = match fault {
        Fault::Missing => (
            format!("{bus} lines that {own} sends to {far} have no AC coupling capacitors: {ways}"),
            format!("one capacitor in each line that {own} sends, both of a pair side by side"),
        ),
        Fault::Doubled => (
            format!(
                "{bus} lines that {own} sends to {far} have several AC coupling capacitors in series ({cap_names}): {ways}"
            ),
            "keep one capacitor in each line".to_owned(),
        ),
        Fault::Receiver => (
            format!(
                "{bus} lines that {own} receives from {far} have AC coupling capacitors ({cap_names}): {ways}; the transmitter behind the connector has its own"
            ),
            format!("connect the receive lines of {own} to {far} without capacitors"),
        ),
    };
    cx.finding(&META)
        .parts([part, to])
        .nets(lanes.keys().filter_map(|p| b.pin(*p).net))
        .related_parts(caps)
        .related_pins(lanes.iter().flat_map(|(pin, l)| [*pin, l.far]))
        .message(message)
        .fix(fix)
        .build()
}

inventory::submit!(Registered(&Hs1));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_link_names() {
        assert!(is_main_link("DP_ML0_P") && is_main_link("ML_Lane0+"));
        assert!(!is_main_link("HTML") && !is_main_link("DP_AUX_P"));
    }

    #[test]
    fn coupling_capacitors() {
        // U2 sends to U1 without capacitors, U3 to the slot J1 without and receives with them, U5 to U6 over two,
        // U7 to the USB receptacle J3 and U9 to the DisplayPort connector J5 without. Right: U4 at J2, U8 at J4,
        // U10 at J6, and the module U11, which may have them inside
        let found = crate::testing::fingerprints(&Hs1, "hs-1_coupling_capacitors");
        assert_eq!(
            found,
            [
                "HS-1:net /A_BACK_N|net /A_BACK_P|part U1|part U2",
                "HS-1:net /B_RX_N|net /B_RX_P|part J1|part U3",
                "HS-1:net /B_TX_N|net /B_TX_P|part J1|part U3",
                "HS-1:net /D_TX_N|net /D_TX_P|part U5|part U6",
                "HS-1:net /E_TX_N|net /E_TX_P|part J3|part U7",
                "HS-1:net /G_ML_N|net /G_ML_P|part J5|part U9",
            ],
            "{found:?}"
        );
    }
}
