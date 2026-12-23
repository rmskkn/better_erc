//! The controllers on an I2C bus, for `I2C-12` and `I2C-22`

use crate::Ctx;
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::{BusIdx, I2cBus, Node};
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

/// The MCUs, SoCs and FPGAs on a set of buses. One that the part data gives an I2C address is always a target.
pub(crate) fn controllers(cx: &Ctx, buses: &BTreeSet<BusIdx>) -> BTreeSet<PartId> {
    let is_target = |part| {
        cx.part_data()
            .get(part)
            .is_some_and(|entry| entry.data.i2c.is_some())
    };
    buses
        .iter()
        .flat_map(|i| &cx.i2c().buses[*i].nodes)
        .filter_map(|node| match node {
            Node::Device(part) => Some(*part),
            _ => None,
        })
        .filter(|part| cx.classes().get(*part).is_programmable() && !is_target(*part))
        .collect()
}

/// The SCL and SDA pins of a controller on a bus when the vendor's pin data gives one of them no I2C function, nor
/// a PIO block that could take its place: firmware has to move the lines itself. `None` for pins without data.
pub(crate) fn bit_banged(cx: &Ctx, part: PartId, bus: &I2cBus) -> Option<[PinId; 2]> {
    let pins = [pin_on(cx, part, bus.scl)?, pin_on(cx, part, bus.sda)?];
    let mut in_hardware = [false; 2];
    for (pin, hardware) in pins.iter().zip(&mut in_hardware) {
        let can = cx.mcu_pins().pins.get(pin)?;
        *hardware = can.signals.iter().any(|s| {
            s.peripheral.starts_with("PIO")
                || (s.peripheral.contains("I2C") || s.peripheral.contains("I3C"))
                    && matches!(s.signal.as_str(), "SCL" | "SDA")
        });
    }
    in_hardware.contains(&false).then_some(pins)
}

fn pin_on(cx: &Ctx, part: PartId, net: NetId) -> Option<PinId> {
    let b = cx.board();
    net_pins(b, net).find(|p| b.pin(*p).part == part)
}
