//! `MEM-9` DDR VREF (CA, DQ) not at VDD/2, or VTT termination missing on a fly-by topology

use super::line_nets;
use super::mem_2_pins::{address, drams};
use crate::meta::*;
use crate::text::{and_list, designators, first_of, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::divider::Divider;
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Mem9;

static META: CheckMeta = CheckMeta {
    id: "MEM-9",
    category: "MEM",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "max_offset",
            default: 0.005,
            unit: "ratio",
            doc: "the largest distance of VREF from half of the memory's supply, as a part of that supply (SPRABI1 section 4.7.4: 1 % of VDD/2)",
            choices: &[],
        },
        Param {
            name: "max_tolerance",
            default: 1.0,
            unit: "%",
            doc: "the largest tolerance of the resistors of a VREF divider, where their value states one (SPRABI1 section 4.7.4)",
            choices: &[],
        },
        Param {
            name: "max_termination",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistor from an address line to a rail that counts as its termination (chosen)",
            choices: &[],
        },
        Param {
            name: "fly_by_drams",
            default: 2.0,
            unit: "",
            doc: "the number of memories on the same address lines from which on the lines need a termination",
            choices: &[],
        },
    ],
};

/// Most net names a message lists
const NAMES_MAX: usize = 6;

impl Check for Mem9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The VREF nets of the DDR memories: the divider on each, against half of the memory's supply. And the address and
    /// bank lines that several memories share: a resistor to a rail on each of them. Lines without one beside lines
    /// with one are an error; where no line has one, the topology is assumed to be fly-by.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let drams = drams(cx);
        let mut references: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for pin in drams.iter().flat_map(|part| reference_pins(cx, *part)) {
            if let Some(net) = connected(cx, pin) {
                references.entry(net).or_default().push(pin);
            }
        }
        let mut out: Vec<Finding> = references
            .iter()
            .filter_map(|(net, pins)| reference(cx, &drams, *net, pins))
            .collect();
        out.extend(terminations(cx, &drams));
        out
    }
}

fn upper(name: &str) -> String {
    let letters = name.chars().filter(char::is_ascii_alphanumeric);
    letters.map(|c| c.to_ascii_uppercase()).collect()
}

fn reference_pins(cx: &Ctx, dram: PartId) -> Vec<PinId> {
    let b = cx.board();
    let pins = b.part(dram).pins.iter().copied();
    pins.filter(|p| {
        matches!(
            upper(&b.pin(*p).name).as_str(),
            "VREF" | "VREFCA" | "VREFDQ"
        )
    })
    .collect()
}

/// The one net of the memory's supply pins: `VDDQ`, else `VDD`
fn supply(cx: &Ctx, dram: PartId) -> Option<NetId> {
    let b = cx.board();
    ["VDDQ", "VDD"].iter().find_map(|name| {
        let nets: BTreeSet<NetId> = b
            .part(dram)
            .pins
            .iter()
            .map(|p| b.pin(*p))
            .filter(|p| upper(&p.name) == *name)
            .filter_map(|p| p.net)
            .collect();
        (nets.len() == 1).then(|| nets.first().copied()).flatten()
    })
}

