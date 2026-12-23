//! `DRV-8` Flyback without feedback and no resistive or zener load on output

use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Drv8;

static META: CheckMeta = CheckMeta {
    id: "DRV-8",
    category: "DRV",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "load_share_min",
        default: 0.9,
        unit: "",
        doc: "the least share of the converter's minimum load that resistors on its output must take",
        choices: &[],
    }],
};

/// The way from an output through parts in series
struct Branch {
    net: NetId,
    ohms: f64,
    parts: Vec<PartId>,
}

/// What the resistors from an output to ground take
#[derive(Default)]
struct Load {
    resistors: BTreeSet<PartId>,
    amps: f64,
}

impl Check for Drv8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The converters whose data gives a minimum load, with the rail they make: at their own output pin, or behind
    /// the transformer on their switching node and its rectifier. A zener or resistors from the rail to ground hold
    /// its voltage; a rail that only feeds regulators is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let tree = cx.power_tree();
        tree.converters
            .iter()
            .filter(|c| tree.of_part(c.part).count() == 1)
            .filter_map(|c| judge(cx, c))
            .collect()
    }
}

fn judge(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let entry = cx.part_data().get(c.part)?;
    let share = entry.data.figures.get("load_min")?;
    let share_min = share.max?;
    let output = output(cx, c)?;
    let rail: BTreeSet<NetId> = cx
        .feeds()
        .region([output], &joined)
        .into_keys()
        .filter(|net| !cx.power().is_ground(*net))
        .collect();
    if clamped(cx, &rail) || feeds_regulators_only(cx, &rail) {
        return None;
    }
    let load = load(cx, &rail)?;
    let rated = entry.data.figures.get("iout_max").and_then(|f| f.max);
    let needed = rated.map(|amps| amps * share_min);
    let enough = match needed {
        Some(amps) => load.amps >= amps * cx.param(&META, "load_share_min"),
        None => !load.resistors.is_empty(),
    };
    if enough {
        return None;
    }
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let name = &b.net(output).name;
    let percent = format!("{} %", (share_min * 1000.0).round() / 10.0);
    let least = needed.map_or_else(
        || format!("{percent} of its full output"),
        |amps| {
            format!(
                "{}, {percent} of its full output",
                format_si(amps, Unit::Ampere)
            )
        },
    );
    let have = if load.resistors.is_empty() {
        "no resistor or zener to ground loads it".to_owned()
    } else {
        format!(
            "{} take only {}",
            designators(cx, load.resistors.iter().copied()),
            format_si(load.amps, Unit::Ampere)
        )
    };
    let source = |doc: &str| Provenance::Datasheet {
        doc: doc.to_owned(),
    };
    // A module with its transformer inside only leaves its stated accuracy; a flyback's output keeps climbing
    let module = b
        .part(c.part)
        .pins
        .iter()
        .any(|p| b.pin(*p).net == Some(output));
    let mut f = cx
        .finding(&META)
        .part(c.part)
        .net(output)
        .related_parts(load.resistors.iter().copied())
        .message(format!(
            "{who} makes {name} without feedback from it and needs a load of {least}, but {have}: the voltage rises when the parts on the rail draw little"
        ))
        .fact(format!("{who} minimum load"), &percent, source(&share.doc))
        .input("minimum load", share_min)
        .input("resistor load", load.amps);
    if let Some(amps) = rated
        && let Some(figure) = entry.data.figures.get("iout_max")
    {
        f = f
            .fact(
                format!("{who} rated output current"),
                format_si(amps, Unit::Ampere),
                source(&figure.doc),
            )
            .input("rated current", amps);
    }
    if module {
        f = f.severity(Severity::Warning);
    }
    Some(
        f.fix("a resistor to ground that takes the minimum load, or a zener diode a little above the output voltage")
            .build(),
    )
}

/// Whether a link carries the output's voltage on without a drop
fn joined(link: &Link) -> bool {
    matches!(
        link.kind,
        LinkKind::Ferrite | LinkKind::Inductor | LinkKind::Fuse
    ) || link.kind != LinkKind::Jumper && link.transparent()
}

