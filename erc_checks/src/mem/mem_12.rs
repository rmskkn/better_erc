//! `MEM-12` SD card power not switchable

use super::mem_12_supply::{card_supply, shared_supply};
use super::{card_parts, sd_pins_of};
use crate::meta::*;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::SdPin;
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::Control;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Mem12;

static META: CheckMeta = CheckMeta {
    id: "MEM-12",
    category: "MEM",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[],
};

/// The part that talks to a card
struct Host {
    part: PartId,
    /// The supply of its pin on the card's command or clock line
    supply: Option<NetId>,
}

/// Why the card has power whenever its host has
enum Always {
    /// The host takes its own supply from this net
    Shared(NetId),
    /// No state of the board takes the card's supply off while the host's net is on
    Together(NetId),
}

impl Check for Mem12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The card sockets whose lines go to an MCU, SoC or FPGA and whose supply that part cannot take away: it is on the
    /// same rail, through ferrites, fuses or small resistors, or on one that is up whenever the part's own is
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        card_parts(cx)
            .into_iter()
            .filter(|part| cx.classes().get(*part).is_connector())
            .filter_map(|socket| {
                let (pin, net) = card_supply(cx, socket)?;
                let host = host(cx, socket)?;
                let always = always(cx, net, &host)?;
                Some(finding(cx, pin, net, &host, &always))
            })
            .collect()
    }
}

/// The programmable part on the command or clock line of a socket, also behind resistors and translators
fn host(cx: &Ctx, socket: PartId) -> Option<Host> {
    let b = cx.board();
    let is_line = |f: &[SdPin]| f.contains(&SdPin::Cmd) || f.contains(&SdPin::Clk);
    sd_pins_of(cx, socket, &is_line)
        .into_iter()
        .filter_map(|pin| connected(cx, pin))
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| {
            let far = cx
                .conduction()
                .reach(cx.power(), net, Mode::Logic, Limits::default());
            std::iter::once(net).chain(far.into_iter().map(|path| path.end))
        })
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| net_pins(b, net))
        .find(|pin| {
            let part = b.pin(*pin).part;
            cx.fitted(part) && cx.classes().get(part).is_programmable()
        })
        .map(|pin| Host {
            part: b.pin(pin).part,
            supply: cx
                .pins()
                .get(pin)
                .and_then(|p| p.supply.as_ref())
                .map(|supply| supply.value),
        })
}

/// `None` when a pin of a programmable part switches the card's supply, or when nothing says that it stays on
fn always(cx: &Ctx, net: NetId, host: &Host) -> Option<Always> {
    let b = cx.board();
    let nets = shared_supply(cx, net);
    let states = cx.power_states();
    let programmed = |pin: PinId| cx.classes().get(b.pin(pin).part).is_programmable();
    let switched = states.feeds.iter().any(|feed| {
        nets.contains(&feed.to)
            && !nets.contains(&feed.from)
            && matches!(&feed.control.value, Control::Driven { driver, others, .. }
                if programmed(*driver) || others.iter().any(|pin| programmed(*pin)))
    });
    if switched {
        return None;
    }
    let shared = cx
        .pins()
        .of_part(cx.view(), host.part, |what| what == PinUse::Supply)
        .filter_map(|pin| b.pin(pin).net)
        .find(|supply| nets.contains(supply));
    if let Some(supply) = shared {
        return Some(Always::Shared(supply));
    }
    let supply = host.supply?;
    let followed = states.has_origin(net) && states.has_origin(supply);
    (followed && states.off_while(net, supply).is_none()).then_some(Always::Together(supply))
}

fn finding(cx: &Ctx, pin: PinId, net: NetId, host: &Host, always: &Always) -> Finding {
    let b = cx.board();
    let name = &b.part(host.part).designator;
    let rail = &b.net(net).name;
    let (supply, why) = match always {
        Always::Shared(supply) if *supply == net => (
            *supply,
            format!(
                "{} is on {rail}, the supply of {name}",
                pin_list(cx, &[pin])
            ),
        ),
        Always::Shared(supply) => (
            *supply,
            format!(
                "{} is on {rail}, fed from {}, the supply of {name}, with no switch between",
                pin_list(cx, &[pin]),
                b.net(*supply).name
            ),
        ),
        Always::Together(supply) => (
            *supply,
            format!(
                "{} is on {rail}, which is up whenever {}, the supply of {name}, is",
                pin_list(cx, &[pin]),
                b.net(*supply).name
            ),
        ),
    };
    let nets: BTreeSet<NetId> = BTreeSet::from([net, supply]);
    cx.finding(&META)
        .pin(pin)
        .related_nets(nets)
        .related_parts([host.part])
        .message(format!(
            "{why}: {name} cannot take the card's power away, so a card that hangs, or one left in 1.8 V signalling, \
             stays there until the whole board is off"
        ))
        .fix(
            "a load switch with output discharge in the card's supply, its enable on a GPIO with a pull to off, and the \
             card's lines low or floating while it is off",
        )
        .build()
}

inventory::submit!(Registered(&Mem12));

#[cfg(test)]
mod tests {
    #[test]
    fn card_supplies_without_a_switch() {
        // J1 on the supply of U1, J2 behind 2.2 Ω and a ferrite from it, J3 on a regulator of its own that runs
        // whenever that of U1 does. Right: J4 behind a load switch that U1 enables, J5 behind Q1, J6 whose lines go to
        // a connector
        let found = crate::testing::fingerprints(&super::Mem12, "mem-12_card_power");
        assert_eq!(
            found,
            ["MEM-12:pin J1.4", "MEM-12:pin J2.4", "MEM-12:pin J3.4"],
            "{found:?}"
        );
    }
}
