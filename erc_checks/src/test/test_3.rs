//! `TEST-3` All harness connector pins self-testable

use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, functions};
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Test3;

static META: CheckMeta = CheckMeta {
    id: "TEST-3",
    category: "TEST",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::Project("connectors.self_test"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_stages",
        default: 2.0,
        unit: "",
        doc: "the most active parts, such as buffers and transistors, between a connector pin and the firmware",
        choices: &[],
    }],
};

/// Whether firmware can set or read the pin, or a transceiver does it: an IO pin of a controller that is no reset, or
/// a signal pin of a transceiver
fn tests(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    let reset = || {
        functions(&p.name)
            .iter()
            .any(|f| f.function == PinFunction::Reset)
    };
    cx.fitted(p.part)
        && is_signal(cx, pin)
        && (matches!(class, PartClass::Transceiver { .. }) || (class.is_programmable() && !reset()))
}

fn is_signal(cx: &Ctx, pin: PinId) -> bool {
    !matches!(
        cx.board().pin(pin).etype.get(),
        Some(EcadPinType::PowerIn | EcadPinType::PowerOut | EcadPinType::NoConnect)
    )
}

/// A part that passes a signal on without conducting it: an IC, or a transistor or relay by its control side
fn relays(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    cx.fitted(part)
        && (class.is_ic()
            || class.is_mosfet()
            || class.is_bjt()
            || matches!(
                class,
                PartClass::Transistor | PartClass::Relay | PartClass::SolidStateRelay
            ))
}

/// The nets a signal on `from` reaches over passive parts, switches and translators, itself included
fn spread(cx: &Ctx, from: NetId) -> BTreeSet<NetId> {
    let mut out = BTreeSet::from([from]);
    for mode in [Mode::Logic, Mode::Ac] {
        out.extend(
            cx.conduction()
                .reach(cx.power(), from, mode, Limits::default())
                .into_iter()
                .map(|path| path.end)
                .filter(|n| !cx.power().is_power_net(*n)),
        );
    }
    out
}

/// Whether the board can drive or read `net`, over at most `stages` active parts
fn is_testable(cx: &Ctx, net: NetId, stages: usize) -> bool {
    let b = cx.board();
    let mut seen = BTreeSet::new();
    let mut edge = BTreeSet::from([net]);
    for stage in 0..=stages {
        let nets: BTreeSet<NetId> = edge
            .iter()
            .flat_map(|n| spread(cx, *n))
            .filter(|n| seen.insert(*n))
            .collect();
        let pins: Vec<PinId> = nets.iter().flat_map(|n| net_pins(b, *n)).collect();
        if pins.iter().any(|p| tests(cx, *p)) {
            return true;
        }
        if stage == stages {
            break;
        }
        let parts: BTreeSet<PartId> = pins.iter().map(|p| b.pin(*p).part).collect();
        edge = parts
            .into_iter()
            .filter(|p| relays(cx, *p))
            .flat_map(|p| b.part(p).pins.iter().copied())
            .filter(|p| is_signal(cx, *p))
            .filter_map(|p| connected(cx, p))
            .filter(|n| !cx.power().is_power_net(*n))
            .collect();
    }
    false
}

impl Check for Test3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The fitted connectors with `self_test = true`: their connected pins off the rails and grounds that reach no
    /// pin the firmware can drive or read, over passive parts and at most `max_stages` active ones
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let stages = cx.param(&META, "max_stages") as usize;
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let who = &b.part(part).designator;
            let facts = cx.config().connectors.get(who);
            if facts.and_then(|c| c.self_test) != Some(true) {
                continue;
            }
            let blind: Vec<PinId> = b
                .part(part)
                .pins
                .iter()
                .copied()
                .filter(|p| {
                    connected(cx, *p)
                        .is_some_and(|n| !cx.power().is_power_net(n) && !is_testable(cx, n, stages))
                })
                .collect();
            if blind.is_empty() {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .pins(blind.iter().copied())
                    .message(format!(
                        "the firmware can neither drive nor read {}: a loopback plug on {who} does not test {}",
                        pin_list(cx, &blind),
                        if blind.len() == 1 { "it" } else { "them" }
                    ))
                    .fact(
                        "tested by the board",
                        "yes",
                        Provenance::ProjectFile {
                            file: cx.config().file.clone().unwrap_or_default(),
                            key: format!("connectors.{}.self_test", toml_key(who)),
                        },
                    )
                    .fix("a path to an IO or ADC pin: through a resistor, or a divider for a higher voltage")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Test3));

#[cfg(test)]
mod tests {
    #[test]
    fn pins_the_board_cannot_see() {
        let found = crate::testing::fingerprints(&super::Test3, "test-3_harness_pins");
        assert_eq!(found, ["TEST-3:pin J1.5|pin J1.6"], "{found:?}");
    }
}