/// What is wrong with the divider on a VREF net; nothing for a net that another part drives
fn reference(cx: &Ctx, drams: &[PartId], net: NetId, pins: &[PinId]) -> Option<Finding> {
    let b = cx.board();
    let other_source = net_pins(b, net).any(|p| {
        let part = b.pin(p).part;
        let class = cx.classes().get(part);
        cx.fitted(part) && !drams.contains(&part) && (class.is_ic() || class.is_connector())
    });
    if other_source {
        return None;
    }
    let divider = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net)?;
    if !divider.branches.is_empty() {
        return None;
    }
    let supply = supply(cx, b.pin(*pins.first()?).part)?;
    let top = divider.top.end;
    let ratio = divider.ratio();
    // Of the memory's supply, with the divider on another rail by the voltages of the two
    let part_of_supply = if top == supply {
        ratio
    } else {
        ratio * cx.power_tree().volts(top)? / cx.power_tree().volts(supply)?
    };
    let resistors: Vec<PartId> = divider
        .top
        .resistors()
        .chain(divider.bottom.resistors())
        .map(|r| r.part)
        .collect();
    let max_tolerance = cx.param(&META, "max_tolerance");
    let loose: Vec<PartId> = resistors
        .iter()
        .copied()
        .filter(|part| {
            let tolerance = cx.values().get(*part).tolerance;
            tolerance.is_some_and(|t| t > max_tolerance)
        })
        .collect();
    let max_offset = cx.param(&META, "max_offset");
    let off = (part_of_supply - 0.5).abs() > max_offset * (1.0 + 1e-9);
    if !off && loose.is_empty() {
        return None;
    }
    let volts = cx.power_tree().volts(top).map(|v| divider.tap_volts(v));
    let at = volts
        .map(|v| format!(" ({})", format_si(v, Unit::Volt)))
        .unwrap_or_default();
    let mut wrong = Vec::new();
    if off {
        wrong.push(format!(
            "{} from {} set it to {:.1} % of {}{at}, not 50 %",
            designators(cx, resistors.iter().copied()),
            b.net(top).name,
            part_of_supply * 100.0,
            b.net(supply).name
        ));
    }
    if !loose.is_empty() {
        wrong.push(format!(
            "{} may be more than {max_tolerance} % off their value",
            designators(cx, loose.iter().copied())
        ));
    }
    let mut f = cx
        .finding(&META)
        .net(net)
        .related_pins(pins.iter().copied())
        .related_parts(resistors.iter().copied())
        .related_nets([top, supply])
        .message(format!(
            "VREF {} of {}: {}; every input of the memory compares with this level",
            b.net(net).name,
            pin_list(cx, pins),
            and_list(&wrong)
        ))
        .fact(
            "max_offset",
            max_offset,
            cx.param_source(&META, "max_offset"),
        )
        .fact(
            "max_tolerance",
            format!("{max_tolerance} %"),
            cx.param_source(&META, "max_tolerance"),
        )
        .input("vref_ratio", format!("{part_of_supply:.4}"));
    for part in &resistors {
        let name = &b.part(*part).designator;
        f = f.input(format!("{name}.value"), &cx.values().get(*part).text);
    }
    Some(
        f.fix("two equal 1 % resistors from the memory's supply to ground, or the reference output of the termination regulator")
            .build(),
    )
}

/// The address and bank lines of each group of memories that share them, against their terminations
fn terminations(cx: &Ctx, drams: &[PartId]) -> Vec<Finding> {
    let b = cx.board();
    let mut on_line: BTreeMap<NetId, BTreeSet<PartId>> = BTreeMap::new();
    for dram in drams {
        for pin in &b.part(*dram).pins {
            let shared = address(&b.pin(*pin).name, true).is_some();
            if let Some(net) = connected(cx, *pin).filter(|_| shared) {
                on_line.entry(net).or_default().insert(*dram);
            }
        }
    }
    // Lines of the same memories belong together
    let mut groups: BTreeMap<BTreeSet<PartId>, Vec<NetId>> = BTreeMap::new();
    for (net, parts) in on_line {
        if parts.len() as f64 >= cx.param(&META, "fly_by_drams") && !cx.power().is_power_net(net) {
            groups.entry(parts).or_default().push(net);
        }
    }
    groups
        .into_iter()
        .filter_map(|(parts, nets)| {
            let common = common_ends(cx, &nets);
            let (ended, open): (Vec<NetId>, Vec<NetId>) = nets
                .into_iter()
                .partition(|net| is_terminated(cx, *net, &common));
            // A resistor on fewer than half of the lines may be a strap
            let some = ended.len() >= open.len();
            let none = ended.is_empty();
            (!open.is_empty() && (some || none)).then(|| unterminated(cx, &parts, &open, &ended))
        })
        .collect()
}

