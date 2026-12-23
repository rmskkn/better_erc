//! `PAS-17` Large ceramic capacitor with stiff terminations across a battery or an unfused input

use super::pasrobust_codes::named;
use crate::bat::lithium::{Protection, packs};
use crate::meta::*;
use crate::pin::{Way, ports, power_path};
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::part_nets;
use erc_analysis::package::CaseSize;
use erc_analysis::passive_tech::Stated;
use erc_model::class::ConnectorKind;
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas17;

static META: CheckMeta = CheckMeta {
    id: "PAS-17",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::Conduction,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_length",
            default: 3.2,
            unit: "mm",
            doc: "the body length from which a bent board cracks a ceramic capacitor: 3.2 mm is case 1206",
            choices: &[],
        },
        Param {
            name: "min_input_voltage",
            default: 9.0,
            unit: "V",
            doc: "an input of at least this counts as a source that can burn a cracked capacitor; a battery always does",
            choices: &[],
        },
    ],
};

/// The word of `termination` for a capacitor that gives a bent board nothing to bend
const STIFF: &str = "standard";

/// A resistor up to this is a current shunt: 9 V through it is 90 A, which limits nothing
const SHUNT_OHMS: f64 = 0.1;

/// Capacitors by part: the net at the live end, and the order codes with stiff terminations
type Stiff<'c> = BTreeMap<PartId, (NetId, Vec<&'c Stated>)>;

/// A supply that nothing on the board limits
struct Source {
    parts: BTreeSet<PartId>,
    /// The nets of its terminals that are no ground
    nets: BTreeSet<NetId>,
    battery: bool,
}

impl Check for Pas17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each lithium battery without a protector and each power input above `min_input_voltage` that is not USB or an
    /// Ethernet jack: the ceramic capacitors of case 1206 and up from the nets it reaches without a fuse or transistor
    /// on the way to ground, or to another terminal, whose termination is known to be the standard one. One finding
    /// for a source.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        sources(cx)
            .iter()
            .filter_map(|source| {
                let stiff = capacitors(cx, source);
                (!stiff.is_empty()).then(|| finding(cx, source, &stiff))
            })
            .collect()
    }
}

/// Batteries first; an input that belongs to a battery pack is not listed again
fn sources(cx: &Ctx) -> Vec<Source> {
    let b = cx.board();
    let packs = packs(cx);
    let of_packs: BTreeSet<PartId> = packs.iter().flat_map(|p| p.parts()).collect();
    let mut out: Vec<Source> = packs
        .iter()
        .filter(|p| p.protection(cx) == Protection::Missing)
        .map(|p| {
            let parts = p.parts();
            let nets = parts
                .iter()
                .flat_map(|part| part_nets(b, *part))
                .filter(|n| p.terminals.contains(n))
                .collect();
            Source {
                parts,
                nets,
                battery: true,
            }
        })
        .collect();
    let least = cx.param(&META, "min_input_voltage");
    for (port, way) in ports(cx) {
        let high = cx
            .power_tree()
            .volts(port.net)
            .is_some_and(|v| v.abs() >= least);
        if way == Way::In && high && !of_packs.contains(&port.part) && !limited(cx, port.part) {
            out.push(Source {
                parts: BTreeSet::from([port.part]),
                nets: BTreeSet::from([port.net]),
                battery: false,
            });
        }
    }
    out
}

/// Whether what plugs in limits its current: a USB port, or an Ethernet switch that powers the board
fn limited(cx: &Ctx, part: PartId) -> bool {
    matches!(
        cx.classes().get(part),
        PartClass::Connector {
            kind: Some(
                ConnectorKind::UsbA
                    | ConnectorKind::UsbB
                    | ConnectorKind::UsbMicro
                    | ConnectorKind::UsbC
                    | ConnectorKind::Rj45
            )
        }
    )
}

