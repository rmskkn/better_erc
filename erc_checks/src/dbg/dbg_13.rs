//! `DBG-13` No early power-fail signal on a board that writes storage (SD, eMMC, flash)

use super::power_paths::{carries, supply};
use crate::mem::{card_parts, line_nets, sd_pins_of};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::SdPin;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The most parts between a watched rail and the pin that watches it: a divider's top, a series resistor, a diode
const WATCH_PARTS_MAX: usize = 3;

pub struct Dbg13;

static META: CheckMeta = CheckMeta {
    id: "DBG-13",
    category: "DBG",
    severity: Severity::Suggestion,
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
    overlaps: &[],
    params: &[],
};

/// The supply of the controllers that write the storage
struct Supply {
    /// The rails they run from
    own: BTreeSet<NetId>,
    /// The inputs of the regulators that make those
    inputs: BTreeSet<NetId>,
    /// `own` with every rail made from it: none of them falls before it
    behind: BTreeSet<NetId>,
}

impl Check for Dbg13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A board where a controller writes an SD card or eMMC and runs from a regulator, and no controller pin,
    /// comparator, supervisor or flag watches a rail in front of that regulator. One finding for the board; none with
    /// a battery on the supply.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut cards = BTreeSet::new();
        let mut hosts = BTreeSet::new();
        for card in card_parts(cx) {
            let found = hosts_of(cx, card);
            if !found.is_empty() {
                cards.insert(card);
                hosts.extend(found);
            }
        }
        let Some(rails) = supply_of(cx, &hosts) else {
            return Vec::new();
        };
        if on_battery(cx, &rails) || watched(cx, &hosts, &rails) {
            return Vec::new();
        }
        let names: Vec<&str> = rails
            .inputs
            .iter()
            .map(|n| b.net(*n).name.as_str())
            .collect();
        vec![
            cx.finding(&META)
                .parts(cards.iter().copied())
                .related_parts(hosts.iter().copied())
                .related_nets(rails.inputs.iter().copied())
                .message(format!(
                    "{} writes {} and nothing tells it that {} fails: a write under way is cut when its own supply drops",
                    designators(cx, hosts.iter().copied()),
                    designators(cx, cards.iter().copied()),
                    and_list(&names)
                ))
                .fix("a divider from the input to a comparator or ADC pin of the controller, or a supervisor on the input with its output on an interrupt pin, and enough capacitance behind it to finish a block")
                .build(),
        ]
    }
}

/// The controllers on the command line of a card or eMMC
fn hosts_of(cx: &Ctx, card: PartId) -> BTreeSet<PartId> {
    let b = cx.board();
    sd_pins_of(cx, card, &|f| f.contains(&SdPin::Cmd))
        .into_iter()
        .filter_map(|p| connected(cx, p))
        .flat_map(|n| line_nets(cx, n))
        .flat_map(|n| net_pins(b, n))
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_programmable())
        .collect()
}

/// `None` when no regulator on the board makes the supply: what is in front of it is not known
fn supply_of(cx: &Ctx, hosts: &BTreeSet<PartId>) -> Option<Supply> {
    let b = cx.board();
    let converters = &cx.power_tree().converters;
    let pins = hosts
        .iter()
        .flat_map(|h| cx.pins().of_part(cx.view(), *h, |u| u == PinUse::Supply))
        .filter_map(|p| b.pin(p).net)
        .filter(|n| cx.power().is_rail(*n));
    let own = supply(cx, pins);
    let inputs: BTreeSet<NetId> = converters
        .iter()
        .filter(|c| c.output.is_some_and(|o| own.contains(&o)))
        .filter_map(|c| c.power_input)
        .filter(|n| !own.contains(n))
        .collect();
    if inputs.is_empty() {
        return None;
    }
    let mut behind = own.clone();
    loop {
        let made: Vec<NetId> = converters
            .iter()
            .filter(|c| c.power_input.is_some_and(|i| behind.contains(&i)))
            .filter_map(|c| c.output)
            .filter(|o| !behind.contains(o) && !inputs.contains(o))
            .collect();
        if made.is_empty() {
            break;
        }
        behind.extend(supply(cx, made));
    }
    Some(Supply {
        own,
        inputs,
        behind,
    })
}

/// Whether a battery is on the supply, in front of the regulators or behind them: its rail falls slowly
fn on_battery(cx: &Ctx, rails: &Supply) -> bool {
    let pass = |l: &Link| {
        carries(l)
            || matches!(
                l.kind,
                LinkKind::Diode | LinkKind::Transistor | LinkKind::Switch
            )
    };
    let mut nets = rails.own.clone();
    let mut seen = BTreeSet::new();
    while nets.iter().any(|n| !seen.contains(n)) {
        seen.extend(nets.iter().copied());
        let region: BTreeSet<NetId> = cx.feeds().region(nets, &pass).into_keys().collect();
        let battery = region.iter().any(|n| {
            cx.feeds()
                .sources_on(*n)
                .iter()
                .any(|s| s.kind == SourceKind::Battery)
        });
        if battery {
            return true;
        }
        nets = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| c.output.is_some_and(|o| region.contains(&o)))
            .filter_map(|c| c.power_input)
            .collect();
    }
    false
}

