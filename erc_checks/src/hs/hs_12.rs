//! `HS-12` PCIe, USB 3 and SATA: a transmitter wired to the other side's transmitter

use super::pair_links::{MAX_HOPS, end_net, is_endpoint, is_usb_connector, line_paths};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::connector::{TypeCPin, is_plug, type_c_pin};
use erc_analysis::graph::net_pins;
use erc_model::class::ConnectorKind;
use erc_model::{PartClass, PartId, PinId};
use std::collections::BTreeMap;

pub struct Hs12;

static META: CheckMeta = CheckMeta {
    id: "HS-12",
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
pub(super) enum Bus {
    Pcie,
    Usb3,
    Sata,
}

impl Bus {
    pub(super) fn name(self) -> &'static str {
        match self {
            Bus::Pcie => "PCIe",
            Bus::Usb3 => "USB 3",
            Bus::Sata => "SATA",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Direction {
    Tx,
    Rx,
}

/// How the far end of a link names its pins
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Naming {
    /// An IC, from its own side: TX goes to RX
    Ic,
    /// A receptacle, from the side of the board it is on: TX goes to TX
    Receptacle,
    /// A plug, like the receptacle it goes into: TX goes to RX
    Plug,
}

impl Naming {
    fn crosses(self) -> bool {
        self != Naming::Receptacle
    }

    fn rule(self) -> &'static str {
        match self {
            Naming::Ic => "between two ICs TX goes to RX",
            Naming::Receptacle => {
                "a receptacle's contacts are named from the board's side, so TX goes to TX"
            }
            Naming::Plug => {
                "a plug's contacts are named like those of the receptacle it goes into, so TX goes to RX"
            }
        }
    }
}

/// Two parts and the kind of lane between them
type Link = (PartId, PartId, Bus, Naming);

impl Check for Hs12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lane pins of the ICs by their names, followed through capacitors, resistors, chokes and switches to a
    /// lane pin of another IC or a USB connector's contact. A finding needs both lines of a pair. PCIe, M.2 and SATA
    /// connectors are not judged: makers name their pins from either side.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let max_hops = cx.param(&META, "max_hops") as usize;
        let mut wrong: BTreeMap<Link, Vec<(PinId, PinId)>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            if !names_own_lanes(cx, part) {
                continue;
            }
            for &pin in &b.part(part).pins {
                let (Some((bus, direction)), Some(net)) =
                    (lane(&b.pin(pin).name), end_net(cx, pin))
                else {
                    continue;
                };
                for path in line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops) {
                    for far in net_pins(b, path.end) {
                        let Some((naming, _, far_direction)) =
                            far_lane(cx, far).filter(|(_, far_bus, _)| *far_bus == bus)
                        else {
                            continue;
                        };
                        let to = b.pin(far).part;
                        // Two ICs are met from both sides
                        let met = to == part || (naming == Naming::Ic && to < part);
                        if !met && (direction == far_direction) == naming.crosses() {
                            wrong
                                .entry((part, to, bus, naming))
                                .or_default()
                                .push((pin, far));
                        }
                    }
                }
            }
        }
        wrong
            .into_iter()
            .filter(|(_, lines)| lines.len() >= 2)
            .map(|(link, lines)| finding(cx, link, &lines))
            .collect()
    }
}

fn finding(
    cx: &Ctx,
    (part, to, bus, naming): (PartId, PartId, Bus, Naming),
    lines: &[(PinId, PinId)],
) -> Finding {
    let b = cx.board();
    let what: Vec<String> = lines
        .iter()
        .map(|(p, q)| format!("{} on {}", shown(b, *p), shown(b, *q)))
        .collect();
    let fix = if naming.crosses() {
        "exchange the TX and RX pairs at one end, and keep the AC coupling capacitors on the transmitter's side"
    } else {
        "wire TX to TX and RX to RX, and keep the AC coupling capacitors in the TX lines"
    };
    cx.finding(&META)
        .parts([part, to])
        .nets(lines.iter().filter_map(|(p, _)| b.pin(*p).net))
        .related_pins(lines.iter().flat_map(|(p, q)| [*p, *q]))
        .message(format!(
            "{} TX and RX exchanged between {} and {}: {}; {}",
            bus.name(),
            b.part(part).designator,
            b.part(to).designator,
            and_list(&what),
            naming.rule()
        ))
        .fix(fix)
        .build()
}

/// A part's symbol name, description and keywords, in lower case
pub(super) fn symbol_text(cx: &Ctx, part: PartId) -> String {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    format!(
        "{} {} {}",
        p.lib_id,
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str())
    )
    .to_lowercase()
}

/// Whether a part names its lanes from its own side: an IC that is no switch, multiplexer or repeater, whose pins
/// are often named for the part they connect to
pub(super) fn names_own_lanes(cx: &Ctx, part: PartId) -> bool {
    let text = symbol_text(cx, part);
    let passes = [
        "mux",
        "multiplexer",
        "switch",
        "driver",
        "retimer",
        "repeater",
        "crosspoint",
        "protection",
    ];
    is_endpoint(cx.classes().get(part)) && !passes.iter().any(|w| text.contains(w))
}

