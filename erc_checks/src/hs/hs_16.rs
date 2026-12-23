//! `HS-16` Reference clock coupling vs receiver type

use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::{ClockOutputs, ClockStandard};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Hs16;

static META: CheckMeta = CheckMeta {
    id: "HS-16",
    category: "HS",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "max_termination",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistor to ground that counts as the termination of an HCSL line",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 47.0,
            unit: "ohm",
            doc: "the largest resistor in series with a line that the line is followed through",
            choices: &[],
        },
    ],
};

/// What a clock line leads to on its DC path: over resistors, beads and ties, no capacitor
struct Line {
    pin: PinId,
    /// Its nets, the ones behind a coupling capacitor included
    nets: BTreeSet<NetId>,
    /// The resistors from the DC part of the line to a ground, with their resistance
    to_ground: Vec<(PartId, Option<f64>)>,
    /// The DC part has a resistor to a rail
    to_rail: bool,
    /// The parts other than passives on the line, the clock part left out
    ends: BTreeSet<PartId>,
}

impl Check for Hs16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The differential clock outputs of the part data, in use: an HCSL line needs a small resistor to ground, an LVPECL
    /// line one to ground or to a rail, and a low-power HCSL line must have none to ground. A line that reaches a
    /// connector or an FPGA may be terminated there: only the resistor too many is reported.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let Some(clock) = &entry.data.clock_outputs else {
                continue;
            };
            if !cx.fitted(*part) {
                continue;
            }
            // One name at a time: a list gives only the pins that agree best
            let pins: BTreeSet<PinId> = clock
                .pins
                .iter()
                .flat_map(|name| named_pins(cx.view(), *part, std::slice::from_ref(name)))
                .collect();
            let lines: Vec<Line> = pins
                .into_iter()
                .filter_map(|pin| line(cx, *part, pin))
                .collect();
            let wrong: Vec<&Line> = lines
                .iter()
                .filter(|line| is_wrong(cx, clock.standard, line))
                .collect();
            if !wrong.is_empty() {
                out.push(finding(cx, *part, clock, &wrong));
            }
        }
        out
    }
}

/// The line of an output that leads to a receiver or a connector; `None` for an unused one
fn line(cx: &Ctx, clock: PartId, pin: PinId) -> Option<Line> {
    let b = cx.board();
    let start = connected(cx, pin).filter(|net| !cx.power().is_power_net(*net))?;
    let mut line = Line {
        pin,
        nets: BTreeSet::new(),
        to_ground: Vec::new(),
        to_rail: false,
        ends: BTreeSet::new(),
    };
    // Each net with whether it is on the DC path from the output
    let mut open = vec![(start, true)];
    while let Some((net, dc)) = open.pop() {
        if !line.nets.insert(net) {
            continue;
        }
        let parts = net_pins(b, net).map(|p| b.pin(p).part);
        line.ends.extend(parts.filter(|part| {
            let class = cx.classes().get(*part);
            let ends = class.is_ic() || class.is_connector() || class == PartClass::Mated;
            *part != clock && cx.fitted(*part) && ends
        }));
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            let ohms = match edge.element {
                Element::Resistor(ohms) => ohms,
                Element::Ferrite | Element::Short | Element::Inductor => Some(0.0),
                Element::Capacitor(_) if !cx.power().is_power_net(far) => {
                    open.push((far, false));
                    continue;
                }
                _ => continue,
            };
            if cx.power().is_ground(far) {
                if dc {
                    line.to_ground.push((edge.part, ohms));
                }
            } else if cx.power().is_rail(far) {
                line.to_rail |= dc;
            } else if ohms.is_none_or(|ohms| ohms <= cx.param(&META, "max_series"))
                && !joins_lines(cx, clock, start, far)
            {
                open.push((far, dc));
            }
        }
    }
    (!line.ends.is_empty()).then_some(line)
}

/// Whether `far` is the net of another pin of the clock part: a resistor between the two lines of a pair
fn joins_lines(cx: &Ctx, clock: PartId, start: NetId, far: NetId) -> bool {
    let b = cx.board();
    far != start && net_pins(b, far).any(|p| b.pin(p).part == clock)
}

