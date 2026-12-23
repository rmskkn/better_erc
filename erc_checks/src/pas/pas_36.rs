//! `PAS-36` Common-mode choke whose leakage inductance is too much for the bit rate of its pair

use crate::conn::protect::joined;
use crate::hs::is_choke;
use crate::hs::pair_links::usb_half;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;
use std::f64::consts::PI;

pub struct Pas36;

static META: CheckMeta = CheckMeta {
    id: "PAS-36",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &["HS-9"],
    params: &[
        Param {
            name: "pair_impedance",
            default: 100.0,
            unit: "ohm",
            doc: "the differential impedance of a pair, which sets the cut-off frequency with the leakage inductance",
            choices: &[],
        },
        Param {
            name: "series_max",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistance between a choke and the transceiver of its pair",
            choices: &[],
        },
    ],
};

/// The bit rate of a pair, and what states it
struct Rate {
    bits_per_second: f64,
    source: Provenance,
    /// The transceivers that state it; empty for the project file
    parts: BTreeSet<PartId>,
}

impl Check for Pas36 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each common-mode choke whose data gives the leakage inductance, on a pair of known bit rate: the cut-off
    /// frequency of the inductance between the driver and the load, both of the pair's impedance, is below half the bit
    /// rate, the fundamental of alternating bits
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let impedance = cx.param(&META, "pair_impedance");
        cx.view()
            .fitted_components()
            .filter(|part| is_choke(cx, *part))
            .filter_map(|part| {
                let figure = cx
                    .part_data()
                    .get(part)?
                    .data
                    .figures
                    .get("stray_inductance")?;
                let henries = figure.typ.or(figure.max).filter(|l| *l > 0.0)?;
                let rate = rate(cx, part)?;
                let cut_off = 2.0 * impedance / (2.0 * PI * henries);
                (cut_off < rate.bits_per_second / 2.0)
                    .then(|| finding(cx, part, (figure, henries), &rate, cut_off))
            })
            .collect()
    }
}

/// The nets at the windings of a choke, with those behind small series resistors
fn lines(cx: &Ctx, choke: PartId) -> BTreeSet<NetId> {
    let series_max = cx.param(&META, "series_max");
    part_nets(cx.board(), choke)
        .into_iter()
        .filter(|n| !cx.power().is_power_net(*n))
        .flat_map(|n| joined(cx, n, series_max).into_keys())
        .collect()
}

/// The highest bit rate the project states for a line of the choke; else that of a USB 2.0 port, the lowest of the
/// transceivers on it. `None` when one of them does not state it.
fn rate(cx: &Ctx, choke: PartId) -> Option<Rate> {
    let b = cx.board();
    let lines = lines(cx, choke);
    let stated = lines
        .iter()
        .filter_map(|n| cx.project_net(*n)?.speed)
        .reduce(f64::max);
    if let Some(bits_per_second) = stated {
        return Some(Rate {
            bits_per_second,
            source: Provenance::Derived {
                rule: "the speed the project file states for the line".into(),
            },
            parts: BTreeSet::new(),
        });
    }
    let transceivers: BTreeSet<PartId> = lines
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            cx.fitted(part) && cx.classes().get(part).is_ic() && usb_half(cx, *pin).is_some()
        })
        .map(|pin| b.pin(pin).part)
        .collect();
    let mut slowest: Option<Rate> = None;
    for part in &transceivers {
        let figure = cx.part_data().get(*part)?.data.figures.get("usb_rate")?;
        let bits_per_second = figure.max?;
        if slowest
            .as_ref()
            .is_none_or(|s| bits_per_second < s.bits_per_second)
        {
            slowest = Some(Rate {
                bits_per_second,
                source: Provenance::Datasheet {
                    doc: figure.doc.clone(),
                },
                parts: transceivers.clone(),
            });
        }
    }
    slowest
}

fn finding(
    cx: &Ctx,
    choke: PartId,
    (figure, henries): (&Figure, f64),
    rate: &Rate,
    cut_off: f64,
) -> Finding {
    let b = cx.board();
    let name = &b.part(choke).designator;
    let nets: Vec<NetId> = part_nets(b, choke).into_iter().collect();
    let leakage = format_si(henries, Unit::Henry);
    let megabits = format!("{} Mbit/s", rate.bits_per_second / 1e6);
    cx.finding(&META)
        .part(choke)
        .related_nets(nets)
        .related_parts(rate.parts.iter().copied())
        .message(format!(
            "common-mode choke {name} puts {leakage} of leakage inductance in a pair for {megabits}: it cuts the signal off from {}, and half the bit rate has to pass",
            format_si(cut_off, Unit::Hertz),
        ))
        .fact(
            "leakage inductance",
            &leakage,
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        )
        .fact("bit rate", &megabits, rate.source.clone())
        .input("leakage inductance", &leakage)
        .input("bit rate", &megabits)
        .fix("a common-mode choke that its datasheet specifies for this interface")
        .build()
}

inventory::submit!(Registered(&Pas36));

#[cfg(test)]
mod tests {
    #[test]
    fn choke_for_a_slow_bus() {
        // L1 (51 µH type) on the port of the high-speed transceiver U1, L4 (100 µH type) by the speed the project states.
        // Right: L2 (on CAN at 5 Mbit/s), L3 (no data), L5 (11 µH type at 480 Mbit/s: it passes 637 MHz), L6 (22 µH type:
        // 398 MHz)
        let found = crate::testing::fingerprints(&super::Pas36, "pas-36_choke_for_a_slow_bus");
        assert_eq!(found, ["PAS-36:part L1", "PAS-36:part L4"], "{found:?}");
    }
}
