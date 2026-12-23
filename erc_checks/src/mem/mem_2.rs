//! `MEM-2` DDR pin swap across bytes and other errors

use super::line_nets;
use super::mem_2_pins::{Role, Signal, address, drams, signal};
use crate::meta::*;
use crate::text::and_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_model::{PartId, PinId, Provenance};
use std::collections::BTreeMap;

pub struct Mem2;

static META: CheckMeta = CheckMeta {
    id: "MEM-2",
    category: "MEM",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// The address and bank pins that DDR3 and DDR4 modules exchange on every second rank, by number
const MIRRORED: [(&str, u8, u8); 5] = [
    ("A", 3, 4),
    ("A", 5, 6),
    ("A", 7, 8),
    ("A", 11, 13),
    ("BA", 0, 1),
];

/// A pin of a DRAM and the pin of the controller on the same line
struct Link<T> {
    dram: PinId,
    controller: PinId,
    /// What the names of the two say
    at_dram: T,
    at_controller: T,
}

impl Check for Mem2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each DDR memory against the controller on its lines, by the pin names of both: the data bits, the strobe and the
    /// mask of one byte have to be on one byte lane of the controller, the strobe's positive line on the positive one,
    /// and address and bank lines on the same number. Bits exchanged inside a byte and whole bytes exchanged are
    /// allowed.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for dram in drams(cx) {
            let data = links(cx, dram, &signal);
            out.extend(mixed_lanes(cx, dram, &data));
            out.extend(crossed_strobes(cx, dram, &data));
            out.extend(moved_address(cx, dram, &links(cx, dram, &address)));
        }
        out
    }
}

/// The pins of a memory that `read` knows, each with the one pin of an MCU, SoC or FPGA on its line that it knows too
fn links<T>(cx: &Ctx, dram: PartId, read: &dyn Fn(&str, bool) -> Option<T>) -> Vec<Link<T>> {
    let b = cx.board();
    let mut out = Vec::new();
    for pin in &b.part(dram).pins {
        let Some(at_dram) = read(&b.pin(*pin).name, true) else {
            continue;
        };
        let Some(net) = connected(cx, *pin).filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        let mut hosts = line_nets(cx, net)
            .into_iter()
            .flat_map(|net| net_pins(b, net))
            .filter(|p| {
                let part = b.pin(*p).part;
                cx.fitted(part) && cx.classes().get(part).is_programmable()
            })
            .filter_map(|p| Some((p, read(&b.pin(p).name, false)?)));
        if let Some((controller, at_controller)) = hosts.next()
            && hosts.next().is_none()
        {
            out.push(Link {
                dram: *pin,
                controller,
                at_dram,
                at_controller,
            });
        }
    }
    out
}

/// The pins that are on another byte lane of the controller than the rest of their byte
fn mixed_lanes(cx: &Ctx, dram: PartId, links: &[Link<Signal>]) -> Option<Finding> {
    let mut bytes: BTreeMap<u8, Vec<&Link<Signal>>> = BTreeMap::new();
    for link in links {
        bytes.entry(link.at_dram.lane).or_default().push(link);
    }
    let mut wrong: Vec<(&Link<Signal>, u8)> = Vec::new();
    for byte in bytes.values() {
        let mut votes: BTreeMap<u8, usize> = BTreeMap::new();
        for link in byte {
            // The strobe decides between two halves of a byte
            let weight = if link.at_dram.role == Role::Strobe {
                3
            } else {
                2
            };
            *votes.entry(link.at_controller.lane).or_default() += weight;
        }
        let Some((lane, _)) = votes.iter().max_by_key(|(_, votes)| **votes) else {
            continue;
        };
        let away = byte.iter().filter(|link| link.at_controller.lane != *lane);
        wrong.extend(away.map(|link| (*link, *lane)));
    }
    let ways: Vec<String> = wrong
        .iter()
        .map(|(link, lane)| {
            format!(
                "{} is on {}, byte {}, and its byte on byte {lane}",
                shown(cx, link.dram),
                shown(cx, link.controller),
                link.at_controller.lane
            )
        })
        .collect();
    let links = wrong.iter().map(|(link, _)| *link).collect::<Vec<_>>();
    (!wrong.is_empty()).then(|| {
        finding(
            cx,
            dram,
            &links,
            format!(
                "data lines on another byte lane than their strobe: {}; the controller samples them with the wrong strobe",
                and_list(&ways)
            ),
            "every data bit and mask on the byte lane of its strobe; exchange bits only inside a byte",
        )
    })
}

