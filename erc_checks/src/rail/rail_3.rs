//! `RAIL-3` Net name carries a voltage that is wrong

use super::designators;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::divider::{Divider, is_feedback_pin};
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::fixed_output::fixed_output;
use erc_analysis::graph::net_pins;
use erc_analysis::power::{ground_pin_word, name_voltage};
use erc_analysis::value::{format_si, value_text};
use erc_model::class::RegulatorKind;
use erc_model::{EcadPinType, NetId, NetKind, PartClass, PartId, Provenance, Unit};
use erc_parts::mpn::mpns;
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail3;

static META: CheckMeta = CheckMeta {
    id: "RAIL-3",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[Param {
        name: "voltage_tolerance",
        default: 0.05,
        unit: "",
        doc: "how far the made voltage may be from the one in the name, as a fraction of the name's",
        choices: &[],
    }],
};

/// A stated output voltage, the text that states it (`TLV70233`) and where that text is from
struct Output {
    volts: f64,
    text: String,
    source: Provenance,
}

/// A regulator, or a module's own one behind a header pin, on the net it drives; `output` is `None` when nothing
/// states its voltage
struct Feeder {
    part: PartId,
    net: NetId,
    output: Option<Output>,
}

impl Check for Rail3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The rails whose name carries a voltage, against what makes them: the regulators that reach the rail through
    /// parts without a DC drop, when every one of them states the same fixed output, else a resistor divider that
    /// alone feeds the rail
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let feeders = feeders(cx);
        let mut by_rail: BTreeMap<NetId, Vec<usize>> = BTreeMap::new();
        for (i, f) in feeders.iter().enumerate() {
            for net in cx.feeds().reach([f.net], &no_drop).into_keys() {
                by_rail.entry(net).or_default().push(i);
            }
        }
        // By the regulators that feed them: their output, and the rails named for another voltage
        type Wrong<'o> = (&'o Output, Vec<(NetId, f64)>);
        let mut wrong: BTreeMap<BTreeSet<PartId>, Wrong> = BTreeMap::new();
        let mut out = Vec::new();
        for (net, rail) in &cx.power().rails {
            let Some(named) = name_voltage(&cx.board().net(*net).name, false) else {
                continue;
            };
            // A rail the project declares as moving in a range has no one voltage (NAME-8)
            if rail.range.is_some() {
                continue;
            }
            let Some(on_rail) = by_rail.get(net) else {
                out.extend(divided(cx, *net, named));
                continue;
            };
            let Some(output) = agreed(on_rail.iter().map(|i| &feeders[*i])) else {
                continue;
            };
            if differs(cx, named, output.volts) {
                let parts = on_rail.iter().map(|i| feeders[*i].part).collect();
                wrong
                    .entry(parts)
                    .or_insert_with(|| (output, Vec::new()))
                    .1
                    .push((*net, named));
            }
        }
        out.extend(
            wrong
                .into_iter()
                .map(|(parts, (output, nets))| regulated(cx, &parts, output, &nets)),
        );
        out
    }
}

/// Whether a link passes a rail's voltage on as it is: a ferrite, inductor, fuse, net tie, 0 Ω resistor or a
/// module's own copper. A jumper may select between rails and stays out.
fn no_drop(l: &Link) -> bool {
    match l.kind {
        LinkKind::Ferrite | LinkKind::Inductor | LinkKind::Fuse => true,
        LinkKind::Jumper => false,
        _ => l.transparent(),
    }
}

/// Whether a made voltage is off the named one by more than the tolerance; the sign is NAME-11's
fn differs(cx: &Ctx, named: f64, made: f64) -> bool {
    let tolerance = cx.param(&META, "voltage_tolerance");
    (named.abs() - made.abs()).abs() > tolerance * named.abs()
}

/// The output every feeder states, when all state the same
fn agreed<'f>(mut feeders: impl Iterator<Item = &'f Feeder>) -> Option<&'f Output> {
    let first = feeders.next()?.output.as_ref()?;
    feeders
        .all(|f| {
            f.output
                .as_ref()
                .is_some_and(|o| (o.volts - first.volts).abs() < 1e-9)
        })
        .then_some(first)
}

