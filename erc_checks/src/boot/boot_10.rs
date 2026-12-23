//! `BOOT-10` FPGA configuration pins floating or without the required pulls

use super::boot_pins::{Level, level};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::{ConfigPins, PartEntry, PullSide};
use erc_model::{PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Boot10;

static META: CheckMeta = CheckMeta {
    id: "BOOT-10",
    category: "BOOT",
    severity: Severity::Error,
    tier: Tier::Mid,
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
    params: &[],
};

impl Check for Boot10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The configuration pins the part data gives a rule for: one finding per part for the pins without the pull they
    /// need, one for those whose pull-down is too weak to read low
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let mut open = Vec::new();
            let mut weak = Vec::new();
            for group in &entry.data.config_pins {
                for pin in config_pins(cx, *part, &group.pins) {
                    if let Some(side) = group.pull.filter(|s| unheld(cx, pin, group, *s)) {
                        open.push((pin, side, group));
                    }
                    weak.extend(weak_pull_down(cx, pin, group));
                }
            }
            for side in [PullSide::Up, PullSide::Down] {
                let pins: Vec<(PinId, &ConfigPins)> = open
                    .iter()
                    .filter(|(_, s, _)| *s == side)
                    .map(|(pin, _, group)| (*pin, *group))
                    .collect();
                if !pins.is_empty() {
                    out.push(missing(cx, *part, entry, side, &pins));
                }
            }
            if !weak.is_empty() {
                out.push(too_weak(cx, *part, entry, &weak));
            }
        }
        out
    }
}

/// The pins of these names; a dual-purpose pin may carry its place before the name, as in `GPIOR_158_TEST_N`
fn config_pins(cx: &Ctx, part: PartId, names: &[String]) -> Vec<PinId> {
    let named = named_pins(cx.view(), part, names);
    if !named.is_empty() {
        return named;
    }
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|pin| {
            let own = b.pin(*pin).name.to_uppercase();
            names.iter().any(|name| {
                own.strip_suffix(&name.to_uppercase())
                    .is_some_and(|before| before.ends_with('_'))
            })
        })
        .collect()
}

/// What holds a pin; nothing for one without a net
fn held(cx: &Ctx, pin: PinId) -> Level {
    cx.board()
        .pin(pin)
        .net
        .map(|net| level(cx, net))
        .unwrap_or_default()
}

/// Whether nothing pulls a pin to its side and nothing else could: for an open-drain output of the FPGA, another IC
/// that only reads it does not count
fn unheld(cx: &Ctx, pin: PinId, group: &ConfigPins, side: PullSide) -> bool {
    let held = held(cx, pin);
    let pulled = match side {
        PullSide::Up => !held.up.is_empty(),
        PullSide::Down => !held.down.is_empty(),
    };
    let other = if group.open_drain {
        held.others(cx, pin).any(|p| {
            let class = cx.classes().get(cx.board().pin(p).part);
            class.is_connector() || class.is_diode()
        })
    } else {
        held.may_be_held(cx, pin)
    };
    !pulled && !other
}

/// A pull-down above what its pin reads low with
struct Weak<'a> {
    pin: PinId,
    parts: Vec<PartId>,
    ohms: f64,
    ohms_max: f64,
    group: &'a ConfigPins,
}

fn weak_pull_down<'a>(cx: &Ctx, pin: PinId, group: &'a ConfigPins) -> Option<Weak<'a>> {
    let ohms_max = group.pull_down_max?;
    let held = held(cx, pin);
    if !held.up.is_empty() || held.may_be_held(cx, pin) {
        return None;
    }
    let tie = Level::strongest(&held.down)?;
    let ohms = tie.ohms.filter(|ohms| *ohms > ohms_max)?;
    Some(Weak {
        pin,
        parts: tie.parts.clone(),
        ohms,
        ohms_max,
        group,
    })
}

fn source(entry: &PartEntry) -> Provenance {
    Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    }
}

fn missing(
    cx: &Ctx,
    part: PartId,
    entry: &PartEntry,
    side: PullSide,
    pins: &[(PinId, &ConfigPins)],
) -> Finding {
    let name = &cx.board().part(part).designator;
    let (pull, key) = match side {
        PullSide::Up => ("pull-up", "up"),
        PullSide::Down => ("pull-down", "down"),
    };
    let ids: Vec<PinId> = pins.iter().map(|(pin, _)| *pin).collect();
    let mut finding = cx
        .finding(&META)
        .part(part)
        .key(key)
        .related_pins(ids.iter().copied())
        .message(format!(
            "{name} has no external {pull} at {}, which its configuration guide asks for: the FPGA may not configure",
            pin_list(cx, &ids)
        ))
        .input("pull", pull);
    for (pin, group) in pins {
        finding = finding.fact(
            format!("{} rule", cx.board().pin_name(*pin)),
            &group.doc,
            source(entry),
        );
    }
    finding
        .fix(format!(
            "a {pull} at each of these pins, with the value of the configuration guide"
        ))
        .build()
}

fn too_weak(cx: &Ctx, part: PartId, entry: &PartEntry, weak: &[Weak]) -> Finding {
    let name = &cx.board().part(part).designator;
    let pins: Vec<PinId> = weak.iter().map(|w| w.pin).collect();
    let parts: BTreeSet<PartId> = weak.iter().flat_map(|w| w.parts.iter().copied()).collect();
    let ohms_max = weak.iter().map(|w| w.ohms_max).fold(f64::MAX, f64::min);
    let is = if parts.len() == 1 { "is" } else { "are" };
    let mut finding = cx
        .finding(&META)
        .part(part)
        .key("weak")
        .related_pins(pins.iter().copied())
        .related_parts(parts.iter().copied())
        .message(format!(
            "{} at {} {is} above {}, the largest pull-down that {name} is sure to read low: against the pull-up inside, a \
             mode pin can read high and select another configuration mode",
            designators(cx, parts.iter().copied()),
            pin_list(cx, &pins),
            format_si(ohms_max, Unit::Ohm)
        ));
    for w in weak {
        let pin = cx.board().pin_name(w.pin);
        finding = finding
            .input(format!("{pin} pull-down"), format_si(w.ohms, Unit::Ohm))
            .fact(format!("{pin} rule"), &w.group.doc, source(entry));
    }
    finding
        .fix(format!(
            "pull-downs below {}, or the pins straight to ground",
            format_si(ohms_max, Unit::Ohm)
        ))
        .build()
}

inventory::submit!(Registered(&Boot10));

#[cfg(test)]
mod tests {
    #[test]
    fn fpga_configuration_pins() {
        // U1: CDONE only goes to the MCU, TEST_N is pulled down. U3: 10 kΩ at two mode pins. U5: CRESET_B open. U9: only a
        // button on it.
        // Right: U2 has its pull-ups, U4 has 470 Ω, U6 a pull-up, U7 is driven by the MCU U8
        let found = crate::testing::fingerprints(&super::Boot10, "boot-10_fpga_configuration_pins");
        assert_eq!(
            found,
            [
                "BOOT-10:part U1",
                "BOOT-10:part U3",
                "BOOT-10:part U5",
                "BOOT-10:part U9"
            ],
            "{found:?}"
        );
    }
}
