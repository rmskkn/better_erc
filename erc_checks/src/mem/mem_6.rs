//! `MEM-6` eMMC VCCQ on another voltage than the host's IO bank, or RST_n without a pull-up

use super::{card_parts, line_nets, sd_pins_of};
use crate::lvl::level_links::{Rail, rail};
use crate::meta::*;
use crate::ser::spi_lines::{Holder, holder};
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::{DdrPin, SdPin, ddr_pin};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::BTreeMap;

pub struct Mem6;

static META: CheckMeta = CheckMeta {
    id: "MEM-6",
    category: "MEM",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "supply_tolerance",
        default: 0.2,
        unit: "",
        doc: "how far VCCQ and the supply of the host's pins may be apart, as a fraction of the higher one (chosen)",
        choices: &[],
    }],
};

impl Check for Mem6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The eMMCs whose VCCQ has another voltage than the supply of the host pins on their bus, and those whose RST_n
    /// nothing pulls or drives, or that is tied to ground
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in card_parts(cx) {
            if cx.classes().get(part).is_connector() {
                continue;
            }
            out.extend(other_voltage(cx, part));
            out.extend(unheld_reset(cx, part));
        }
        out
    }
}

/// The host pins on the bus of an eMMC by their part, through series resistors only
fn hosts(cx: &Ctx, emmc: PartId) -> BTreeMap<PartId, Vec<PinId>> {
    let b = cx.board();
    let bus = sd_pins_of(cx, emmc, &|f| {
        f.iter()
            .any(|f| matches!(f, SdPin::Cmd | SdPin::Clk | SdPin::Dat(_)))
    });
    let mut out: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for net in bus
        .into_iter()
        .filter_map(|pin| connected(cx, pin))
        .flat_map(|net| line_nets(cx, net))
    {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if cx.fitted(part) && cx.classes().get(part).is_programmable() {
                out.entry(part).or_default().push(pin);
            }
        }
    }
    out
}

fn vccq(cx: &Ctx, emmc: PartId) -> Option<(PinId, NetId)> {
    let b = cx.board();
    b.part(emmc)
        .pins
        .iter()
        .filter(|pin| b.pin(**pin).name.to_uppercase().starts_with("VCCQ"))
        .find_map(|pin| Some((*pin, connected(cx, *pin)?)))
}

fn other_voltage(cx: &Ctx, emmc: PartId) -> Vec<Finding> {
    let Some((supply_pin, supply)) = vccq(cx, emmc) else {
        return Vec::new();
    };
    let Some(vccq) = cx.power_tree().voltage(supply) else {
        return Vec::new();
    };
    let volts = vccq.value.0.nominal;
    let tolerance = cx.param(&META, "supply_tolerance");
    let b = cx.board();
    let mut out = Vec::new();
    for (host, pins) in hosts(cx, emmc) {
        let wrong = |rail: &Rail| (rail.volts - volts).abs() > tolerance * rail.volts.max(volts);
        let Some((pin, bank)) = pins
            .iter()
            .find_map(|pin| Some((*pin, rail(cx, *pin).filter(wrong)?)))
        else {
            continue;
        };
        let bank_name = &b.net(bank.net).name;
        let supply_name = &b.net(supply).name;
        let mut f = cx
            .finding(&META)
            .parts([emmc, host])
            .net(supply)
            .related_pins([supply_pin, pin])
            .related_nets([bank.net])
            .message(format!(
                "{} is on {supply_name}, {}, but {} drives the bus from {bank_name}, {}",
                pin_list(cx, &[supply_pin]),
                format_si(volts, Unit::Volt),
                designators(cx, [host]),
                format_si(bank.volts, Unit::Volt)
            ))
            .fact(
                format!("{supply_name} voltage"),
                format_si(volts, Unit::Volt),
                vccq.source.clone(),
            )
            .fact(
                format!("{} supply", b.pin_name(pin)),
                bank_name,
                bank.source.clone(),
            )
            .input("VCCQ", volts)
            .input("host supply", bank.volts);
        if let Some(fact) = cx.power_tree().voltage(bank.net) {
            f = f.fact(
                format!("{bank_name} voltage"),
                format_si(bank.volts, Unit::Volt),
                fact.source.clone(),
            );
        }
        out.push(
            f.fix("VCCQ and the supply of the host's SD/MMC pins on one rail")
                .build(),
        );
    }
    out
}

/// The RST_n pin with nothing on its line that sets its level, or with nothing but a way to ground
fn unheld_reset(cx: &Ctx, emmc: PartId) -> Option<Finding> {
    let b = cx.board();
    let reset = b
        .part(emmc)
        .pins
        .iter()
        .copied()
        .find(|pin| ddr_pin(&b.pin(*pin).name) == Some(DdrPin::Reset))?;
    let net = connected(cx, reset);
    let (what, then) = if matches!(holder(cx, reset), Holder::Open) {
        (
            format!("nothing pulls or drives {}", pin_list(cx, &[reset])),
            "noise resets the memory",
        )
    } else if net.is_some_and(|net| only_grounded(cx, reset, net)) {
        (
            format!("{} is tied to ground", pin_list(cx, &[reset])),
            "the memory stays in reset",
        )
    } else {
        return None;
    };
    Some(
        cx.finding(&META)
            .part(emmc)
            .pin(reset)
            .nets(net.filter(|net| !cx.power().is_power_net(*net)))
            .message(format!(
                "{what}: the eMMC has no pull of its own there, and once the host enables the reset function for good, {then}"
            ))
            .fix("10 kΩ from RST_n to VCCQ, or a reset output of the host")
            .build(),
    )
}

/// Whether the net is ground, or resistors take it there and no other part could take it high
fn only_grounded(cx: &Ctx, reset: PinId, net: NetId) -> bool {
    let b = cx.board();
    let power = cx.power();
    if power.is_power_net(net) {
        return power.is_ground(net);
    }
    let passive = net_pins(b, net).all(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        pin == reset
            || !cx.fitted(part)
            || class.is_resistor()
            || class.is_capacitor()
            || class == PartClass::TestPoint
    });
    let mut ends = cx
        .conduction()
        .edges_at(net)
        .filter(|edge| matches!(edge.element, Element::Resistor(_)))
        .map(|edge| edge.far(net))
        .peekable();
    passive && ends.peek().is_some() && ends.all(|end| power.is_ground(end))
}

inventory::submit!(Registered(&Mem6));

#[cfg(test)]
mod tests {
    #[test]
    fn supplies_and_resets() {
        // U1 on 3.3 V with the VCCQ of U2 on 1.8 V, the RST_n of U4 open, that of U8 on a capacitor alone, that of
        // U10 behind a resistor on a capacitor, that of U12 on a TVS, that of U18 on a pull-up that is not fitted, those
        // of U14 and U16 on ground. Right:
        // U3 with U4 on 1.8 V, U5 with U6 on 3.3 V, the RST_n of U2 pulled up and that of U6 driven by U5
        let found = crate::testing::fingerprints(&super::Mem6, "mem-6_emmc_supply_and_reset");
        assert_eq!(
            found,
            [
                "MEM-6:net +1V8|part U1|part U2",
                "MEM-6:net /RST10|part U10|pin U10.14",
                "MEM-6:net /RST12|part U12|pin U12.14",
                "MEM-6:net /RST14|part U14|pin U14.14",
                "MEM-6:net /RST18|part U18|pin U18.14",
                "MEM-6:net /RST8|part U8|pin U8.14",
                "MEM-6:part U16|pin U16.14",
                "MEM-6:part U4|pin U4.14",
            ],
            "{found:?}"
        );
    }
}
