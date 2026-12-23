//! `CONN-5` High speed on a connector: a ground for each pair

use super::conn_18_rows::{Contact, Rows, own_pinout};
use super::{connectors, contacts, position};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::{is_high_speed_lane, is_mipi_lane};
use erc_analysis::names::pair_halves;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Conn5;

static META: CheckMeta = CheckMeta {
    id: "CONN-5",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[Param {
        name: "min_speed",
        default: 20e6,
        unit: "Hz",
        doc: "a net whose stated speed is at least this needs a ground beside it",
        choices: &[],
    }],
};

impl Check for Conn5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connectors whose pinout the designer chose and whose rows are known: a multi-gigabit or MIPI pair, or a net
    /// with a stated speed of `min_speed` or more, with no ground on a contact beside it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        connectors(cx)
            .into_iter()
            .filter(|part| own_pinout(cx, *part))
            .filter_map(|part| {
                let rows = Rows::of(cx, part)?;
                let contacts = contacts(cx, part);
                let far: Vec<Vec<Contact>> = fast_lines(cx, &contacts)
                    .into_iter()
                    .filter(|line| !has_ground(cx, rows, &contacts, line))
                    .collect();
                (!far.is_empty()).then(|| finding(cx, part, &far))
            })
            .collect()
    }
}

/// The contacts of each fast pair, then of each fast net that is in no pair
fn fast_lines(cx: &Ctx, contacts: &[Contact]) -> Vec<Vec<Contact>> {
    let b = cx.board();
    let signals: BTreeSet<NetId> = contacts
        .iter()
        .map(|(_, net)| *net)
        .filter(|net| !cx.power().is_power_net(*net))
        .collect();
    let signals: Vec<NetId> = signals.into_iter().collect();
    let names: Vec<&str> = signals.iter().map(|n| b.net(*n).name.as_str()).collect();
    let mut lines: Vec<Vec<NetId>> = Vec::new();
    let mut paired = BTreeSet::new();
    for pair in pair_halves(&names).0 {
        let nets = vec![signals[pair.pos], signals[pair.neg]];
        paired.extend(nets.iter().copied());
        if nets
            .iter()
            .any(|n| is_lane(cx, *n) || is_stated_fast(cx, *n))
        {
            lines.push(nets);
        }
    }
    let alone = signals
        .iter()
        .filter(|n| !paired.contains(*n) && is_stated_fast(cx, **n));
    lines.extend(alone.map(|n| vec![*n]));
    lines
        .into_iter()
        .map(|nets| {
            contacts
                .iter()
                .copied()
                .filter(|(_, net)| nets.contains(net))
                .collect()
        })
        .collect()
}

/// Whether a net is a line of a multi-gigabit or MIPI lane, by its name or the name of an IC's pin on it
fn is_lane(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let lane = |name: &str| is_high_speed_lane(name) || is_mipi_lane(name);
    lane(&b.net(net).name)
        || net_pins(b, net)
            .map(|p| b.pin(p))
            .any(|p| cx.classes().get(p.part).is_ic() && lane(&p.name))
}

fn is_stated_fast(cx: &Ctx, net: NetId) -> bool {
    let least = cx.param(&META, "min_speed");
    cx.project_net(net)
        .and_then(|facts| facts.speed)
        .is_some_and(|speed| speed >= least)
}

/// Whether a contact of the line has a ground beside it: in its row, across the rows, or next in number, which is
/// the next conductor of a ribbon cable
fn has_ground(cx: &Ctx, rows: Rows, contacts: &[Contact], line: &[Contact]) -> bool {
    let ground = |contact: &Contact| cx.power().is_ground(contact.1);
    let beside = rows
        .neighbours(cx, contacts)
        .into_iter()
        .any(|(x, y)| (line.contains(&x) && ground(&y)) || (line.contains(&y) && ground(&x)));
    beside
        || line.iter().any(|(pin, _)| {
            contacts.iter().any(|other| {
                let next = position(cx, *pin)
                    .zip(position(cx, other.0))
                    .is_some_and(|(p, q)| p.abs_diff(q) == 1);
                next && ground(other)
            })
        })
}

fn finding(cx: &Ctx, part: PartId, lines: &[Vec<Contact>]) -> Finding {
    let b = cx.board();
    let list: Vec<String> = lines
        .iter()
        .map(|line| {
            let on: Vec<String> = line
                .iter()
                .map(|(pin, net)| format!("{} on pin {}", b.net(*net).name, b.pin(*pin).number))
                .collect();
            and_list(&on)
        })
        .collect();
    let mut finding = cx
        .finding(&META)
        .part(part)
        .nets(lines.iter().flatten().map(|(_, net)| *net))
        .related_pins(lines.iter().flatten().map(|(pin, _)| *pin))
        .message(format!(
            "connector {} has no ground beside {}: the return current takes a wide loop, which couples into the neighbours and radiates",
            b.part(part).designator,
            list.join("; ")
        ));
    let nets: BTreeSet<NetId> = lines.iter().flatten().map(|(_, net)| *net).collect();
    for net in nets {
        if let Some(speed) = cx.project_net(net).and_then(|facts| facts.speed) {
            let name = &b.net(net).name;
            finding = finding.fact(
                format!("{name} speed"),
                format_si(speed, Unit::Hertz),
                Provenance::ProjectFile {
                    file: cx.config().file.clone().unwrap_or_default(),
                    key: format!("nets.{}.speed", toml_key(name)),
                },
            );
        }
    }
    finding
        .fix("ground, pair, ground, pair, ground; for a single fast line a ground on the next contact")
        .build()
}

inventory::submit!(Registered(&Conn5));

#[cfg(test)]
mod tests {
    #[test]
    fn ground_beside_each_pair() {
        // The second pair of J1 has no ground beside it, nor has the clock on J3. Right or not judged: J2 with a
        // ground for each pair, J4 with one next in its row of two, and the slow lines of J5
        let found = crate::testing::fingerprints(&super::Conn5, "conn-5_ground_per_pair");
        assert_eq!(
            found,
            [
                "CONN-5:net /DSI_D1_N|net /DSI_D1_P|part J1",
                "CONN-5:net /SCK|part J3",
            ],
            "{found:?}"
        );
    }
}
