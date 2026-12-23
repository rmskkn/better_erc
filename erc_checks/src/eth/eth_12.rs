//! `ETH-12` PHY reset released before its clock is stable

use super::eth_straps::pin_of;
use crate::boot::boot_pins::{Level, level};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_mdio;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::RefClkPin;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Eth12;

static META: CheckMeta = CheckMeta {
    id: "ETH-12",
    category: "ETH",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// The clock source of a PHY that gives none while an MCU is in reset
enum Clock {
    /// An MCU's clock output
    Mcu(PinId),
    /// An oscillator that a pull holds off until a pin of an MCU enables it
    Gated { enable: PinId, by: PinId },
}

/// What holds a reset pin while no firmware runs
enum Reset {
    /// Nothing holds it low: it is released with the supply
    Released { by: Vec<PartId> },
    /// Low, delayed, or set by another part
    Kept,
}

impl Check for Eth12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The Ethernet PHYs clocked by an MCU, or by an oscillator that an MCU has to enable, whose reset pin nothing holds
    /// low until then
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components().filter(|p| is_phy(cx, *p)) {
            let Some((input, clock)) = clock_inputs(cx, part)
                .into_iter()
                .find_map(|pin| Some((pin, late_clock(cx, pin)?)))
            else {
                continue;
            };
            let resets = cx.pins().of_part(cx.view(), part, |what| {
                what == PinUse::Reset { active_low: true }
            });
            for pin in resets {
                if let Reset::Released { by } = reset(cx, pin) {
                    out.push(finding(cx, pin, &by, input, &clock));
                }
            }
        }
        out
    }
}

/// An IC with the management interface of a PHY that is no MCU, or one whose part data describes a PHY
fn is_phy(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let class = cx.classes().get(part);
    let data = cx.part_data().get(part);
    let known = data.is_some_and(|entry| entry.data.ethernet_phy.is_some());
    known
        || (class.is_ic()
            && !class.is_programmable()
            && b.part(part)
                .pins
                .iter()
                .any(|pin| is_mdio(&b.pin(*pin).name)))
}

/// The pins a PHY takes its clock at
fn clock_inputs(cx: &Ctx, part: PartId) -> BTreeSet<PinId> {
    let mut out: BTreeSet<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |what| {
            matches!(what, PinUse::ClockIn | PinUse::CrystalIn)
        })
        .collect();
    if let Some(entry) = cx.part_data().get(part) {
        let reference = entry.data.pins.iter();
        out.extend(
            reference
                .filter(|data| data.rmii_ref_clk == Some(RefClkPin::In))
                .filter_map(|data| pin_of(cx, part, data)),
        );
    }
    out
}

/// The one source on the line of a clock input, when it waits for an MCU. `None` with a crystal, a free-running
/// oscillator or a part on the line that may give a clock.
fn late_clock(cx: &Ctx, input: PinId) -> Option<Clock> {
    let b = cx.board();
    let own = b.pin(input).part;
    let net = connected(cx, input)?;
    let far = cx
        .conduction()
        .reach(cx.power(), net, Mode::Ac, Limits::default());
    let nets: BTreeSet<NetId> = far.into_iter().map(|path| path.end).chain([net]).collect();
    let pins = nets
        .into_iter()
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| net_pins(b, net));
    let mut found: Option<Clock> = None;
    for pin in pins {
        let part = b.pin(pin).part;
        if part == own || !cx.fitted(part) {
            continue;
        }
        let class = cx.classes().get(part);
        if class == PartClass::Crystal {
            return None;
        }
        if class == PartClass::Oscillator {
            found = Some(gated(cx, part)?);
        } else if class.is_programmable() {
            if gives_clock(cx, pin) {
                found = found.or(Some(Clock::Mcu(pin)));
            }
        } else if class.is_ic() && cx.pins().drive(pin) != Some(Drive::Input) {
            return None;
        }
    }
    found
}

/// Whether an MCU's pin has a clock output among its functions: `MCO` of an STM32, `GPOUT` of an RP2350
fn gives_clock(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().pins.get(&pin).is_some_and(|mcu| {
        mcu.signals
            .iter()
            .any(|s| s.signal.starts_with("MCO") || s.signal.starts_with("GPOUT"))
    })
}

