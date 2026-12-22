//! `SER-11` RS-485 DE / ~RE without a pull to the receive state

use super::bus_control::{Wiring, floats_in_reset, wiring};
use super::bus_transceiver::{functions, rs485_transceivers};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::{InnerPull, PullSide};
use erc_model::{Fact, NetId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser11;

static META: CheckMeta = CheckMeta {
    id: "SER-11",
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
    params: &[Param {
        name: "max_inner_pull",
        default: 100e3,
        unit: "ohm",
        doc: "the largest pull-down inside the transceiver that holds the pin without an external one",
        choices: &[],
    }],
};

/// The enable pins of transceivers on one net
#[derive(Default)]
struct Enables {
    driver: Vec<PinId>,
    /// `~RE` pins; low receives, as it does on `DE`
    receiver: Vec<PinId>,
}

impl Check for Ser11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each net with the DE or ~RE pins of RS-485 transceivers that only a controller's pin sets, with no DC path to a
    /// ground, no strong pull-down inside the transceiver and none known on the controller's pin in reset. A net with
    /// another driver, a transistor or a switch on it is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut nets: BTreeMap<NetId, Enables> = BTreeMap::new();
        for part in rs485_transceivers(cx) {
            for pin in &cx.board().part(part).pins {
                let Some(net) = cx.board().pin(*pin).net else {
                    continue;
                };
                let named = functions(cx, *pin);
                if named.iter().any(|f| f.name == "DE" && !f.active_low) {
                    nets.entry(net).or_default().driver.push(*pin);
                } else if named.iter().any(|f| f.name == "RE" && f.active_low) {
                    nets.entry(net).or_default().receiver.push(*pin);
                }
            }
        }
        nets.iter()
            .filter_map(|(net, enables)| judge(cx, *net, enables))
            .collect()
    }
}

fn judge(cx: &Ctx, net: NetId, enables: &Enables) -> Option<Finding> {
    let pins: Vec<PinId> = [&enables.driver[..], &enables.receiver[..]].concat();
    let Wiring {
        to_ground,
        to_rail,
        switched,
        controllers,
        others,
    } = wiring(cx, *pins.first()?);
    // A rail reached over a steady path is a pull to the wrong side, one behind a switch is somebody's choice
    if to_ground || others || controllers.is_empty() || switched && !to_rail {
        return None;
    }
    if pins.iter().any(|p| held_low(cx, *p)) {
        return None;
    }
    let (state, source) = floats_in_reset(cx, &controllers)?;
    let b = cx.board();
    let driver = !enables.driver.is_empty();
    let why = match (driver, to_rail) {
        (true, true) => {
            "and is pulled up: the driver holds the bus while the controller is in reset"
        }
        (true, false) => {
            "without a pull-down: the driver may turn on and hold the bus while the controller is in reset"
        }
        (false, true) => "and is pulled up: the receiver is off while the controller is in reset",
        (false, false) => {
            "without a pull-down: the receiver may be off while the controller is in reset"
        }
    };
    let parts: BTreeSet<_> = pins.iter().map(|p| b.pin(*p).part).collect();
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .net(net)
        .related_pins(pins.iter().chain(&controllers).copied())
        .message(format!(
            "RS-485 {} on {} is set by {} only, {why}",
            pin_list(cx, &pins),
            b.net(net).name,
            pin_list(cx, &controllers),
        ))
        .fact(
            format!("{} in reset", pin_list(cx, &controllers)),
            state,
            source,
        );
    for pin in &pins {
        if let Some(pull) = inner_pull(cx, *pin) {
            f = f.fact(
                format!("{} internal pull", pin_list(cx, &[*pin])),
                shown(&pull.value),
                pull.source.clone(),
            );
        }
    }
    if !driver {
        f = f.severity(Severity::Warning);
    }
    let of = designators(cx, parts);
    Some(
        f.fix(format!(
            "1-10 kΩ from {} to the ground of {of}, so it receives until firmware takes over",
            b.net(net).name
        ))
        .build(),
    )
}

fn inner_pull<'c>(cx: &'c Ctx, pin: PinId) -> Option<&'c Fact<InnerPull>> {
    cx.pins().get(pin)?.pull.as_ref()
}

/// `down, 2 MΩ`
fn shown(pull: &InnerPull) -> String {
    let side = match pull.side {
        PullSide::Up => "up",
        PullSide::Down => "down",
    };
    match weakest(pull) {
        Some(ohms) => format!("{side}, {}", format_si(ohms, Unit::Ohm)),
        None => side.to_owned(),
    }
}

/// The largest resistance the datasheet states for a pull
fn weakest(pull: &InnerPull) -> Option<f64> {
    let figure = pull.ohms.as_ref()?;
    figure.max.or(figure.typ).or(figure.min)
}

/// Whether the transceiver holds the pin low itself; a pull of no stated strength counts
fn held_low(cx: &Ctx, pin: PinId) -> bool {
    let max = cx.param(&META, "max_inner_pull");
    inner_pull(cx, pin).is_some_and(|pull| {
        pull.value.side == PullSide::Down && weakest(&pull.value).is_none_or(|ohms| ohms <= max)
    })
}

inventory::submit!(Registered(&Ser11));

#[cfg(test)]
mod tests {
    #[test]
    fn enables_without_a_pull() {
        let found = crate::testing::fingerprints(&super::Ser11, "ser-11_rs485_enable_pulls");
        assert_eq!(
            found,
            [
                "SER-11:net /DE1|part U1",
                "SER-11:net /DE3|part U3",
                "SER-11:net /RE5|part U5",
            ],
            "{found:?}"
        );
    }
}
