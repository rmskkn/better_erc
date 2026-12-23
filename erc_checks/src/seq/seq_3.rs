//! `SEQ-3` SD card insertion inrush: no switch or resistor in the card's supply, or no capacitor behind it

use crate::mem::{card_parts, line_nets, sd_pins_of};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_parts;
use erc_analysis::power_tree::ConverterKind;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Seq3;

static META: CheckMeta = CheckMeta {
    id: "SEQ-3",
    category: "SEQ",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["SEQ-6"],
    params: &[Param {
        name: "max_series",
        default: MAX_FEED_OHMS,
        unit: "ohm",
        doc: "the largest resistor taken to feed the card's supply rather than to pull it",
        choices: &[],
    }],
};

impl Check for Seq3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The card sockets whose supply pin is on the rail of an MCU or another IC with nothing between that limits
    /// the current, and those behind a switch or resistor with no capacitor on the card's side
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        card_parts(cx)
            .into_iter()
            .filter(|part| cx.classes().get(*part).is_connector())
            .filter_map(|part| {
                let supply = Supply::of(cx, part)?;
                if supply.limiters.is_empty() {
                    supply.shared(cx)
                } else {
                    supply.bare(cx)
                }
            })
            .collect()
    }
}

/// The supply of a card socket
struct Supply {
    socket: PartId,
    pin: PinId,
    net: NetId,
    /// The nets joined to the pin through parts that limit no inrush
    nets: BTreeSet<NetId>,
    /// The load switches, transistors and resistors that feed those nets
    limiters: BTreeSet<PartId>,
}

/// The least resistance taken to limit an inrush: a shunt of milliohms lets more through than the rail can give
const LIMITS_FROM_OHMS: f64 = 1.0;

/// Whether a link lets an inrush through: copper, a resistor below [`LIMITS_FROM_OHMS`], a ferrite, a fuse
fn hard(l: &Link) -> bool {
    l.transparent()
        || match l.kind {
            LinkKind::Ferrite | LinkKind::Fuse => true,
            LinkKind::Resistor => l.ohms.is_some_and(|ohms| ohms < LIMITS_FROM_OHMS),
            _ => false,
        }
}

fn is_supply_name(name: &str) -> bool {
    let name = name.to_uppercase();
    matches!(name.as_str(), "VDD" | "VDD1" | "VCC")
}

impl Supply {
    fn of(cx: &Ctx, socket: PartId) -> Option<Supply> {
        let b = cx.board();
        let feeds = cx.feeds();
        let (pin, net) = b
            .part(socket)
            .pins
            .iter()
            .filter(|pin| is_supply_name(&b.pin(**pin).name))
            .find_map(|pin| Some((*pin, connected(cx, *pin)?)))
            .filter(|(_, net)| !cx.power().is_ground(*net))?;
        let nets: BTreeSet<NetId> = feeds.region([net], &hard).into_keys().collect();
        let switches = nets
            .iter()
            .flat_map(|net| feeds.sources_on(*net))
            .filter(|source| source.kind == SourceKind::LoadSwitch)
            .map(|source| source.part);
        let mut limiters: BTreeSet<PartId> = switches.collect();
        // On a rail with a regulator of its own such a link feeds something else
        if limiters.is_empty() && !made_here(cx, &nets) {
            let ohms_max = cx.param(&META, "max_series");
            let from_outside = from_outside(cx, socket, &nets);
            limiters = nets
                .iter()
                .flat_map(|net| feeds.links_at(*net))
                .filter(|link| match link.kind {
                    LinkKind::Transistor => !feeds_away(cx, link.part, &nets),
                    LinkKind::Resistor => {
                        !from_outside
                            && link.ohms.is_some_and(|r| r <= ohms_max)
                            && [link.a, link.b]
                                .iter()
                                .all(|net| nets.contains(net) || cx.power().is_rail(*net))
                    }
                    _ => false,
                })
                .map(|link| link.part)
                .collect();
        }
        Some(Supply {
            socket,
            pin,
            net,
            nets,
            limiters,
        })
    }