/// A fuse opens, and a transistor may be the switch of a current limit. A current shunt limits nothing.
fn unlimited(link: &Link) -> bool {
    let shunt = link.kind == LinkKind::Resistor && link.ohms.is_some_and(|r| r <= SHUNT_OHMS);
    (power_path(link) || shunt) && !matches!(link.kind, LinkKind::Fuse | LinkKind::Transistor)
}

/// The stiff capacitors across a source
fn capacitors<'c>(cx: &'c Ctx, source: &Source) -> Stiff<'c> {
    let mut out = Stiff::new();
    for start in &source.nets {
        for net in cx.feeds().reach([*start], &unlimited).into_keys() {
            for edge in cx.conduction().edges_at(net) {
                let far = edge.far(net);
                let across =
                    cx.power().is_ground(far) || source.nets.contains(&far) && far != *start;
                if across && matches!(edge.element, Element::Capacitor(_)) {
                    let codes = stiff(cx, edge.part);
                    if !codes.is_empty() {
                        out.entry(edge.part).or_insert((net, codes));
                    }
                }
            }
        }
    }
    out
}

/// The terminations of the order codes that are standard ones on a large case
fn stiff<'c>(cx: &'c Ctx, part: PartId) -> Vec<&'c Stated> {
    let least = cx.param(&META, "min_length");
    let Some(tech) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    tech.each(PassiveParam::Termination)
        .into_iter()
        .zip(tech.each(PassiveParam::Case))
        .filter_map(|(termination, case)| {
            let termination = termination?;
            let case = CaseSize::parse(case?.value().word()?)?;
            let is_stiff = termination.value().word()? == STIFF && case.length_mm() >= least;
            is_stiff.then_some(termination)
        })
        .collect()
}

fn finding(cx: &Ctx, source: &Source, stiff: &Stiff) -> Finding {
    let b = cx.board();
    let who: Vec<String> = stiff
        .iter()
        .map(|(part, (_, codes))| named(cx, *part, codes))
        .collect();
    let nets: BTreeSet<NetId> = stiff.values().map(|(net, _)| *net).collect();
    let on: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
    let (is, a, bends) = if stiff.len() == 1 {
        ("is", "a large ceramic capacitor", "it")
    } else {
        ("are", "large ceramic capacitors", "one")
    };
    let kind = if source.battery { "battery" } else { "input" };
    let mut f = cx
        .finding(&META)
        .parts(stiff.keys().copied())
        .related_parts(source.parts.iter().copied())
        .related_nets(nets.iter().copied())
        .message(format!(
            "{} {is} {a} with stiff terminations on {}, with no fuse to the {kind} {}: a bent board cracks {bends}, the crack is a short, and the current of the {kind} heats it until it burns",
            and_list(&who),
            and_list(&on),
            designators(cx, source.parts.iter().copied()),
        ));
    for (part, (_, codes)) in stiff {
        let name = &b.part(*part).designator;
        for stated in codes {
            f = f
                .fact(
                    format!("{name} termination"),
                    stated.value(),
                    stated.fact.source.clone(),
                )
                .input(format!("{name}.termination"), stated.value());
        }
    }
    f.fix("a capacitor with soft (flexible) terminations or a fail-open design, two in series, smaller cases in parallel, or a fuse at the source; and none of them near a board edge, a screw or a connector")
        .build()
}

inventory::submit!(Registered(&Pas17));

#[cfg(test)]
mod tests {
    #[test]
    fn stiff_capacitors_without_a_fuse() {
        // C1 on the cell BT1, C5 and C6 on the 24 V input J1, C6 behind a diode, C12 behind the shunt R1 of
        // the 12 V input J3. Right: C2 (soft terminations), C3 (case 0603), C4 (behind the fuse F1), C7 and C8 (two in
        // series), C9 (no order code), C10 (on USB), C13 (behind 100 Ω)
        let found = crate::testing::fingerprints(&super::Pas17, "pas-17_stiff_capacitors");
        assert_eq!(
            found,
            [
                "PAS-17:part C1",
                "PAS-17:part C12",
                "PAS-17:part C5|part C6"
            ],
            "{found:?}"
        );
    }
}
