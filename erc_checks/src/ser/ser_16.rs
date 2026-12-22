//! `SER-16` CAN FD data rate above the transceiver's class

use super::bus_transceiver::{can_lines, can_transceivers, wired};
use super::can_links;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser16;

static META: CheckMeta = CheckMeta {
    id: "SER-16",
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
        Need::Project("nets.speed"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_series",
        default: 47.0,
        unit: "ohm",
        doc: "the largest resistor in series with a line that the line is followed through",
        choices: &[],
    }],
};

impl Check for Ser16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The highest speed the project states for a net of a CAN transceiver's bus lines, TXD or RXD, against the bit
    /// rate its datasheet specifies it for. A transceiver without that figure is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let series_max = cx.param(&META, "max_series");
        let mut logic: BTreeMap<PartId, BTreeSet<NetId>> = BTreeMap::new();
        for line in can_links::can_lines(cx) {
            let net = cx.board().pin(line.pin).net;
            logic.entry(line.transceiver).or_default().extend(net);
        }
        can_transceivers(cx)
            .into_iter()
            .filter_map(|part| {
                let own = logic.get(&part).into_iter().flatten().copied();
                let nets: BTreeSet<NetId> = can_lines(cx, part)
                    .into_iter()
                    .flatten()
                    .chain(own)
                    .filter(|n| !cx.power().is_power_net(*n))
                    .flat_map(|n| wired(cx, n, series_max))
                    .collect();
                judge(cx, part, &nets)
            })
            .collect()
    }
}

fn judge(cx: &Ctx, part: PartId, nets: &BTreeSet<NetId>) -> Option<Finding> {
    let b = cx.board();
    let entry = cx.part_data().get(part)?;
    let rated = entry.data.figures.get("data_rate_max")?.max?;
    let (net, speed) = nets
        .iter()
        .filter_map(|n| Some((*n, cx.project_net(*n)?.speed?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if speed <= rated {
        return None;
    }
    let reference = &b.part(part).designator;
    let name = &b.net(net).name;
    let stated = Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: format!("nets.{}.speed", toml_key(name)),
    };
    let data = Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    };
    Some(
        cx.finding(&META)
            .part(part)
            .related_nets([net])
            .message(format!(
                "CAN transceiver {reference} is specified up to {}, but {name} runs at {}: bit symmetry and loop delay are not guaranteed at that rate",
                bit_rate(rated),
                bit_rate(speed),
            ))
            .fact(format!("{name} speed"), bit_rate(speed), stated)
            .fact(format!("{reference} data rate"), bit_rate(rated), data)
            .input(format!("{name}.speed"), speed)
            .input(format!("{reference}.data_rate_max"), rated)
            .fix("a transceiver specified for the data rate of the bus, with its full part number in the BOM")
            .build(),
    )
}

/// `5 Mbit/s`
fn bit_rate(hertz: f64) -> String {
    format_si(hertz, Unit::Hertz).replace("Hz", "bit/s")
}

inventory::submit!(Registered(&Ser16));

#[cfg(test)]
mod tests {
    #[test]
    fn data_rates() {
        // Too slow: the 1 Mbit/s U1 and the 2 Mbit/s U2 on 5 Mbit/s buses, U5 by the speed of its TXD. Right: U3 of the
        // faster variant, U4 rated for 8 Mbit/s, U6 without a stated speed, U7 at 1 Mbit/s
        let found = crate::testing::fingerprints(&super::Ser16, "ser-16_can_fd_data_rate");
        assert_eq!(
            found,
            ["SER-16:part U1", "SER-16:part U2", "SER-16:part U5"],
            "{found:?}"
        );
    }
}