    /// The supply is that of other ICs: their voltage dips when a card is inserted
    fn shared(&self, cx: &Ctx) -> Option<Finding> {
        let b = cx.board();
        let loads: BTreeSet<PartId> = self
            .nets
            .iter()
            .filter_map(|net| cx.power_tree().loads.get(net))
            .flatten()
            .map(|pin| b.pin(*pin).part)
            .collect();
        let mut others: BTreeSet<PartId> = loads
            .iter()
            .copied()
            .filter(|part| cx.classes().get(*part).is_programmable())
            .collect();
        if others.is_empty() {
            let on_card = self.signal_parts(cx);
            others = loads
                .into_iter()
                .filter(|part| !on_card.contains(part) && !converts(cx, *part))
                .collect();
        }
        if others.is_empty() {
            return None;
        }
        let who = designators(cx, others.iter().copied());
        Some(
            cx.finding(&META)
                .part(self.socket)
                .net(self.net)
                .related_pins([self.pin])
                .related_parts(others)
                .message(format!(
                    "{} is on {} with {who} and nothing limits the current: an inserted card charges its capacitors from the rail, which dips",
                    pin_list(cx, &[self.pin]),
                    b.net(self.net).name
                ))
                .fix("a load switch with a slow turn-on that a GPIO controls, or a series resistor of a few ohms, with the card's capacitors behind it")
                .build(),
        )
    }

    /// No capacitor on the card's side of the switch or resistor
    fn bare(&self, cx: &Ctx) -> Option<Finding> {
        let has_capacitor = self.nets.iter().any(|net| {
            cx.conduction().edges_at(*net).any(|edge| {
                matches!(edge.element, Element::Capacitor(_))
                    && cx.power().is_ground(edge.far(*net))
            })
        });
        if has_capacitor {
            return None;
        }
        let who = designators(cx, self.limiters.iter().copied());
        Some(
            cx.finding(&META)
                .part(self.socket)
                .net(self.net)
                .related_pins([self.pin])
                .related_parts(self.limiters.iter().copied())
                .message(format!(
                    "{} is fed through {who}, and no capacitor is on {}: the card has no decoupling on its side",
                    pin_list(cx, &[self.pin]),
                    cx.board().net(self.net).name
                ))
                .fix("the card's decoupling capacitors at the socket, behind the switch or resistor")
                .build(),
        )
    }

    /// The parts on the card's signal lines: a level translator or an ESD array shares the card's supply on purpose
    fn signal_parts(&self, cx: &Ctx) -> BTreeSet<PartId> {
        let nets: Vec<NetId> = sd_pins_of(cx, self.socket, &|_| true)
            .into_iter()
            .filter_map(|pin| connected(cx, pin))
            .filter(|net| !cx.power().is_power_net(*net))
            .flat_map(|net| line_nets(cx, net))
            .collect();
        net_parts(cx.board(), &nets)
    }
}

/// Whether a regulator, a battery or a part with a power output makes one of the nets
fn made_here(cx: &Ctx, nets: &BTreeSet<NetId>) -> bool {
    let made = cx.power_tree().converters.iter().any(|c| {
        c.kind != ConverterKind::LoadSwitch && c.output.is_some_and(|out| nets.contains(&out))
    });
    made || nets
        .iter()
        .flat_map(|net| cx.feeds().sources_on(*net))
        .any(|source| {
            matches!(
                source.kind,
                SourceKind::Regulator | SourceKind::PowerOut | SourceKind::Battery
            )
        })
}

/// Whether power comes onto a rail through another connector: a resistor on it then leads to another load
fn from_outside(cx: &Ctx, socket: PartId, nets: &BTreeSet<NetId>) -> bool {
    nets.iter()
        .filter(|net| cx.power().is_rail(**net))
        .flat_map(|net| cx.feeds().sources_on(*net))
        .any(|source| source.kind == SourceKind::Connector && source.part != socket)
}

/// Whether a transistor only takes power from the nets, for another load
fn feeds_away(cx: &Ctx, part: PartId, nets: &BTreeSet<NetId>) -> bool {
    let feeds = &cx.power_states().feeds;
    let mut own = feeds.iter().filter(|feed| feed.part == part).peekable();
    own.peek().is_some() && own.all(|feed| !nets.contains(&feed.to))
}

/// Whether a part makes one rail from another
fn converts(cx: &Ctx, part: PartId) -> bool {
    cx.power_tree().of_part(part).next().is_some()
}

inventory::submit!(Registered(&Seq3));

#[cfg(test)]
mod tests {
    #[test]
    fn card_supplies() {
        // J1 on the MCU's +3V3, J2 behind a ferrite on it, J3 behind Q1 with the capacitor on the input side,
        // J21 on a rail from J20 whose Q21 and R23 lead to other loads, J22 behind a shunt of 10 mΩ.
        // Right: J4 behind Q2 and J5 behind 2.2 Ω, each with its capacitor at the socket
        let found = crate::testing::fingerprints(&super::Seq3, "seq-3_card_supply");
        assert_eq!(
            found,
            [
                "SEQ-3:net +3V0|part J21",
                "SEQ-3:net +3V3|part J1",
                "SEQ-3:net /VDD_SD22|part J22",
                "SEQ-3:net /VDD_SD2|part J2",
                "SEQ-3:net /VDD_SD3|part J3",
            ],
            "{found:?}"
        );
    }
}
