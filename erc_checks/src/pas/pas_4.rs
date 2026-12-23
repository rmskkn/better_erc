//! `PAS-4` Hold-up or backup capacitor whose own leakage is comparable to the load it holds

use super::pas_leak::{Leaking, capacitors, typical};
use crate::losses::{about, datasheet};
use crate::meta::*;
use crate::required::joined;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_parts;
use erc_analysis::pins::named_pins;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Pas4;

static META: CheckMeta = CheckMeta {
    id: "PAS-4",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "load_share",
            default: 0.2,
            unit: "",
            doc: "the highest leakage as a share of the current the capacitor has to supply",
            choices: &[],
        },
        Param {
            name: "farads_min",
            default: 0.01,
            unit: "F",
            doc: "the smallest capacitor taken for a backup supply rather than for decoupling",
            choices: &[],
        },
    ],
};

/// What a capacitor holds up: a backup supply pin
struct Backup<'c> {
    part: PartId,
    pins: Vec<PinId>,
    current: &'c Figure,
    /// The pin's net and those behind a resistor, which the capacitor may be on
    held: BTreeSet<NetId>,
    /// The nets that charge it through a diode
    feeds: BTreeSet<NetId>,
}

impl Check for Pas4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The backup supply pins with a current in the part data that a large capacitor keeps up and no battery: what the
    /// capacitor leaks, against that current
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            for data in &entry.data.pins {
                if let Some(current) = &data.backup_current {
                    let pins = named_pins(cx.view(), *part, &data.names);
                    out.extend(Backup::of(cx, *part, pins, current).and_then(|b| b.judge(cx)));
                }
            }
        }
        out
    }
}

impl<'c> Backup<'c> {
    /// `None` for a pin that is open, on ground, or that a battery may supply
    fn of(cx: &Ctx, part: PartId, pins: Vec<PinId>, current: &'c Figure) -> Option<Backup<'c>> {
        let own: BTreeSet<NetId> = pins.iter().filter_map(|p| cx.board().pin(*p).net).collect();
        if own.is_empty() || own.iter().any(|n| cx.power().is_ground(*n)) {
            return None;
        }
        let own = joined(cx, own, false);
        let mut held = own.clone();
        let mut feeds = BTreeSet::new();
        for net in &own {
            for edge in cx.conduction().edges_at(*net) {
                let far = edge.far(*net);
                match edge.element {
                    Element::Resistor(_) if !cx.power().is_ground(far) => held.insert(far),
                    Element::Diode if !cx.power().is_ground(far) => feeds.insert(far),
                    _ => false,
                };
            }
        }
        let classes = |nets: &BTreeSet<NetId>| -> Vec<PartClass> {
            let nets: Vec<NetId> = nets.iter().copied().collect();
            net_parts(cx.board(), &nets)
                .into_iter()
                .map(|p| cx.classes().get(p))
                .collect()
        };
        let battery = classes(&held)
            .into_iter()
            .chain(classes(&feeds))
            .any(|c| c == PartClass::Battery)
            || classes(&own).into_iter().any(|c| c.is_connector());
        (!battery).then_some(Backup {
            part,
            pins,
            current,
            held,
            feeds,
        })
    }

    fn judge(&self, cx: &Ctx) -> Option<Finding> {
        let load = typical(self.current)?;
        let mut large = capacitors(cx, &self.held);
        let least = cx.param(&META, "farads_min");
        large.retain(|_, farads| farads.is_some_and(|f| f >= least));
        // It is charged to the highest voltage that reaches it
        let volts = self
            .held
            .iter()
            .chain(&self.feeds)
            .filter_map(|n| cx.power_tree().volts(*n))
            .reduce(f64::max)?;
        let leaking = Leaking::of(cx, &large, volts)?;
        if leaking.amps <= load * cx.param(&META, "load_share") {
            return None;
        }
        let who = &cx.board().part(self.part).designator;
        Some(
            leaking
                .finding(cx, &META)
                .pins(self.pins.iter().copied())
                .message(format!(
                    "{}, and the pin draws {}: the capacitor is empty {:.1} times as soon as the load alone would empty it",
                    leaking.text(cx, &pin_list(cx, &self.pins)),
                    about(load, Unit::Ampere),
                    (load + leaking.amps) / load,
                ))
                .fact(
                    format!("{who} backup current"),
                    about(load, Unit::Ampere),
                    datasheet(self.current),
                )
                .input("backup current", load)
                .fix("a lithium cell or a capacitor with less leakage, or a hold time computed with the leakage in it")
                .build(),
        )
    }
}

inventory::submit!(Registered(&Pas4));

#[cfg(test)]
mod tests {
    #[test]
    fn backup_capacitors() {
        // U1's supercapacitor leaks 2 µA against 210 nA. Right: U2 has a coin cell behind a diode beside its capacitor, U3 1 µF of
        // ceramic, and nothing says what U4's supercapacitor leaks
        let found = crate::testing::fingerprints(&super::Pas4, "pas-4_backup_leakage");
        assert_eq!(found, ["PAS-4:part C1|pin U1.4"], "{found:?}");
    }
}
