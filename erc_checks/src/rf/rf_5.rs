//! `RF-5` RF switch, LNA or PA control pins floating

use super::rf_ports::front_ends;
use crate::finding::FindingBuilder;
use crate::io::io_levels::{control, phase, reset_level, when_open};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::part_data::WhenOpen;
use erc_model::{PinId, Provenance};
use std::collections::BTreeSet;

pub struct Rf5;

static META: CheckMeta = CheckMeta {
    id: "RF-5",
    category: "RF",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rf5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The control inputs of RF switches, amplifiers and front-end modules that nothing drives or pulls, and as
    /// a warning those that only a controller's ports drive, whose level before firmware runs is not known. An enable
    /// pin on a port is `IO-3`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let parts = front_ends(cx);
        let readers: Vec<PinId> = parts.iter().flat_map(|f| f.controls.clone()).collect();
        let mut out = Vec::new();
        for part in &parts {
            let mut open: Vec<PinId> = Vec::new();
            let mut loose: Vec<PinId> = Vec::new();
            let mut drivers: BTreeSet<PinId> = BTreeSet::new();
            for pin in part.controls.iter().copied() {
                if held_inside(cx, pin) {
                    continue;
                }
                let Some(net) = cx.board().pin(pin).net else {
                    open.push(pin);
                    continue;
                };
                let c = control(cx, net, &readers);
                if c.is_open() {
                    open.push(pin);
                } else if !(c.held || c.up || c.down)
                    && c.loose.iter().all(|p| is_firmware(cx, *p))
                    && reset_level(cx, &c.loose).is_none()
                    && !cx.pins().what(pin).is_some_and(PinUse::is_enable)
                {
                    loose.push(pin);
                    drivers.extend(c.loose);
                }
            }
            let name = &cx.board().part(part.part).designator;
            if !open.is_empty() {
                let what = format!(
                    "{}: nothing drives or pulls it, so the path, gain or mode of {name} is undefined",
                    pin_list(cx, &open)
                );
                out.push(finding(cx, &open, &[], what).build());
            }
            if !loose.is_empty() {
                let drivers: Vec<PinId> = drivers.into_iter().collect();
                let what = format!(
                    "{}: only {} drives it and nothing pulls it, so the path, gain or mode of {name} is undefined {}",
                    pin_list(cx, &loose),
                    pin_list(cx, &drivers),
                    phase(cx, &drivers)
                );
                out.push(
                    finding(cx, &loose, &drivers, what)
                        .severity(Severity::Warning)
                        .build(),
                );
            }
        }
        out
    }
}

/// Whether the part takes care of the open pin itself, by its data
fn held_inside(cx: &Ctx, pin: PinId) -> bool {
    cx.pins().get(pin).is_some_and(|p| p.pull.is_some())
        || when_open(cx, pin) == Some(WhenOpen::Allowed)
}

/// A radio's own output for the switch is not one: vendors connect it without a pull
fn is_firmware(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    cx.classes().get(part).is_programmable()
}

fn finding<'c, 'a>(
    cx: &'c Ctx<'a>,
    pins: &[PinId],
    drivers: &[PinId],
    message: String,
) -> FindingBuilder<'c, 'a> {
    let mut f = cx
        .finding(&META)
        .pins(pins.iter().copied())
        .related_parts(pins.iter().map(|p| cx.board().pin(*p).part))
        .related_parts(drivers.iter().map(|p| cx.board().pin(*p).part))
        .related_pins(drivers.iter().copied())
        .message(message);
    for pin in pins {
        let stated = cx.pins().get(*pin).and_then(|p| p.when_open.as_ref());
        let source = stated.map_or_else(
            || Provenance::Assumed {
                rule: "no pull inside the part is known".into(),
            },
            |w| w.source.clone(),
        );
        f = f.fact(
            format!("{} left open", cx.board().pin_name(*pin)),
            "no defined level",
            source,
        );
    }
    f.fix("a pull to the safe state, usually receive or power down, or a tie to a fixed level for an input that never changes")
}

inventory::submit!(Registered(&Rf5));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_controls() {
        // U2 open, U3 with both inputs on ports alone, U4 with one of its three inputs open. Right or not judged:
        // U5 (a port and a pull-down), U6 (driven by the radio U8), U7 (tied to rail and ground). U9 and U10 have one
        // input each open, named CONTROL1 and B.
        let found = crate::testing::fingerprints(&super::Rf5, "rf-5_front_end_controls");
        assert_eq!(
            found,
            [
                "RF-5:pin U10.7",
                "RF-5:pin U2.3",
                "RF-5:pin U3.3|pin U3.4",
                "RF-5:pin U4.5",
                "RF-5:pin U9.6"
            ],
            "{found:?}"
        );
    }
}
