//! `SER-15` CAN transceiver STB, S or EN pin floating

use super::bus_control::{Wiring, floats_in_reset, wiring};
use super::bus_transceiver::{can_transceivers, functions};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::{Pin, PinUse};
use erc_model::part_data::{PullSide, WhenOpen};
use erc_model::{PartId, PinId, Provenance};

pub struct Ser15;

static META: CheckMeta = CheckMeta {
    id: "SER-15",
    category: "SER",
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

impl Check for Ser15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each mode pin of a CAN transceiver that no part sets, unless the transceiver pulls it to normal mode itself or
    /// its datasheet allows it open; and each one that only a controller's pin sets, with no pull outside or inside,
    /// where the part database describes the pin
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in can_transceivers(cx) {
            for pin in &cx.board().part(part).pins {
                let Some(high) = runs_high(cx, *pin) else {
                    continue;
                };
                let Some(model) = cx.pins().get(*pin) else {
                    continue;
                };
                let w = wiring(cx, *pin);
                if w.to_ground || w.to_rail || w.switched || w.others {
                    continue;
                }
                out.extend(if w.controllers.is_empty() {
                    open(cx, part, *pin, high, model)
                } else {
                    driven(cx, part, *pin, model, &w)
                });
            }
        }
        out
    }
}

/// Whether a mode pin is high in normal mode; `None` for a pin that sets no mode, or shares it with another function
fn runs_high(cx: &Ctx, pin: PinId) -> Option<bool> {
    let named = functions(cx, pin);
    let [function] = &named[..] else {
        return None;
    };
    match function.name.as_str() {
        // Standby, silent mode, and the slope resistor's pin, which is standby when high
        "STB" | "STBY" | "S" | "SILENT" | "SLNT" | "RS" => Some(function.active_low),
        "NSTB" | "NSTBY" => Some(true),
        _ => cx
            .pins()
            .what(pin)
            .filter(|what: &PinUse| what.is_enable())
            .and_then(PinUse::runs_high),
    }
}

/// What the part database says of an open pin, as a finding's fact
fn when_open(model: &Pin) -> Option<(&'static str, Provenance)> {
    let stated = model.when_open.as_ref()?;
    (stated.value == WhenOpen::Forbidden)
        .then(|| ("not allowed by the datasheet", stated.source.clone()))
}

fn allowed_open(model: &Pin) -> bool {
    let stated = model.when_open.as_ref();
    stated.is_some_and(|open| open.value == WhenOpen::Allowed)
}

fn open(cx: &Ctx, part: PartId, pin: PinId, high: bool, model: &Pin) -> Option<Finding> {
    let name = pin_list(cx, &[pin]);
    let (why, (value, source)) = if let Some(pull) = &model.pull {
        let up = pull.value.side == PullSide::Up;
        if up == high {
            return None;
        }
        let (side, level) = if up { ("up", "high") } else { ("down", "low") };
        (
            format!(
                "its internal pull-{side} holds it {level}, so the transceiver never enters normal mode"
            ),
            (
                if up {
                    "pulled up inside"
                } else {
                    "pulled down inside"
                },
                pull.source.clone(),
            ),
        )
    } else if allowed_open(model) {
        return None;
    } else {
        (
            "the transceiver's mode is left to leakage or an internal bias".to_owned(),
            when_open(model).unwrap_or((
                "not held in normal mode",
                Provenance::Assumed {
                    rule: "an open mode pin without data".to_owned(),
                },
            )),
        )
    };
    Some(
        cx.finding(&META)
            .part(part)
            .pin(pin)
            .message(format!("CAN transceiver mode pin {name} is open: {why}"))
            .fact(format!("{name} when open"), value, source)
            .fix(if high {
                "tie the pin to the logic supply, or drive it from a controller's pin with a pull to the level wanted in reset"
            } else {
                "tie the pin to ground, or drive it from a controller's pin with a pull to the level wanted in reset"
            })
            .build(),
    )
}

fn driven(cx: &Ctx, part: PartId, pin: PinId, model: &Pin, w: &Wiring) -> Option<Finding> {
    if model.pull.is_some() || allowed_open(model) {
        return None;
    }
    let (value, source) = when_open(model).or_else(|| {
        described(model).then(|| {
            let rule = "the part data of the pin state no internal pull".to_owned();
            ("not held", Provenance::Assumed { rule })
        })
    })?;
    let (state, reset) = floats_in_reset(cx, &w.controllers)?;
    let name = pin_list(cx, &[pin]);
    let controllers = pin_list(cx, &w.controllers);
    Some(
        cx.finding(&META)
            .part(part)
            .pin(pin)
            .related_pins(w.controllers.iter().copied())
            .message(format!(
                "CAN transceiver mode pin {name} is set by {controllers} only, without a pull: its mode is undefined while the controller is in reset"
            ))
            .fact(format!("{name} when open"), value, source)
            .fact(format!("{controllers} in reset"), state, reset)
            .fix("a pull to the level wanted in reset, such as 10 kΩ")
            .build(),
    )
}

/// Whether the part database describes the pin
fn described(model: &Pin) -> bool {
    [&model.vih, &model.vil, &model.abs_max, &model.operating_max]
        .into_iter()
        .flatten()
        .any(|level| matches!(level.source, Provenance::PartDb { .. }))
}

inventory::submit!(Registered(&Ser15));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_mode_pins() {
        let found = crate::testing::fingerprints(&super::Ser15, "ser-15_can_mode_pins");
        assert_eq!(
            found,
            [
                "SER-15:part U1|pin U1.8",
                "SER-15:part U5|pin U5.8",
                "SER-15:part U7|pin U7.8",
            ],
            "{found:?}"
        );
    }
}
