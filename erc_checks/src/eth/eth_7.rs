//! `ETH-7` PHY LED pins that double as straps

use super::eth_straps::{Held, Led, StrapPin, datasheet, leds, phys, pulled};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_model::part_data::StrapLevel;

pub struct Eth7;

static META: CheckMeta = CheckMeta {
    id: "ETH-7",
    category: "ETH",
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

/// `up` or `down`: the way a pin at this level is pulled
fn way(level: StrapLevel) -> &'static str {
    match level {
        StrapLevel::High => "up",
        StrapLevel::Low => "down",
    }
}

impl Check for Eth7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The strap pins of Ethernet PHYs with an LED on them: an LED that pulls against the internal pull where no
    /// resistor sets the strap, and one that pulls against the strap resistor of a pin whose LED polarity follows
    /// the strap
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        phys(cx)
            .iter()
            .flat_map(|phy| &phy.straps)
            .filter_map(|strap| judged(cx, strap))
            .collect()
    }
}

fn judged(cx: &Ctx, strap: &StrapPin) -> Option<Finding> {
    let net = connected(cx, strap.pin)?;
    let leds = leds(cx, net);
    let pulled = pulled(cx, strap);
    // Without data on the internal pull nothing says which way the pin rests
    let level = pulled.level()?;
    let against: Vec<&Led> = leds.iter().filter(|led| led.side != level).collect();
    let led = against.first()?;
    let pin = pin_list(cx, &[strap.pin]);
    let names = designators(cx, against.iter().map(|led| led.part));
    let to = &cx.board().net(led.to).name;
    let strapped = strap.strap.led_follows;
    let (message, fix, resistors) = match pulled {
        Held::Inside(_) => (
            format!(
                "strap {pin} has no resistor of its own, and LED {names} to {to} pulls it {} against the internal pull-{}: the level at reset is not defined",
                way(led.side),
                way(level)
            ),
            "a strap resistor to the level wanted, and the LED on the same side: to the rail with a pull-up, to ground with a pull-down",
            Vec::new(),
        ),
        Held::Outside(_, resistors) if strapped && !resistors.is_empty() => (
            format!(
                "strap {pin} is pulled {} by {}, but LED {names} goes to {to}: it loads the strap, and the PHY drives the LED active {} after this strap, so it lights inverted",
                way(level),
                designators(cx, resistors.iter().copied()),
                match level {
                    StrapLevel::High => StrapLevel::Low.name(),
                    StrapLevel::Low => StrapLevel::High.name(),
                }
            ),
            "the LED on the side of the strap resistor: to the rail with a pull-up, to ground with a pull-down",
            resistors,
        ),
        _ => return None,
    };
    let mut f = cx
        .finding(&META)
        .pin(strap.pin)
        .parts(against.iter().map(|led| led.part))
        .related_parts(resistors)
        .related_nets(against.iter().map(|led| led.to))
        .message(message)
        .fact(
            format!("{} strap", cx.board().pin_name(strap.pin)),
            if strapped {
                "LED polarity follows the strap"
            } else {
                "strap pin"
            },
            datasheet(&strap.data.doc),
        );
    if let Some(pull) = &strap.data.pull {
        f = f.fact("internal pull", way(pull.side.into()), datasheet(&pull.doc));
    }
    Some(f.fix(fix).build())
}

inventory::submit!(Registered(&Eth7));

#[cfg(test)]
mod tests {
    #[test]
    fn leds_on_straps() {
        // Right: LED2 of U1 on the side of the internal pull-up; both LEDs of U2 on the side of their resistors;
        // LED2 of U3 without an LED
        let found = crate::testing::fingerprints(&super::Eth7, "eth-7_led_straps");
        assert_eq!(
            found,
            [
                "ETH-7:part D1|pin U1.3",
                "ETH-7:part D5|pin U3.3",
                "ETH-7:part J1|pin U4.3",
            ],
            "{found:?}"
        );
    }
}