/// The strobes whose positive line is on the negative line of the controller
fn crossed_strobes(cx: &Ctx, dram: PartId, links: &[Link<Signal>]) -> Option<Finding> {
    let wrong: Vec<&Link<Signal>> = links
        .iter()
        .filter(|link| link.at_dram.role == Role::Strobe && link.at_controller.role == Role::Strobe)
        .filter(|link| {
            link.at_dram
                .lane_is_paired(links.iter().map(|l| &l.at_dram))
        })
        .filter(|link| {
            link.at_controller
                .lane_is_paired(links.iter().map(|l| &l.at_controller))
        })
        .filter(|link| link.at_dram.negative != link.at_controller.negative)
        .collect();
    let ways: Vec<String> = wrong.iter().map(|link| way(cx, link)).collect();
    (!wrong.is_empty()).then(|| {
        finding(
            cx,
            dram,
            &wrong,
            format!(
                "the two lines of a strobe are exchanged: {}; data is sampled half a clock off",
                and_list(&ways)
            ),
            "the positive line of the strobe on the positive pin at both ends",
        )
    })
}

/// The address and bank pins on a line of another number, the exchanges of a mirrored rank left out
fn moved_address(
    cx: &Ctx,
    dram: PartId,
    links: &[Link<Vec<(&'static str, u8)>>],
) -> Option<Finding> {
    let mirrored = |a: (&str, u8), b: (&str, u8)| {
        MIRRORED.iter().any(|(name, one, other)| {
            a.0 == *name
                && b.0 == *name
                && ((a.1, b.1) == (*one, *other) || (a.1, b.1) == (*other, *one))
        })
    };
    let wrong: Vec<_> = links
        .iter()
        .filter(|link| {
            !link.at_dram.iter().any(|a| {
                link.at_controller
                    .iter()
                    .any(|b| a == b || mirrored(*a, *b))
            })
        })
        .collect();
    let ways: Vec<String> = wrong.iter().map(|link| way(cx, link)).collect();
    (!wrong.is_empty()).then(|| {
        finding(
            cx,
            dram,
            &wrong,
            format!(
                "address or bank lines are exchanged: {}; mode registers are written over these lines, so the memory gets a wrong setup",
                and_list(&ways)
            ),
            "every address and bank line on the pin of its own number",
        )
    })
}

/// `U2.3 DQ3`
fn shown(cx: &Ctx, pin: PinId) -> String {
    let b = cx.board();
    format!("{} {}", b.pin_name(pin), b.pin(pin).name)
}

fn way<T>(cx: &Ctx, link: &Link<T>) -> String {
    format!(
        "{} is on {}",
        shown(cx, link.dram),
        shown(cx, link.controller)
    )
}

fn finding<T>(cx: &Ctx, dram: PartId, links: &[&Link<T>], what: String, fix: &str) -> Finding {
    let b = cx.board();
    cx.finding(&META)
        .part(dram)
        .pins(links.iter().map(|link| link.dram))
        .related_pins(links.iter().map(|link| link.controller))
        .related_parts(links.iter().map(|link| b.pin(link.controller).part))
        .message(format!("DRAM {}: {what}", b.part(dram).designator))
        .fact(
            "functions",
            "bytes, strobes and address numbers",
            Provenance::Derived {
                rule: "the pin names of the memory and of the controller".into(),
            },
        )
        .fix(fix)
        .build()
}

inventory::submit!(Registered(&Mem2));

#[cfg(test)]
mod tests {
    #[test]
    fn lanes_and_addresses() {
        // Right: U2 with bits exchanged inside a byte and its two bytes exchanged, and A3 with A4 as on a mirrored rank, U14
        // with bits exchanged inside a byte. U10 and U12 have all three faults, on controllers whose pins are named
        // DDR_D0 and DDR_DQSN0, and SDQ0, SA0 and SBA0
        let found = crate::testing::fingerprints(&super::Mem2, "mem-2_byte_lanes");
        assert_eq!(
            found,
            [
                "MEM-2:part U10|pin U10.12|pin U10.4",
                "MEM-2:part U10|pin U10.17|pin U10.18",
                "MEM-2:part U10|pin U10.24|pin U10.25",
                "MEM-2:part U12|pin U12.12|pin U12.4",
                "MEM-2:part U12|pin U12.17|pin U12.18",
                "MEM-2:part U12|pin U12.24|pin U12.25",
                "MEM-2:part U4|pin U4.12|pin U4.4",
                "MEM-2:part U6|pin U6.17|pin U6.18",
                "MEM-2:part U8|pin U8.23|pin U8.24",
            ],
            "{found:?}"
        );
    }
}