/// Every regulator output of the board with the net it drives; a buck's is the far side of its inductor
fn feeders(cx: &Ctx) -> Vec<Feeder> {
    let b = cx.board();
    let power = cx.power();
    let feeds = cx.feeds();
    let mut out = Vec::new();
    // The nets each regulator drives, and whether one is behind an inductor
    let mut driven: BTreeMap<PartId, (BTreeSet<NetId>, bool)> = BTreeMap::new();
    for (net, sources) in &feeds.sources {
        for s in sources.iter().filter(|s| s.kind == SourceKind::Regulator) {
            if let Some(role) = b.internals.roles.get(&s.pin).and_then(|r| r.resolve()) {
                out.push(Feeder {
                    part: s.part,
                    net: *net,
                    output: role.value.volts.map(|volts| Output {
                        volts,
                        text: format!("its {} pin", role.value.signal),
                        source: role.source.clone(),
                    }),
                });
                continue;
            }
            let (nets, switched) = driven.entry(s.part).or_default();
            if !power.switching_nodes.contains(net) {
                nets.insert(*net);
            } else if !matches!(
                cx.classes().get(s.part),
                PartClass::Regulator {
                    kind: Some(RegulatorKind::Boost | RegulatorKind::BuckBoost)
                }
            ) {
                *switched = true;
                nets.extend(
                    feeds
                        .links_at(*net)
                        .filter(|l| l.kind == LinkKind::Inductor)
                        .filter_map(|l| l.other(*net)),
                );
            }
        }
    }
    for (part, (nets, switched)) in driven {
        for net in &nets {
            out.push(Feeder {
                part,
                net: *net,
                output: (nets.len() == 1)
                    .then(|| regulator_output(cx, part, *net, switched))
                    .flatten(),
            });
        }
    }
    out
}

/// The fixed output of the regulator `part` that drives `net` alone: what its part number states, unless something
/// around it sets another voltage. That is a feedback pin on neither the output nor a ground (a divider), a ground
/// pin that sits on no ground, or, for an output behind an inductor, a part not known to be a buck (a boost
/// converter's inductor leads to its input). A charger's number states no rail voltage.
fn regulator_output(cx: &Ctx, part: PartId, net: NetId, switched: bool) -> Option<Output> {
    let b = cx.board();
    let PartClass::Regulator { kind } = cx.classes().get(part) else {
        return None;
    };
    if kind == Some(RegulatorKind::Charger) || (switched && kind != Some(RegulatorKind::Buck)) {
        return None;
    }
    let is_ground = |n: NetId| cx.power().is_ground(n);
    let mut grounded = false;
    for pin in &b.part(part).pins {
        let pin = b.pin(*pin);
        let Some(on) = pin.net else { continue };
        if pin.name.split('/').any(|n| ground_pin_word(n).is_some()) {
            if !is_ground(on) {
                return None;
            }
            grounded = true;
        } else if is_feedback_pin(&pin.name)
            && on != net
            && !is_ground(on)
            && b.net(on).kind != NetKind::Unconnected
        {
            return None;
        }
    }
    grounded.then(|| stated_output(cx, part)).flatten()
}

/// The output voltage the part's MPNs state, all the same; the Value field's without an MPN
fn stated_output(cx: &Ctx, part: PartId) -> Option<Output> {
    let view = cx.view();
    let mpns = mpns(view, part);
    let Some(&(field, first)) = mpns.first() else {
        let value = value_text(view, part)?.fact;
        return Some(Output {
            volts: fixed_output(&value.value)?,
            text: value.value.clone(),
            source: value.source.clone(),
        });
    };
    let volts = fixed_output(first)?;
    let same = mpns
        .iter()
        .all(|(_, mpn)| fixed_output(mpn).is_some_and(|v| (v - volts).abs() < 1e-9));
    let source = view.field_fact(part, field)?.source.clone();
    same.then(|| Output {
        volts,
        text: first.to_owned(),
        source,
    })
}

/// The finding on the rails that the regulators `parts` feed with another voltage than their names say
fn regulated(
    cx: &Ctx,
    parts: &BTreeSet<PartId>,
    output: &Output,
    nets: &[(NetId, f64)],
) -> Finding {
    let made = format_si(output.volts, Unit::Volt);
    let who = designators(cx, parts.iter().copied());
    let mut f = cx
        .finding(&META)
        .nets(nets.iter().map(|(n, _)| *n))
        .parts(parts.iter().copied())
        .message(format!(
            "{} but {who} ({}) makes {made}",
            named_for(cx, nets),
            output.text
        ))
        .fact(format!("{who} output"), &made, output.source.clone())
        .input("output", output.volts);
    for (net, volts) in nets {
        f = name_fact(cx, f, *net, *volts);
    }
    f.fix("the part for the voltage in the name, or a net name with the voltage the part makes")
        .build()
}