/// The enable of an oscillator that a pull holds off and a pin of an MCU drives
fn gated(cx: &Ctx, oscillator: PartId) -> Option<Clock> {
    let b = cx.board();
    let of = |what: PinUse| what.runs_high().is_some();
    let mut enables = cx.pins().of_part(cx.view(), oscillator, of);
    enables.find_map(|enable| {
        let on_high = cx.pins().what(enable)?.runs_high()?;
        let level = level(cx, connected(cx, enable)?);
        let share = level.share()?;
        let off = if on_high { share < 0.5 } else { share > 0.5 };
        let by = level.others(cx, enable).find(|pin| {
            let class = cx.classes().get(b.pin(*pin).part);
            class.is_programmable() && cx.pins().drive(*pin) != Some(Drive::Input)
        })?;
        off.then_some(Clock::Gated { enable, by })
    })
}

/// What a reset pin does before firmware runs. A capacitor to ground delays it by a time that may be enough.
fn reset(cx: &Ctx, pin: PinId) -> Reset {
    let Some(net) = connected(cx, pin) else {
        return Reset::Released { by: Vec::new() };
    };
    if cx.power().is_rail(net) {
        return Reset::Released { by: Vec::new() };
    }
    let level = level(cx, net);
    let delayed = level.nets.iter().any(|net| {
        cx.conduction().edges_at(*net).any(|edge| {
            matches!(edge.element, Element::Capacitor(_)) && cx.power().is_ground(edge.far(*net))
        })
    });
    let low = level.share().is_some_and(|share| share < 0.5) || cx.power().is_ground(net);
    if low || delayed || level.set_by_part(cx, pin) || supervised(cx, &level, pin) {
        return Reset::Kept;
    }
    let by = level.up.iter().flat_map(|tie| tie.parts.clone()).collect();
    Reset::Released { by }
}

/// Whether an IC other than an MCU may hold the reset, such as a supervisor with an open-drain output, or a connector
/// brings it from another board
fn supervised(cx: &Ctx, level: &Level, pin: PinId) -> bool {
    level.others(cx, pin).any(|other| {
        let class = cx.classes().get(cx.board().pin(other).part);
        class.is_connector()
            || (class.is_ic()
                && !class.is_programmable()
                && cx.pins().drive(other) != Some(Drive::Input))
    })
}

fn finding(cx: &Ctx, reset: PinId, by: &[PartId], input: PinId, clock: &Clock) -> Finding {
    let b = cx.board();
    let one = |pin: PinId| pin_list(cx, &[pin]);
    let mut f = cx.finding(&META).pin(reset).related_pins([input]);
    let (source, fact) = match clock {
        Clock::Mcu(pin) => {
            f = f.related_pins([*pin]);
            (
                format!("{}, which gives none before firmware sets it up", one(*pin)),
                (
                    format!("clock output of {}", b.pin_name(*pin)),
                    Provenance::Vendor {
                        name: "MCU pin data".into(),
                    },
                ),
            )
        }
        Clock::Gated { enable, by } => {
            let oscillator = b.pin(*enable).part;
            f = f.related_pins([*enable, *by]).related_parts([oscillator]);
            (
                format!(
                    "{}, off until {} enables it at {}",
                    b.part(oscillator).designator,
                    one(*by),
                    one(*enable)
                ),
                (
                    format!("enable of {}", b.part(oscillator).designator),
                    Provenance::Derived {
                        rule: "the pull on its enable".into(),
                    },
                ),
            )
        }
    };
    let rail = connected(cx, reset).filter(|net| cx.power().is_rail(*net));
    let how = if let Some(rail) = rail {
        format!("{} holds up", b.net(rail).name)
    } else if by.is_empty() {
        "nothing on the board holds".to_owned()
    } else {
        format!("{} holds up", designators(cx, by.iter().copied()))
    };
    f.related_parts(by.iter().copied())
        .related_nets(rail)
        .message(format!(
            "{how} {}, so the PHY leaves its reset with the supply, while its clock at {} comes from {source}: it \
             reads its straps and starts its PLL without a clock",
            one(reset),
            one(input),
        ))
        .fact(fact.0, "off in reset", fact.1)
        .fix(
            "a pull-down on the PHY's reset and a GPIO that releases it once the clock runs, or a crystal or a \
             free-running oscillator for the PHY",
        )
        .build()
}

inventory::submit!(Registered(&Eth12));

#[cfg(test)]
mod tests {
    #[test]
    fn resets_ahead_of_the_clock() {
        // U1 takes the MCU's MCO with its reset pulled up, U2 an oscillator that is off until the MCU enables it with
        // nothing on its reset. Right: U3 like U1 with a pull-down, U4 on a free-running oscillator, U5 on a crystal
        let found = crate::testing::fingerprints(&super::Eth12, "eth-12_reset_before_clock");
        assert_eq!(found, ["ETH-12:pin U1.15", "ETH-12:pin U2.15"], "{found:?}");
    }
}
