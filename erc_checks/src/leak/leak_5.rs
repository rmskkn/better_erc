//! `LEAK-5` Indicator LED permanently on a battery rail

use super::battery::{battery_rails, nets_along};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets, series_paths};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Leak5;

static META: CheckMeta = CheckMeta {
    id: "LEAK-5",
    category: "LEAK",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[Param {
        name: "max_chain",
        default: 4.0,
        unit: "",
        doc: "the most LEDs and resistors in series followed from a battery rail to a ground",
        choices: &[],
    }],
};

/// Whether every LED of the path from `rail` lets current flow to its end: none is entered at its cathode
fn conducts_forward(cx: &Ctx, rail: NetId, parts: &[PartId], nets: &[NetId]) -> bool {
    let b = cx.board();
    std::iter::once(&rail)
        .chain(nets)
        .zip(parts)
        .filter(|(_, part)| cx.classes().get(**part).is_led())
        .all(|(entry, part)| {
            !b.part(*part).pins.iter().map(|p| b.pin(*p)).any(|p| {
                p.net == Some(*entry)
                    && matches!(p.name.to_uppercase().as_str(), "K" | "C" | "CATHODE" | "-")
            })
        })
}

/// Whether nothing on the nets between the path's parts can turn the LED off: only the path itself, other LEDs,
/// capacitors, test points, and resistors to a ground or a battery rail
fn undriven(
    cx: &Ctx,
    parts: &[PartId],
    between: &[NetId],
    rails: &BTreeMap<NetId, Vec<PartId>>,
) -> bool {
    let b = cx.board();
    between
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p) && !parts.contains(p))
        .all(|p| {
            let class = cx.classes().get(p);
            class.is_led()
                || class.is_capacitor()
                || class == PartClass::TestPoint
                || (class.is_resistor()
                    && part_nets(b, p)
                        .iter()
                        .any(|n| cx.power().is_ground(*n) || rails.contains_key(n)))
        })
}

impl Check for Leak5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Series paths of fitted LEDs and resistors from a battery rail ([`battery_rails`]) to a ground, the LEDs
    /// forward, with nothing on the nets between that could switch them; one finding for each rail and LED string
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let max_chain = cx.param(&META, "max_chain") as usize;
        let rails = battery_rails(cx);
        let link = |p: PartId| {
            let class = cx.classes().get(p);
            cx.fitted(p) && (class.is_led() || class.is_resistor())
        };
        let node = |n: NetId| !power.is_power_net(n) && !rails.contains_key(&n);
        let mut seen: BTreeSet<(NetId, BTreeSet<PartId>)> = BTreeSet::new();
        let mut out = Vec::new();
        for (rail, way) in &rails {
            for path in series_paths(b, *rail, &link, &node, max_chain) {
                if !power.is_ground(path.end) {
                    continue;
                }
                let leds: BTreeSet<PartId> = path
                    .parts
                    .iter()
                    .copied()
                    .filter(|p| cx.classes().get(*p).is_led())
                    .collect();
                let nets = nets_along(cx, *rail, &path.parts);
                let between = &nets[..nets.len().saturating_sub(1)];
                if leds.is_empty()
                    || !conducts_forward(cx, *rail, &path.parts, &nets)
                    || !undriven(cx, &path.parts, between, &rails)
                    || !seen.insert((*rail, leds.clone()))
                {
                    continue;
                }
                let resistors: Vec<PartId> = path
                    .parts
                    .iter()
                    .copied()
                    .filter(|p| !leds.contains(p))
                    .collect();
                let mut f = cx
                    .finding(&META)
                    .net(*rail)
                    .parts(leds.iter().copied())
                    .related_parts(resistors.iter().copied())
                    .related_parts(way.iter().copied())
                    .related_nets([path.end]);
                let mut current = String::new();
                // Unread values leave the current out
                let ohms: Option<f64> = resistors.iter().map(|r| cx.values().get(*r).value).sum();
                if let Some(ohms) = ohms.filter(|r| *r > 0.0)
                    && let Some(volts) = power.rails.get(rail).and_then(|r| r.voltage.resolve())
                {
                    let amps = format_si(volts.value.abs() / ohms, Unit::Ampere);
                    current = format!(", at most {amps}");
                    f = f
                        .fact(
                            "rail voltage",
                            format_si(volts.value, Unit::Volt),
                            volts.source.clone(),
                        )
                        .fact(
                            "current, at most",
                            amps,
                            Provenance::Derived {
                                rule: "rail voltage / series resistance, the LED's forward voltage left out"
                                    .into(),
                            },
                        );
                }
                out.push(
                    f.message(format!(
                        "{} between {} and {} with no switch or IO pin in the path: on as long as the battery is{current}",
                        designators(cx, leds.iter().copied()),
                        b.net(*rail).name,
                        b.net(path.end).name,
                    ))
                    .fix("drive it from an IO pin, put it after the power switch, or fit it on bench units only (a jumper, DNP)")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Leak5));

#[cfg(test)]
mod tests {
    #[test]
    fn leds_on_the_battery() {
        // D1 on +BATT, D2 behind a fuse on VSYS, D10 behind a MOSFET against reverse polarity; D3 (IO pin), D4 (transistor), D5 (switch), D6 (regulated rail),
        // D7 (DNP), D8 (an IO pin on its anode) and D9 (reversed) quiet
        let found = crate::testing::fingerprints(&super::Leak5, "leak-5_battery_leds");
        assert_eq!(
            found,
            [
                "LEAK-5:net +BATT|part D1",
                "LEAK-5:net /VPROT|part D10",
                "LEAK-5:net /VSYS|part D2"
            ],
            "{found:?}"
        );
    }
}