/// The rail a converter makes: behind the rectifier of the transformer on its switching node, else its own output.
/// `None` for a transformer with several rectified windings, which share the load.
fn output(cx: &Ctx, c: &Converter) -> Option<NetId> {
    let b = cx.board();
    let Some(node) = c.switch_node else {
        return c.output;
    };
    let transformers: BTreeSet<PartId> = net_pins(b, node)
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part) == PartClass::Transformer)
        .collect();
    if transformers.is_empty() {
        return c.output;
    }
    let primary: BTreeSet<NetId> = c.inputs.iter().copied().chain([node]).collect();
    let rectified: BTreeSet<NetId> = transformers
        .into_iter()
        .flat_map(|part| part_nets(b, part))
        .filter(|net| !primary.contains(net) && !cx.power().is_ground(*net))
        .flat_map(|net| {
            cx.conduction()
                .edges_at(net)
                .filter(move |e| e.element == Element::Diode && e.a == net)
                .map(|e| e.b)
        })
        .filter(|net| !primary.contains(net) && !cx.power().is_ground(*net))
        .collect();
    let mut rails = rectified.into_iter();
    rails.next().filter(|_| rails.next().is_none())
}

/// Whether a zener or TVS holds the rail against a ground
fn clamped(cx: &Ctx, rail: &BTreeSet<NetId>) -> bool {
    rail.iter().any(|net| {
        cx.conduction().edges_at(*net).any(|e| match e.element {
            Element::Zener => e.b == *net && cx.power().is_ground(e.a),
            Element::Clamp => cx.power().is_ground(e.far(*net)),
            _ => false,
        })
    })
}

/// Whether every part that takes its supply from the rail is a regulator: what is behind one does not see the rise
fn feeds_regulators_only(cx: &Ctx, rail: &BTreeSet<NetId>) -> bool {
    let tree = cx.power_tree();
    let loads: BTreeSet<PartId> = rail
        .iter()
        .filter_map(|net| tree.loads.get(net))
        .flatten()
        .map(|pin| cx.board().pin(*pin).part)
        .collect();
    !loads.is_empty()
        && loads
            .iter()
            .all(|part| tree.of_part(*part).next().is_some())
}

/// What the resistors from the rail to ground take, LEDs in series counted as if they dropped nothing. `None` when
/// a value or the rail's voltage is not known, or a winding ties the rail to ground.
fn load(cx: &Ctx, rail: &BTreeSet<NetId>) -> Option<Load> {
    let parts_max = Limits::default().parts_max;
    let mut load = Load::default();
    let mut open: Vec<Branch> = rail
        .iter()
        .map(|net| Branch {
            net: *net,
            ohms: 0.0,
            parts: Vec::new(),
        })
        .collect();
    while let Some(branch) = open.pop() {
        for edge in cx.conduction().edges_at(branch.net) {
            let far = edge.far(branch.net);
            let onward = edge.passes(branch.net, Mode::Dc)
                && !branch.parts.contains(&edge.part)
                && !rail.contains(&far);
            if !onward {
                continue;
            }
            let ohms = match edge.element {
                Element::Resistor(ohms) => branch.ohms + ohms?,
                _ => branch.ohms,
            };
            let mut parts = branch.parts.clone();
            parts.push(edge.part);
            if cx.power().is_ground(far) {
                if ohms <= 0.0 {
                    return None;
                }
                let volts = rail.iter().find_map(|n| cx.power_tree().volts(*n))?;
                load.amps += volts.abs() / ohms;
                let resistor = |part: &PartId| cx.classes().get(*part).is_resistor();
                load.resistors.extend(parts.into_iter().filter(resistor));
            } else if !cx.power().is_power_net(far) && parts.len() < parts_max {
                open.push(Branch {
                    net: far,
                    ohms,
                    parts,
                });
            }
        }
    }
    Some(load)
}

inventory::submit!(Registered(&Drv8));

#[cfg(test)]
mod tests {
    #[test]
    fn outputs_without_a_minimum_load() {
        // Nothing loads the output of the module U1 and of the flyback converter U2; R3 takes 0.5 mA of the 20 mA
        // that U3 needs. Right or not judged: U4 (R4 takes 22.7 mA), U5 (the zener D2), U6 (feeds the regulator U7
        // alone)
        let found = crate::testing::fingerprints(&super::Drv8, "drv-8_minimum_load");
        assert_eq!(
            found,
            [
                "DRV-8:net +5V_A|part U1",
                "DRV-8:net +5V_B|part U2",
                "DRV-8:net +5V_C|part U3"
            ],
            "{found:?}"
        );
    }
}
