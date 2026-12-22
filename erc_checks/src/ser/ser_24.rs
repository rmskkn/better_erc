//! `SER-24` RS-485 unit-load budget exceeded

use super::bus_termination::{Bus, Ohms, buses};
use super::bus_transceiver::{rs485_lines, rs485_transceivers};
use super::ser_10::pulls;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::{PartId, Provenance};

pub struct Ser24;

static META: CheckMeta = CheckMeta {
    id: "SER-24",
    category: "SER",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
        Need::Project("connectors.bus_nodes"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "budget",
            default: 32.0,
            unit: "UL",
            doc: "the unit loads a driver on the bus must drive",
            choices: &[],
        },
        Param {
            name: "unit_load",
            default: 10556.0,
            unit: "ohm",
            doc: "the resistance to a rail or ground that loads a line as one unit load: 19 V over 1.8 mA, the slope of the standard's input current from -7 V to 12 V",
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

/// The node count the project states for a connector of the bus
struct Nodes {
    connector: PartId,
    count: u32,
}

/// The load of one transceiver by its data
struct Load {
    part: PartId,
    units: f64,
    source: Provenance,
}

impl Check for Ser24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The unit loads on a bus whose node count the project states: the transceivers of this board, the other nodes
    /// with one transceiver each like the lightest here, and the bias resistors of this board. A switched bias and one
    /// whose value does not read are not counted; a transceiver without its load in the data leaves the bus alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        // The range of a termination plays no part here
        let ohms = Ohms {
            min: 0.0,
            max: 0.0,
            series_max: cx.param(&META, "max_series"),
        };
        buses(cx, rs485_transceivers(cx), rs485_lines, ohms)
            .iter()
            .filter_map(|bus| judge(cx, bus))
            .collect()
    }
}

/// The largest node count stated for a connector of the bus; a bus with connectors and no statement is noted
fn nodes(cx: &Ctx, bus: &Bus) -> Option<Nodes> {
    let b = cx.board();
    let stated = bus
        .connectors
        .iter()
        .filter_map(|c| {
            let facts = cx.config().connectors.get(&b.part(*c).designator)?;
            Some(Nodes {
                connector: *c,
                count: facts.bus_nodes?,
            })
        })
        .max_by_key(|n| n.count);
    if let (None, Some(first)) = (&stated, bus.connectors.first()) {
        cx.note(format!(
            "{}: the project file does not say how many nodes the bus on {1} has: set `connectors.{1}.bus_nodes`",
            META.id,
            b.part(*first).designator
        ));
    }
    stated
}

/// The load of each transceiver here; `None` when the data of one does not give it
fn loads(cx: &Ctx, bus: &Bus) -> Option<Vec<Load>> {
    bus.transceivers
        .iter()
        .map(|part| {
            let entry = cx.part_data().get(*part)?;
            Some(Load {
                part: *part,
                units: entry.data.figures.get("unit_load")?.max?,
                source: Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                },
            })
        })
        .collect()
}

/// The unit loads of the bias resistors on the line they load more, with these resistors
fn bias(cx: &Ctx, bus: &Bus) -> (f64, Vec<PartId>) {
    let unit = cx.param(&META, "unit_load");
    [0, 1]
        .map(|line| {
            let pulls = pulls(cx, line, &bus.lines);
            let mut units = 0.0;
            let mut parts = Vec::new();
            for pull in pulls.up.iter().chain(&pulls.down) {
                if let Some(ohms) = pull.ohms.filter(|r| *r > 0.0) {
                    units += unit / ohms;
                    parts.push(pull.part);
                }
            }
            (units, parts)
        })
        .into_iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or_default()
}

fn judge(cx: &Ctx, bus: &Bus) -> Option<Finding> {
    let nodes = nodes(cx, bus)?;
    let loads = loads(cx, bus)?;
    let lightest = loads.iter().map(|l| l.units).reduce(f64::min)?;
    let own: f64 = loads.iter().map(|l| l.units).sum();
    let others = f64::from(nodes.count.saturating_sub(1)) * lightest;
    let (bias, resistors) = bias(cx, bus);
    let budget = cx.param(&META, "budget");
    let total = own + others + bias;
    // A sum of fractions such as 256 × 0.125 may miss the whole number by a rounding error
    if total <= budget * (1.0 + 1e-9) {
        return None;
    }
    let reference = &cx.board().part(nodes.connector).designator;
    let transceivers = || bus.transceivers.iter().copied();
    let biased = if resistors.is_empty() {
        String::new()
    } else {
        format!(
            " and {} UL for the bias {}",
            units(bias),
            designators(cx, resistors.iter().copied())
        )
    };
    let key = format!("connectors.{}.bus_nodes", toml_key(reference));
    let stated = Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: key.clone(),
    };
    let mut finding = cx
        .finding(&META)
        .parts(transceivers())
        .part(nodes.connector)
        .related_parts(resistors)
        .related_nets(bus.lines.iter().flatten().copied())
        .message(format!(
            "RS-485 bus of {} on {reference}: {} UL for {} nodes{biased} make {} UL, over the {} UL a driver must drive",
            designators(cx, transceivers()),
            units(own + others),
            nodes.count,
            units(total),
            units(budget),
        ))
        .fact(format!("{reference} bus nodes"), nodes.count, stated)
        .input(key, nodes.count)
        .input("bias unit loads", units(bias));
    for load in loads {
        let name = format!("{} unit load", designators(cx, [load.part]));
        finding = finding
            .input(&*name, load.units)
            .fact(name, units(load.units), load.source);
    }
    if others > 0.0 {
        let rule = "the other nodes have a transceiver like the lightest on this board".to_owned();
        finding = finding.fact(
            "unit load of another node",
            units(lightest),
            Provenance::Assumed { rule },
        );
    }
    Some(
        finding
            .fix("transceivers of a lower unit load, a weaker bias or one at a single node of the bus, or a repeater that splits the bus")
            .build(),
    )
}

/// Unit loads to three decimals, without trailing zeros: `0.125`, `36.2`, `40`
fn units(load: f64) -> String {
    let text = format!("{load:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

inventory::submit!(Registered(&Ser24));

#[cfg(test)]
mod tests {
    #[test]
    fn unit_load_text() {
        assert_eq!(super::units(40.0), "40");
        assert_eq!(super::units(0.125), "0.125");
        assert_eq!(super::units(36.2), "36.2");
    }

    #[test]
    fn bus_loads() {
        // Over 32 UL: U1 with 40 nodes of 1 UL, U2 with 128 of 1/8 UL and a 523 Ω bias, U7 with 100 of 1/3 UL. Right: U3
        // without a bias, U4 with 32 nodes of 1 UL, U5 with 64 of 1/8 UL and the bias; U6 states no count
        let found = crate::testing::fingerprints(&super::Ser24, "ser-24_unit_loads");
        assert_eq!(
            found,
            [
                "SER-24:part J1|part U1",
                "SER-24:part J2|part U2",
                "SER-24:part J7|part U7",
            ],
            "{found:?}"
        );
    }
}