/// The lane at the far end of a line: an IC's pin or a USB connector's contact
pub(super) fn far_lane(cx: &Ctx, pin: PinId) -> Option<(Naming, Bus, Direction)> {
    let b = cx.board();
    let p = b.pin(pin);
    let class = cx.classes().get(p.part);
    if !cx.fitted(p.part) {
        return None;
    }
    if !is_usb_connector(class) {
        let (bus, direction) = lane(&p.name)?;
        let judged = names_own_lanes(cx, p.part) && end_net(cx, pin).is_some();
        return judged.then_some((Naming::Ic, bus, direction));
    }
    let naming = if is_plug(b, p.part) {
        Naming::Plug
    } else {
        Naming::Receptacle
    };
    let type_c = class
        == PartClass::Connector {
            kind: Some(ConnectorKind::UsbC),
        };
    let direction = if type_c && type_c_pin(p) == Some(TypeCPin::SuperSpeed) {
        // A2, A3, B2, B3 send; A10, A11, B10, B11 receive
        match p.number.get(1..)? {
            "2" | "3" => Direction::Tx,
            _ => Direction::Rx,
        }
    } else if type_c {
        direction_word(&p.name.to_uppercase())?
    } else {
        lane(&p.name).filter(|(bus, _)| *bus == Bus::Usb3)?.1
    };
    Some((naming, Bus::Usb3, direction))
}

/// The bus and direction of a lane pin by its name: `SSTXP`, `USB3_RX_N`, `PETP0`, `PCIE_TX1_N`, `SATA_RXP`
pub(super) fn lane(name: &str) -> Option<(Bus, Direction)> {
    let upper = name.to_uppercase();
    upper.split('/').find_map(|function| {
        let words: Vec<&str> = function
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        for word in &words {
            // The PCIe specification's own names, transmit and receive
            match word.trim_end_matches(|c: char| c.is_ascii_digit()) {
                "PETP" | "PETN" => return Some((Bus::Pcie, Direction::Tx)),
                "PERP" | "PERN" => return Some((Bus::Pcie, Direction::Rx)),
                _ => {}
            }
            if let Some(direction) = word.strip_prefix("SS").and_then(direction_word) {
                return Some((Bus::Usb3, direction));
            }
        }
        let bus = words.iter().find_map(|w| match *w {
            "SS" => Some(Bus::Usb3),
            w if w.starts_with("USB3") => Some(Bus::Usb3),
            w if w.starts_with("PCIE") => Some(Bus::Pcie),
            w if w.starts_with("SATA") => Some(Bus::Sata),
            _ => None,
        })?;
        Some((bus, words.iter().find_map(|w| direction_word(w))?))
    })
}

/// `TX`, `TXP`, `TX1N`, `TXDP2`, `RX1+`: a direction word with lane numbers and the half of the pair behind it
fn direction_word(word: &str) -> Option<Direction> {
    let (direction, rest) = word
        .strip_prefix("TX")
        .map(|rest| (Direction::Tx, rest))
        .or_else(|| word.strip_prefix("RX").map(|rest| (Direction::Rx, rest)))?;
    rest.chars()
        .all(|c| c.is_ascii_digit() || matches!(c, 'D' | 'P' | 'N' | 'M' | '+' | '-'))
        .then_some(direction)
}

inventory::submit!(Registered(&Hs12));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_by_name() {
        for (name, lane_of) in [
            ("SSTXP", Some((Bus::Usb3, Direction::Tx))),
            ("StdA_SSRX-", Some((Bus::Usb3, Direction::Rx))),
            ("USB3_RX_N", Some((Bus::Usb3, Direction::Rx))),
            ("PETP0", Some((Bus::Pcie, Direction::Tx))),
            ("PCIE_RX1_P", Some((Bus::Pcie, Direction::Rx))),
            ("SATA_TXN", Some((Bus::Sata, Direction::Tx))),
            ("TXD", None),
            ("PCIE_REFCLK_P", None),
            ("ETH_TX_P", None),
        ] {
            assert_eq!(lane(name), lane_of, "{name}");
        }
    }

    #[test]
    fn lanes_not_crossed() {
        // U1 to U2 straight, U3 crossed at the receptacle J1, U5 straight at the plug J3. Right: U1 to U6 crossed,
        // U4 straight at the receptacle J2, U7 crossed at the plug J4
        let found = crate::testing::fingerprints(&Hs12, "hs-12_lane_directions");
        assert_eq!(
            found,
            [
                "HS-12:net /PCIE_A_N|net /PCIE_A_P|net /PCIE_B_N|net /PCIE_B_P|part U1|part U2",
                "HS-12:net /U3_SSRX_N|net /U3_SSRX_P|net /U3_SSTX_N|net /U3_SSTX_P|part J1|part U3",
                "HS-12:net /U5_SSRX_N|net /U5_SSRX_P|net /U5_SSTX_N|net /U5_SSTX_P|part J3|part U5",
            ],
            "{found:?}"
        );
    }
}