/// Whether anything may tell the controllers that a rail other than their own fails
fn watched(cx: &Ctx, hosts: &BTreeSet<PartId>, rails: &Supply) -> bool {
    let limits = Limits {
        parts_max: WATCH_PARTS_MAX,
        stop_at_power: true,
    };
    let others = cx
        .power()
        .rails
        .keys()
        .filter(|n| !rails.behind.contains(n));
    others.copied().any(|rail| {
        cx.conduction()
            .reach(cx.power(), rail, Mode::Dc, limits)
            .into_iter()
            .map(|path| path.end)
            .filter(|n| !cx.power().is_power_net(*n))
            .chain([rail])
            .any(|net| watches(cx, net))
    }) || flagged(cx, hosts, rails)
}

/// Whether a part reads the level of a net a rail leads to: a GPIO or comparator on it, another IC on a divider, or
/// a low-side transistor with nothing else on its gate. A resistor to the rail alone is the pull-up of a signal when a
/// connector, a switch or a second active part is on the net.
fn watches(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let divided = cx
        .conduction()
        .edges_at(net)
        .any(|e| cx.classes().get(e.part).is_resistor() && cx.power().is_ground(e.far(net)));
    let mut gates = 0;
    let mut active = 0;
    let mut readers = 0;
    let mut outside = false;
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        let what = cx.pins().what(pin);
        if !cx.fitted(part) || matches!(what, Some(PinUse::Supply | PinUse::Ground)) {
            continue;
        }
        if class.is_transistor() {
            active += 1;
            gates += usize::from(low_side(cx, pin));
            continue;
        }
        if !class.is_ic() && class != PartClass::Unknown {
            outside |= class.is_connector() || matches!(class, PartClass::Switch { .. });
            continue;
        }
        active += 1;
        let makes_supply = class.is_regulator() || class == PartClass::LoadSwitch;
        let reads = class.is_programmable()
            || matches!(class, PartClass::Comparator | PartClass::Opamp)
            || (divided && !makes_supply);
        readers += usize::from(reads);
    }
    let senses = divided || cx.power().is_rail(net) || (active == 1 && !outside);
    (readers > 0 && senses) || (gates == 1 && active == 1)
}

/// Whether a pin is the gate or base of a transistor with its source or emitter on a ground
fn low_side(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    cx.pins()
        .transistors(cx.view(), b.pin(pin).part)
        .iter()
        .filter(|t| t.control == pin)
        .flat_map(|t| &t.source)
        .any(|p| b.pin(*p).net.is_some_and(|n| cx.power().is_ground(n)))
}

/// Whether a flag of a part on another rail reaches a controller: a power-good, interrupt or reset output of a
/// supervisor, power path or upstream converter
fn flagged(cx: &Ctx, hosts: &BTreeSet<PartId>, rails: &Supply) -> bool {
    let b = cx.board();
    let late: BTreeSet<PartId> = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| c.output.is_some_and(|o| rails.behind.contains(&o)))
        .map(|c| c.part)
        .collect();
    let in_front = |part: PartId| {
        b.part(part).pins.iter().any(|p| {
            b.pin(*p)
                .net
                .is_some_and(|n| cx.power().is_rail(n) && !rails.behind.contains(&n))
        })
    };
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p).is_ic() && !hosts.contains(p) && !late.contains(p))
        .filter(|p| in_front(*p))
        .flat_map(|p| {
            cx.pins().of_part(cx.view(), p, |u| {
                matches!(
                    u,
                    PinUse::PowerGood | PinUse::Interrupt | PinUse::Reset { .. }
                )
            })
        })
        .filter(|p| cx.pins().drive(*p) != Some(Drive::Input))
        .filter_map(|p| connected(cx, p))
        .any(|net| reaches(cx, net, hosts))
}

/// Whether a signal on `net` reaches a pin of one of `hosts`
fn reaches(cx: &Ctx, net: NetId, hosts: &BTreeSet<PartId>) -> bool {
    let b = cx.board();
    let on_host = |n: NetId| net_pins(b, n).any(|p: PinId| hosts.contains(&b.pin(p).part));
    !cx.power().is_power_net(net)
        && cx
            .conduction()
            .reach(cx.power(), net, Mode::Logic, Limits::default())
            .into_iter()
            .map(|path| path.end)
            .filter(|n| !cx.power().is_power_net(*n))
            .chain([net])
            .any(on_host)
}

inventory::submit!(Registered(&Dbg13));

#[cfg(test)]
mod tests {
    #[test]
    fn card_without_warning() {
        // The fan's speed line has its pull-up on the input: U20 reads the fan there, not the input
        let found = crate::testing::fingerprints(&super::Dbg13, "dbg-13_card_without_warning");
        assert_eq!(found, ["DBG-13:part J2"], "{found:?}");
    }

    #[test]
    fn divider_on_the_input() {
        let found = crate::testing::fingerprints(&super::Dbg13, "dbg-13_watched_input");
        assert!(found.is_empty(), "{found:?}");
    }
}
