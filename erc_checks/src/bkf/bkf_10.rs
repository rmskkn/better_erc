//! `BKF-10` Translator whose own pull-ups feed a target that is off

use crate::io::io_levels::control;
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf10;

static META: CheckMeta = CheckMeta {
    id: "BKF-10",
    category: "BKF",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "supply_ohms_max",
        default: 10.0,
        unit: "ohm",
        doc: "the largest resistor between a rail and a connector contact that still makes it a supply contact",
        choices: &[],
    }],
};

/// Most series parts between a translator and the connector
const SERIES_MAX: usize = 2;

/// What turns the outputs of a part on without firmware
enum On {
    /// It has no output enable
    Always,
    /// Every enable, at its active level
    By(Vec<PinId>),
}

/// The lines of a translator on one rail that leave through one connector: the translator's pins, the connector's
#[derive(Default)]
struct Lines {
    pins: BTreeSet<PinId>,
    contacts: BTreeSet<PinId>,
}

impl Check for Bkf10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The translators whose part data gives their lines internal pull-ups and whose outputs are on by default: the
    /// lines on a rail of this board that go to a connector which carries no supply, so that what is plugged in has
    /// one of its own and may be off
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_translator() {
                continue;
            }
            let lines = lines(cx, part);
            if lines.is_empty() {
                continue;
            }
            let Some(on) = on_by_default(cx, part) else {
                continue;
            };
            for ((rail, connector), lines) in &lines {
                if !carries_supply(cx, *connector, &lines.contacts) {
                    out.push(finding(cx, part, *rail, *connector, lines, &on));
                }
            }
        }
        out
    }
}

/// The pulled-up lines of a translator by the rail they are pulled to and the connector they reach
fn lines(cx: &Ctx, part: PartId) -> BTreeMap<(NetId, PartId), Lines> {
    let b = cx.board();
    let mut out: BTreeMap<(NetId, PartId), Lines> = BTreeMap::new();
    for pin in &b.part(part).pins {
        let Some(model) = cx.pins().get(*pin) else {
            continue;
        };
        let pulled_up = model
            .pull
            .as_ref()
            .is_some_and(|p| p.value.side == PullSide::Up);
        let line = matches!(cx.pins().what(*pin), None | Some(PinUse::Data));
        let (Some(net), Some(supply)) = (b.pin(*pin).net, model.supply.as_ref()) else {
            continue;
        };
        if !pulled_up || !line || !cx.power().is_rail(supply.value) {
            continue;
        }
        for contact in reached(cx, net, Mode::Dc, SERIES_MAX)
            .into_iter()
            .flat_map(|n| net_pins(b, n))
        {
            let connector = b.pin(contact).part;
            if cx.fitted(connector) && cx.classes().get(connector).is_connector() {
                let lines = out.entry((supply.value, connector)).or_default();
                lines.pins.insert(*pin);
                lines.contacts.insert(contact);
            }
        }
    }
    out
}

/// What keeps the outputs of a part on from power-up; `None` when firmware or something unknown decides
fn on_by_default(cx: &Ctx, part: PartId) -> Option<On> {
    let b = cx.board();
    let enables: Vec<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |u| {
            u.is_enable() || matches!(u, PinUse::OutputEnable { .. })
        })
        .collect();
    if enables.is_empty() {
        return Some(On::Always);
    }
    let on = enables.iter().all(|pin| {
        let active = cx.pins().what(*pin).and_then(PinUse::runs_high);
        let level = b.pin(*pin).net.and_then(|net| level(cx, net, *pin));
        level.is_some() && level == active
    });
    on.then_some(On::By(enables))
}

/// The level of a net that a rail, a ground or a pull gives it (`true` for high)
fn level(cx: &Ctx, net: NetId, reader: PinId) -> Option<bool> {
    if cx.power().is_power_net(net) {
        return Some(cx.power().is_rail(net));
    }
    let control = control(cx, net, &[reader]);
    (!control.held && control.up != control.down).then_some(control.up)
}

