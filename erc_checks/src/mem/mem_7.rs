//! `MEM-7` SD host IO voltage vs card mode: a stated UHS-I speed on pins fixed at 3.3 V

use super::{card_parts, line_nets, sd_pins_of};
use crate::lvl::level_links::{Rail, rail};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::designators;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::divider::Divider;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::SdPin;
use erc_analysis::value::format_si;
use erc_model::system::primary_name;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Mem7;

static META: CheckMeta = CheckMeta {
    id: "MEM-7",
    category: "MEM",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Project("nets.speed"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "high_speed_max",
            default: 50e6,
            unit: "Hz",
            doc: "the highest clock, and bit rate of a data line, with 3.3 V signalling (High Speed mode)",
            choices: &[],
        },
        Param {
            name: "low_signal_max",
            default: 1.95,
            unit: "V",
            doc: "the highest supply of the host's pins that gives 1.8 V signalling",
            choices: &[],
        },
    ],
};

impl Check for Mem7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The SD sockets with a line that the project file states faster than 3.3 V signalling goes, wired straight to
    /// a host whose pins have a fixed supply above 1.8 V
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        card_parts(cx)
            .into_iter()
            .filter(|part| cx.classes().get(*part).is_connector())
            .filter_map(|socket| judge(cx, socket))
            .collect()
    }
}

/// The nets of each clock and data line of a socket, a series resistor away included
fn lines(cx: &Ctx, socket: PartId) -> Vec<Vec<NetId>> {
    sd_pins_of(cx, socket, &|f| {
        f.iter().any(|f| matches!(f, SdPin::Clk | SdPin::Dat(_)))
    })
    .into_iter()
    .filter_map(|pin| connected(cx, pin))
    .map(|net| line_nets(cx, net))
    .collect()
}

fn judge(cx: &Ctx, socket: PartId) -> Option<Finding> {
    let b = cx.board();
    let lines = lines(cx, socket);
    let stated = |net: &NetId| Some((*net, cx.project_net(*net)?.speed?));
    let (net, speed) = lines
        .iter()
        .flatten()
        .filter_map(stated)
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let limit = cx.param(&META, "high_speed_max");
    if speed <= limit {
        return None;
    }
    let (pin, bank) = lines
        .iter()
        .find(|line| line.contains(&net))?
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            cx.fitted(part) && cx.classes().get(part).is_programmable()
        })
        .find_map(|pin| Some((pin, fixed_high(cx, pin)?)))?;
    let host = b.pin(pin).part;
    let name = &b.net(net).name;
    let bank_name = &b.net(bank.net).name;
    let (speed_text, volts) = (
        format_si(speed, Unit::Hertz),
        format_si(bank.volts, Unit::Volt),
    );
    let mut f = cx
        .finding(&META)
        .parts([socket, host])
        .net(net)
        .related_pins([pin])
        .related_nets([bank.net])
        .message(format!(
            "{name} is to run at {speed_text}, which an SD card does only with 1.8 V signalling, and {} drives it from {bank_name}, fixed at {volts}: the card stays at {}",
            designators(cx, [host]),
            format_si(limit, Unit::Hertz)
        ))
        .fact(
            format!("{name} speed"),
            &speed_text,
            Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.speed", toml_key(primary_name(name))),
            },
        )
        .fact(
            format!("{} supply", b.pin_name(pin)),
            bank_name,
            bank.source.clone(),
        )
        .input("speed", speed)
        .input("host supply", bank.volts);
    if let Some(fact) = cx.power_tree().voltage(bank.net) {
        f = f.fact(format!("{bank_name} voltage"), &volts, fact.source.clone());
    }
    Some(
        f.fix("a voltage switch transceiver between host and card, or a supply of the host's SD pins that switches to 1.8 V")
            .build(),
    )
}

/// The supply of a host pin when it always stays above what 1.8 V signalling needs
fn fixed_high(cx: &Ctx, pin: PinId) -> Option<Rail> {
    let bank = rail(cx, pin)?;
    let lowest = cx.power_tree().voltage(bank.net)?.value.0.min;
    (lowest > cx.param(&META, "low_signal_max") && !adjusted(cx, bank.net)).then_some(bank)
}

/// Whether something besides its divider is on the feedback of the regulator that makes a rail, so that its
/// voltage may be switched
fn adjusted(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let Some(maker) = cx.power_tree().made_by(net) else {
        return false;
    };
    let Some(feedback) = maker.feedback.and_then(|pin| b.pin(pin).net) else {
        return false;
    };
    if feedback == net {
        return false;
    }
    let divider = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), feedback);
    let Some(divider) = divider else {
        return true;
    };
    let own: BTreeSet<PartId> = divider.parts().into_iter().chain([maker.part]).collect();
    !divider.branches.is_empty()
        || net_pins(b, feedback).any(|pin| {
            let part = b.pin(pin).part;
            cx.fitted(part) && !own.contains(&part) && !cx.classes().get(part).is_capacitor()
        })
}

inventory::submit!(Registered(&Mem7));

#[cfg(test)]
mod tests {
    #[test]
    fn stated_uhs_speeds() {
        // The project file states 100 MHz on the clock of J1 and 100 Mbit/s on a data line of J4, both on MCUs at
        // 3.3 V. Right: J2 at 50 MHz, J3 on an MCU at 1.8 V
        let found = crate::testing::fingerprints(&super::Mem7, "mem-7_uhs_on_fixed_supply");
        assert_eq!(
            found,
            [
                "MEM-7:net /SD1_CK|part J1|part U1",
                "MEM-7:net /SD4_D0|part J4|part U4",
            ],
            "{found:?}"
        );
    }
}
