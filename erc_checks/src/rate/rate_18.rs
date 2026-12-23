//! `RATE-18` Relay, solenoid or motor current above its driver's rating

use super::diode_source::{Toward, rail_facts};
use super::rate_11_supply::{database, part_number};
use super::rate_18_driver::{Driver, drivers, pad_net};
use crate::component::SAME_REL;
use crate::losses::{Stated, about, net_current};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate18;

static META: CheckMeta = CheckMeta {
    id: "RATE-18",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rate18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each net that switches relay coils of known resistance, or that a relay, a solenoid or a motor of stated
    /// current sits on: the current against the rating of the transistor or the IC pin that switches it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let coils = coils(cx);
        let mut nets: BTreeSet<NetId> = coils.keys().copied().collect();
        nets.extend(stated_nets(cx));
        nets.into_iter()
            .flat_map(|net| {
                let coils = coils.get(&net).map(Vec::as_slice).unwrap_or_default();
                drivers(cx, net)
                    .into_iter()
                    .filter_map(|driver| judge(cx, net, coils, &driver))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// A relay coil with one end on a rail or a ground
struct Coil {
    part: PartId,
    ohms: Figure,
    source: Provenance,
    fixed: NetId,
}

/// The coils by the net they are switched at
fn coils(cx: &Ctx) -> BTreeMap<NetId, Vec<Coil>> {
    let mut out: BTreeMap<NetId, Vec<Coil>> = BTreeMap::new();
    let power = cx.power();
    for part in cx.view().fitted_components() {
        let Some(entry) = cx.part_data().get(part) else {
            continue;
        };
        for coil in &entry.data.coils {
            let ends = coil.pads.each_ref().map(|pad| pad_net(cx, part, pad));
            let [Some((_, a)), Some((_, b))] = ends else {
                continue;
            };
            let (switched, fixed) = match (power.is_power_net(a), power.is_power_net(b)) {
                (false, true) => (a, b),
                (true, false) => (b, a),
                _ => continue,
            };
            out.entry(switched).or_default().push(Coil {
                part,
                ohms: coil.ohms.clone(),
                source: database(entry),
                fixed,
            });
        }
    }
    out
}

/// The relays, solenoids and motors on a net
fn loads_on(cx: &Ctx, net: NetId) -> BTreeSet<PartId> {
    net_pins(cx.board(), net)
        .map(|p| cx.board().pin(p).part)
        .filter(|p| cx.fitted(*p))
        .filter(|p| {
            matches!(
                cx.classes().get(*p),
                PartClass::Relay | PartClass::Solenoid | PartClass::Motor
            )
        })
        .collect()
}

/// The nets between a load and its driver with a current of their own in the project file
fn stated_nets(cx: &Ctx) -> BTreeSet<NetId> {
    let b = cx.board();
    cx.view()
        .fitted_components()
        .flat_map(|part| &b.part(part).pins)
        .filter_map(|pin| b.pin(*pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .filter(|net| net_current(cx, *net).is_some() && !loads_on(cx, *net).is_empty())
        .collect()
}

/// What a net's loads draw
struct Load {
    parts: BTreeSet<PartId>,
    amperes: f64,
    stated: Option<Stated>,
    /// The supply across the coils, when the current is computed
    supply: Option<NetId>,
}

fn load(cx: &Ctx, net: NetId, coils: &[Coil], driver: &Driver) -> Option<Load> {
    if let Some(stated) = net_current(cx, net) {
        let mut parts = loads_on(cx, net);
        parts.extend(coils.iter().map(|c| c.part));
        return Some(Load {
            parts,
            amperes: stated.amperes,
            stated: Some(stated),
            supply: None,
        });
    }
    let power = cx.power();
    let fixed = coils.first()?.fixed;
    if coils.iter().any(|c| c.fixed != fixed) {
        return None;
    }
    let supply = match (power.is_ground(fixed), driver) {
        (true, Driver::Transistor { far, .. }) => *far,
        (true, Driver::Pin(pin)) => cx.pins().get(*pin)?.supply.as_ref()?.value,
        (false, _) => fixed,
    };
    // A transistor to the coil's own end only shorts the coil
    if let Some(far) = driver.far()
        && (!power.is_power_net(far) || power.is_ground(far) == power.is_ground(fixed))
    {
        return None;
    }
    let volts = cx.power_tree().volts_max(supply)?;
    let amperes = coils
        .iter()
        .map(|c| Some(volts / c.ohms.min.or(c.ohms.typ)?))
        .sum::<Option<f64>>()?;
    Some(Load {
        parts: coils.iter().map(|c| c.part).collect(),
        amperes,
        stated: None,
        supply: Some(supply),
    })
}

fn judge(cx: &Ctx, net: NetId, coils: &[Coil], driver: &Driver) -> Option<Finding> {
    let limit = driver.limit(cx)?;
    let load = load(cx, net, coils, driver)?;
    if load.amperes <= limit.value * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let many = load.parts.len() > 1;
    let who = designators(cx, load.parts.iter().copied());
    let draws = match (&load.stated, load.supply) {
        (Some(stated), _) => format!(
            "{who} {} the {}",
            if many { "draw" } else { "draws" },
            stated.describe(cx)
        ),
        (None, Some(supply)) => format!(
            "{who} {} up to {} from {}",
            if many { "draw" } else { "draws" },
            about(load.amperes, Unit::Ampere),
            b.net(supply).name
        ),
        (None, None) => return None,
    };
    let name = match driver {
        Driver::Transistor { part, .. } => {
            format!("{} ({})", b.part(*part).designator, part_number(cx, *part))
        }
        Driver::Pin(pin) => pin_list(cx, &[*pin]),
    };
    let rated = format_si(limit.value, Unit::Ampere);
    let finding = cx
        .finding(&META)
        .parts(load.parts.iter().copied())
        .related_nets([net]);
    let mut finding = match driver {
        Driver::Transistor { part, .. } => finding.part(*part),
        Driver::Pin(pin) => finding.pin(*pin),
    }
    .message(format!(
        "{draws} through {name}, which is rated for {rated}"
    ));
    if let Some(stated) = &load.stated {
        finding = stated.state(cx, finding);
    } else {
        finding = rail_facts(cx, finding, load.supply.map(|n| (n, Toward::High)));
        for coil in coils {
            let reference = &b.part(coil.part).designator;
            let ohms = coil.ohms.min.or(coil.ohms.typ)?;
            finding = finding
                .fact(
                    format!("{reference} coil resistance"),
                    format!("{} ({})", format_si(ohms, Unit::Ohm), coil.ohms.doc),
                    coil.source.clone(),
                )
                .input(format!("{reference}.coil_ohms"), ohms);
        }
    }
    let value = if limit.doc.is_empty() {
        rated
    } else {
        format!("{rated} ({})", limit.doc)
    };
    Some(
        finding
            .fact(format!("{name} rated current"), value, limit.source)
            .input("rated_current", limit.value)
            .fix("a transistor or driver channel rated for the current, with a freewheeling diode for the coil")
            .build(),
    )
}

inventory::submit!(Registered(&Rate18));

#[cfg(test)]
mod tests {
    use super::Rate18;

    #[test]
    fn coils_and_motors_on_weak_drivers() {
        // K1: 31 mA at an MCU pin of 20 mA; M1: 1.2 A stated at a 200 mA transistor; M3: 700 mA stated at a 500 mA
        // driver channel. Right or not judged: K2 (31 mA at a driver channel), K3 (31 mA at a 200 mA transistor), M2
        // (no stated current), K4 (two outputs side by side), K5 (no coil data)
        let found = crate::testing::fingerprints(&Rate18, "rate-18_load_current");
        assert_eq!(
            found,
            [
                "RATE-18:part K1|pin U1.3",
                "RATE-18:part M1|part Q2",
                "RATE-18:part M3|pin U2.16",
            ],
            "{found:?}"
        );
    }
}