fn is_wrong(cx: &Ctx, standard: ClockStandard, line: &Line) -> bool {
    let ends_elsewhere = line.ends.iter().any(|part| {
        let class = cx.classes().get(*part);
        class.is_connector() || matches!(class, PartClass::Fpga | PartClass::Mated)
    });
    match standard {
        ClockStandard::Hcsl => {
            // A resistor whose value does not read may be the right one
            let unread = line.to_ground.iter().any(|(_, ohms)| ohms.is_none());
            !ends_elsewhere && !unread && small_to_ground(cx, line).is_empty()
        }
        ClockStandard::LowPowerHcsl => !small_to_ground(cx, line).is_empty(),
        ClockStandard::Lvpecl => !ends_elsewhere && line.to_ground.is_empty() && !line.to_rail,
    }
}

/// The resistors to ground that load a line
fn small_to_ground(cx: &Ctx, line: &Line) -> Vec<PartId> {
    let ohms_max = cx.param(&META, "max_termination");
    line.to_ground
        .iter()
        .filter(|(_, ohms)| ohms.is_some_and(|ohms| ohms <= ohms_max))
        .map(|(part, _)| *part)
        .collect()
}

fn finding(cx: &Ctx, part: PartId, clock: &ClockOutputs, lines: &[&Line]) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = lines.iter().map(|line| line.pin).collect();
    let ends: BTreeSet<PartId> = lines.iter().flat_map(|l| l.ends.iter().copied()).collect();
    let loads: BTreeSet<PartId> = lines
        .iter()
        .flat_map(|line| small_to_ground(cx, line))
        .collect();
    let large: BTreeSet<PartId> = lines
        .iter()
        .flat_map(|line| line.to_ground.iter().map(|(part, _)| *part))
        .collect();
    let hcsl = clock.standard == ClockStandard::Hcsl;
    let (standard, what, fix) = match clock.standard {
        ClockStandard::Hcsl => (
            "HCSL",
            if large.is_empty() {
                "without a resistor to ground on the lines the outputs, which are current sources, have no swing".to_string()
            } else {
                format!(
                    "{} to ground are too large to terminate the lines, and the outputs are current sources that need about 50 Ω for their swing",
                    designators(cx, large.iter().copied())
                )
            },
            "a resistor of about 50 Ω to ground on each line, with the series resistors of the clock part's datasheet",
        ),
        ClockStandard::LowPowerHcsl => (
            "low-power HCSL",
            format!(
                "{} to ground only load the outputs, which drive both ways, and reduce the swing",
                designators(cx, loads.iter().copied())
            ),
            "remove the resistors to ground; this kind of output needs series resistors at most",
        ),
        ClockStandard::Lvpecl => (
            "LVPECL",
            "without a resistor to a lower voltage on the lines the outputs, which are emitter followers, cannot pull down".to_string(),
            "a bias on each line before any capacitor: 50 Ω to 2 V below the supply, or the resistors to ground of the clock part's datasheet",
        ),
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .pins(pins.iter().copied())
        .related_parts(ends.iter().copied())
        .message(format!(
            "clock {} drives {} from its {standard} outputs {}: {what}",
            b.part(part).designator,
            designators(cx, ends.iter().copied()),
            pin_list(cx, &pins)
        ))
        .fact(
            "output standard",
            standard,
            Provenance::Datasheet {
                doc: clock.doc.clone(),
            },
        );
    if clock.standard == ClockStandard::LowPowerHcsl {
        f = f
            .severity(Severity::Warning)
            .related_parts(loads.iter().copied());
    }
    if hcsl {
        f = f.related_parts(large.iter().copied());
    }
    if clock.standard == ClockStandard::LowPowerHcsl || (hcsl && !large.is_empty()) {
        f = f.fact(
            "max_termination",
            format_si(cx.param(&META, "max_termination"), Unit::Ohm),
            cx.param_source(&META, "max_termination"),
        );
    }
    f.fix(fix).build()
}

inventory::submit!(Registered(&Hs16));

#[cfg(test)]
mod tests {
    #[test]
    fn output_standards() {
        // Right: U1 (HCSL) with 33 Ω and 49.9 Ω on each line, U4 (low-power HCSL) straight, U7 (LVPECL) with 150 Ω to
        // ground before its capacitors. U13 (HCSL) has only 10 kΩ to ground
        let found = crate::testing::fingerprints(&super::Hs16, "hs-16_clock_outputs");
        assert_eq!(
            found,
            [
                "HS-16:part U13|pin U13.1|pin U13.2",
                "HS-16:part U3|pin U3.1|pin U3.2",
                "HS-16:part U5|pin U5.1|pin U5.2",
                "HS-16:part U8|pin U8.4|pin U8.5",
            ],
            "{found:?}"
        );
    }
}
