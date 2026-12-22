//! `CLK-13` Oscillator or clock buffer output-enable / standby pin floating

use super::clk_parts::is_clock_part;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::WhenOpen;
use erc_model::{NetId, PartClass, PinId};
use std::collections::BTreeSet;

pub struct Clk13;

static META: CheckMeta = CheckMeta {
    id: "CLK-13",
    category: "CLK",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Clk13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// An enable, output-enable or standby pin of an oscillator or clock buffer that nothing drives, pulls or ties,
    /// where the part's data says it must not be left open. Many oscillators hold the pin themselves, so a part
    /// without that statement is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !is_clock_part(cx, part) {
                continue;
            }
            for pin in b.part(part).pins.iter().copied() {
                let Some(model) = cx.pins().get(pin) else {
                    continue;
                };
                let control = model.what.as_ref().is_none_or(|what| {
                    matches!(
                        what.value,
                        PinUse::Enable { .. }
                            | PinUse::OutputEnable { .. }
                            | PinUse::Standby { .. }
                    )
                });
                let Some(open) = &model.when_open else {
                    continue;
                };
                if !control || open.value != WhenOpen::Forbidden || !floats(cx, pin) {
                    continue;
                }
                out.push(
                    cx.finding(&META)
                        .part(part)
                        .pin(pin)
                        .message(format!(
                            "{} floats: nothing drives, pulls or ties it, and the datasheet does not allow it open; the clock may stop at random or never start",
                            pin_list(cx, &[pin])
                        ))
                        .fact(
                            "open pin",
                            open.note.as_ref().map_or_else(
                                || "forbidden".to_owned(),
                                |doc| format!("forbidden ({doc})"),
                            ),
                            open.source.clone(),
                        )
                        .fix("tie or pull the pin to its enabling level, or order the variant whose pin has no function")
                        .build(),
                );
            }
        }
        out
    }
}

/// Whether nothing holds a pin's net: no rail or ground, and only inputs, passives and test points, also behind
/// resistors, jumpers and switches
fn floats(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let power = cx.power();
    let Some(net) = b.pin(pin).net else {
        return true;
    };
    let nets: BTreeSet<NetId> = cx
        .conduction()
        .reach(power, net, Mode::Logic, Limits::default())
        .iter()
        .map(|path| path.end)
        .chain([net])
        .collect();
    !nets.iter().any(|n| {
        power.is_power_net(*n) || net_pins(b, *n).any(|other| other != pin && holds(cx, other))
    })
}

/// Whether a pin can set the level of its net: any fitted part's but an input's, a passive's or a test point's
fn holds(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    let passive = class.is_resistor()
        || class.is_capacitor()
        || matches!(
            class,
            PartClass::FerriteBead | PartClass::Inductor | PartClass::TestPoint
        );
    cx.fitted(part) && !passive && cx.pins().drive(pin) != Some(Drive::Input)
}

inventory::submit!(Registered(&Clk13));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_enables() {
        // X1 is open, X2 has a capacitor only, X7 a pull-up that is not fitted. Right or not judged: X3 (pulled up),
        // X4 (the variant without a function on the pin), X5 (driven), X6 (no data), X8 (tied)
        let found = crate::testing::fingerprints(&super::Clk13, "clk-13_oscillator_enable");
        assert_eq!(
            found,
            [
                "CLK-13:part X1|pin X1.1",
                "CLK-13:part X2|pin X2.1",
                "CLK-13:part X7|pin X7.1"
            ],
            "{found:?}"
        );
    }
}