/// Whether a contact of the connector other than `lines` is on a rail, or on a net that a rail feeds or that feeds
/// one: through a fuse, a ferrite, a jumper or a switch
pub(super) fn carries_supply(cx: &Ctx, connector: PartId, lines: &BTreeSet<PinId>) -> bool {
    let b = cx.board();
    let power = cx.power();
    let graph = cx.conduction();
    let ohms_max = cx.param(&META, "supply_ohms_max");
    let nets: BTreeSet<NetId> = b
        .part(connector)
        .pins
        .iter()
        .filter(|pin| !lines.contains(*pin))
        .filter_map(|pin| b.pin(*pin).net)
        .collect();
    nets.into_iter().any(|net| {
        power.is_rail(net)
            || !power.is_ground(net)
                && graph
                    .reach(power, net, Mode::Logic, Limits::default())
                    .iter()
                    .any(|path| {
                        let supplies = path.edges.iter().all(|i| match graph.edges[*i].element {
                            Element::Resistor(ohms) => ohms.is_some_and(|r| r <= ohms_max),
                            Element::Inductor
                            | Element::Ferrite
                            | Element::Short
                            | Element::Fuse
                            | Element::Switch
                            | Element::Transistor { .. } => true,
                            _ => false,
                        });
                        supplies && power.is_rail(path.end)
                    })
    })
}

fn finding(
    cx: &Ctx,
    part: PartId,
    rail: NetId,
    connector: PartId,
    lines: &Lines,
    on: &On,
) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = lines.pins.iter().copied().collect();
    let who = designators(cx, [part]);
    let (enabled, enables): (String, &[PinId]) = match on {
        On::Always => ("it has no output enable".into(), &[]),
        On::By(enables) => {
            let nets: BTreeSet<&str> = enables
                .iter()
                .filter_map(|p| b.pin(*p).net)
                .map(|n| b.net(n).name.as_str())
                .collect();
            let nets: Vec<&str> = nets.into_iter().collect();
            (
                format!(
                    "{} on {} turns its outputs on from power-up",
                    pin_list(cx, enables),
                    and_list(&nets)
                ),
                enables.as_slice(),
            )
        }
    };
    let mut f = cx
        .finding(&META)
        .parts([part, connector])
        .related_nets([rail])
        .related_pins(pins.iter().copied())
        .related_pins(enables.iter().copied())
        .related_nets(enables.iter().filter_map(|p| b.pin(*p).net))
        .message(format!(
            "{who} pulls {} up to {} inside, and {} takes them off the board without a supply: a device there that is off is fed through its signal pins ({enabled})",
            pin_list(cx, &pins),
            b.net(rail).name,
            designators(cx, [connector]),
        ));
    if let Some(pull) = pins
        .first()
        .and_then(|p| cx.pins().get(*p))
        .and_then(|p| p.pull.as_ref())
    {
        f = f.fact(
            format!("{who} pull-ups"),
            &pull.value.doc,
            pull.source.clone(),
        );
    }
    f.fact(
        format!("supply behind {}", b.part(connector).designator),
        "its own",
        Provenance::Assumed {
            rule: "a device on a connector without a supply contact has a supply of its own".into(),
        },
    )
    .input("rail", &b.net(rail).name)
    .fix("the output enable held off until the device behind the connector has its supply, or a translator without internal pull-ups whose pins stand a voltage without supply")
    .build()
}

inventory::submit!(Registered(&Bkf10));

#[cfg(test)]
mod tests {
    #[test]
    fn pull_ups_into_a_connector() {
        // U2 (output enable tied high) and U3 (pulled high) to connectors with signals and ground. Right: U4
        // (enable pulled low, a GPIO turns it on), U5 (its connector carries the rail of that side), U6 (the
        // connector's supply arrives through a ferrite), U7 (no internal pull-ups)
        let found = crate::testing::fingerprints(&super::Bkf10, "bkf-10_translator_pull_ups");
        assert_eq!(
            found,
            ["BKF-10:part J2|part U2", "BKF-10:part J3|part U3"],
            "{found:?}"
        );
    }
}