/// The nets at the far end of the small resistors on a line
fn small_resistor_ends(cx: &Ctx, line: NetId) -> BTreeSet<NetId> {
    let ohms_max = cx.param(&META, "max_termination");
    let small = |element| matches!(element, Element::Resistor(ohms) if ohms.is_none_or(|ohms| ohms <= ohms_max));
    line_nets(cx, line)
        .into_iter()
        .flat_map(|net| cx.conduction().edges_at(net).map(move |e| (net, e)))
        .filter(|(_, edge)| small(edge.element))
        .map(|(net, edge)| edge.far(net))
        .collect()
}

/// The nets that resistors of several of the lines end on: a termination supply, also when nothing on the board says
/// that the net is a rail
fn common_ends(cx: &Ctx, lines: &[NetId]) -> BTreeSet<NetId> {
    let mut lines_at: BTreeMap<NetId, usize> = BTreeMap::new();
    for end in lines.iter().flat_map(|net| small_resistor_ends(cx, *net)) {
        *lines_at.entry(end).or_default() += 1;
    }
    lines_at.retain(|net, lines| *lines > 1 && !cx.power().is_ground(*net));
    lines_at.into_keys().collect()
}

/// Whether a small resistor joins the line to a rail or a common end, or a part behind it may end it: a resistor
/// without a readable value, a connector to a module
fn is_terminated(cx: &Ctx, net: NetId, common: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    let to_supply = small_resistor_ends(cx, net)
        .iter()
        .any(|end| cx.power().is_rail(*end) || common.contains(end));
    to_supply
        || line_nets(cx, net)
            .into_iter()
            .flat_map(|net| net_pins(b, net))
            .any(|p| {
                let part = b.pin(p).part;
                cx.fitted(part) && cx.classes().get(part).is_connector()
            })
}

fn unterminated(cx: &Ctx, drams: &BTreeSet<PartId>, open: &[NetId], ended: &[NetId]) -> Finding {
    let b = cx.board();
    let names: Vec<&str> = open.iter().map(|n| b.net(*n).name.as_str()).collect();
    let names = first_of(&names, NAMES_MAX);
    let memories = designators(cx, drams.iter().copied());
    let f = cx
        .finding(&META)
        .parts(drams.iter().copied())
        .related_nets(open.iter().copied())
        .fact(
            "max_termination",
            format_si(cx.param(&META, "max_termination"), Unit::Ohm),
            cx.param_source(&META, "max_termination"),
        )
        .fix("a resistor of 39 Ω to 56 Ω from each address, bank and command line to VTT, behind the last memory");
    let f = if ended.is_empty() {
        f.severity(Severity::Warning)
            .message(format!(
                "address lines {names} run to {memories} and have no termination resistor: in a fly-by layout the open end reflects"
            ))
            .fact(
                "topology",
                "fly-by",
                Provenance::Assumed {
                    rule: "address lines that several memories share run from one to the next".into(),
                },
            )
    } else {
        f.message(format!(
            "address lines {names} of {memories} have no termination, {} others on the same memories have one",
            ended.len()
        ))
    };
    f.build()
}

inventory::submit!(Registered(&Mem9));

#[cfg(test)]
mod tests {
    #[test]
    fn references_and_terminations() {
        // Right: U2's VREF from two equal resistors, its lines without a second memory, U5 and U6 with VTT on every line,
        // U11 and U12 with resistors to the output of a termination regulator that no name makes a rail. Wrong: U14 and
        // U15 with resistors to ground, U16 with a VREF 0.7 % of the supply off
        let found = crate::testing::fingerprints(&super::Mem9, "mem-9_vref_vtt");
        assert_eq!(
            found,
            [
                "MEM-9:net /VREF_B",
                "MEM-9:net /VREF_C",
                "MEM-9:net /VREF_H",
                "MEM-9:part U10|part U9",
                "MEM-9:part U14|part U15",
                "MEM-9:part U7|part U8",
            ],
            "{found:?}"
        );
    }
}