/// The finding on a rail that only a resistor divider from another rail feeds, when it sits at another voltage than
/// its name says. Anything else that could set the voltage keeps the check quiet: a source, a zener, a branch, a pin
/// that is no input, resistor, capacitor or test point.
fn divided(cx: &Ctx, net: NetId, named: f64) -> Option<Finding> {
    let b = cx.board();
    let feeds = cx.feeds();
    let power = cx.power();
    let set_elsewhere = !feeds.sources_on(net).is_empty()
        || !feeds.shunts_on(net).is_empty()
        || feeds.links_at(net).any(|l| l.kind != LinkKind::Resistor)
        || net_pins(b, net).map(|p| b.pin(p)).any(|p| {
            let class = cx.classes().get(p.part);
            let passive =
                class.is_resistor() || class.is_capacitor() || class == PartClass::TestPoint;
            let input = matches!(
                p.etype.get(),
                Some(EcadPinType::Input | EcadPinType::PowerIn)
            );
            cx.fitted(p.part) && !passive && !input
        });
    if set_elsewhere {
        return None;
    }
    let d = Divider::at(cx.view(), cx.classes(), cx.values(), power, net)?;
    if !d.branches.is_empty() {
        return None;
    }
    let top = power.rails.get(&d.top.end)?.voltage.resolve()?;
    let volts = d.tap_volts(top.value);
    if !differs(cx, named, volts) {
        return None;
    }
    let made = format_si(volts, Unit::Volt);
    let from = &b.net(d.top.end).name;
    let f = cx
        .finding(&META)
        .net(net)
        .parts(d.parts())
        .related_nets([d.top.end])
        .message(format!(
            "{} but the divider {} from {from} makes {made}",
            named_for(cx, &[(net, named)]),
            designators(cx, d.parts())
        ))
        .fact(
            format!("{from} voltage"),
            format_si(top.value, Unit::Volt),
            top.source.clone(),
        )
        .fact(
            "divided voltage",
            &made,
            Provenance::Derived {
                rule: "RAIL-3: top voltage × Rbottom / (Rtop + Rbottom)".into(),
            },
        )
        .input("output", volts);
    Some(
        name_fact(cx, f, net, named)
            .fix("resistors for the voltage in the name, or a net name with the voltage they make")
            .build(),
    )
}

/// `+1V8 is named for 1.8 V and +2V5 for 2.5 V`: the rails with the voltages in their names
fn named_for(cx: &Ctx, nets: &[(NetId, f64)]) -> String {
    let items: Vec<String> = nets
        .iter()
        .enumerate()
        .map(|(i, (net, volts))| {
            let is_named = if i == 0 { " is named" } else { "" };
            format!(
                "{}{is_named} for {}",
                cx.board().net(*net).name,
                format_si(*volts, Unit::Volt)
            )
        })
        .collect();
    and_list(&items)
}

/// Adds the voltage in a rail's name to the finding, as a fact and an input of the verdict
fn name_fact<'c, 'a>(
    cx: &Ctx,
    f: crate::finding::FindingBuilder<'c, 'a>,
    net: NetId,
    volts: f64,
) -> crate::finding::FindingBuilder<'c, 'a> {
    let name = &cx.board().net(net).name;
    f.fact(
        format!("{name} voltage by name"),
        format_si(volts, Unit::Volt),
        Provenance::Derived {
            rule: "voltage from the net name".into(),
        },
    )
    .input(format!("{name}.name"), volts)
}

inventory::submit!(Registered(&Rail3));

#[cfg(test)]
mod tests {
    #[test]
    fn wrong_voltages_in_names() {
        // U1 TLV70233 on +1V8_LDO and behind FB1; U3 AMS1117-3.3 on +2V5; U5 a fixed 5 V buck; R3, R4 halve +5V; U9 a
        // 5 V module on +3V3_M.
        // Right or not judged: U2, U4 (adjustable), U6 (its divider sets the output), U7 (the MPN over the Value),
        // U8 (the same module on +5V0_M), R5 and R6
        let found = crate::testing::fingerprints(&super::Rail3, "rail-3_wrong_voltage_names");
        assert_eq!(
            found,
            [
                "RAIL-3:net +1V25_REF|part R3|part R4",
                "RAIL-3:net +1V8_A|net +1V8_LDO|part U1",
                "RAIL-3:net +2V5|part U3",
                "RAIL-3:net +3V3_BUCK|part U5",
                "RAIL-3:net +3V3_M|part U9",
            ],
            "{found:?}"
        );
    }
}
