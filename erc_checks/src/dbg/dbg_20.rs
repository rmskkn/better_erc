//! `DBG-20` No hardware way to reset or power-cycle bus peripherals after an MCU-only reset

use crate::i2c::i2c_controllers::controllers;
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::{BusIdx, Node};
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::Control;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Dbg20;

static META: CheckMeta = CheckMeta {
    id: "DBG-20",
    category: "DBG",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The part data figure for how long SCL may stay low before the part gives up the transfer
const TIMEOUT: &str = "i2c_timeout";

/// Most series parts between a reset pin and what drives it
const SERIES_MAX: usize = 2;

/// A device that an interrupted transfer can leave stuck
struct Stuck {
    part: PartId,
    supplies: BTreeSet<NetId>,
    source: Provenance,
}

impl Check for Dbg20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The I2C buses with an MCU, SoC or FPGA: the devices whose part data gives an address and no clock timeout, with
    /// no reset, enable or shutdown pin that anything drives, on supplies that nothing on the board switches. One
    /// finding per bus.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.i2c()
            .direct_segments
            .iter()
            .filter_map(|segment| judge(cx, segment))
            .collect()
    }
}

fn judge(cx: &Ctx, segment: &BTreeSet<BusIdx>) -> Option<Finding> {
    let b = cx.board();
    let controllers = controllers(cx, segment);
    if controllers.is_empty() {
        return None;
    }
    let buses = || segment.iter().map(|i| &cx.i2c().buses[*i]);
    let devices: BTreeSet<PartId> = buses()
        .flat_map(|bus| &bus.nodes)
        .filter_map(|node| match node {
            Node::Device(part) if !controllers.contains(part) => Some(*part),
            _ => None,
        })
        .collect();
    let stuck: Vec<Stuck> = devices
        .into_iter()
        .filter_map(|part| stuck(cx, part))
        .collect();
    if stuck.is_empty() {
        return None;
    }
    let supplies: BTreeSet<NetId> = stuck.iter().flat_map(|s| &s.supplies).copied().collect();
    let rails: Vec<&str> = supplies.iter().map(|n| b.net(*n).name.as_str()).collect();
    let names: Vec<&str> = buses().map(|bus| bus.name.as_str()).collect();
    let (has, is) = if stuck.len() == 1 {
        ("has", "its supply")
    } else {
        ("have", "their supply")
    };
    let mut f = cx
        .finding(&META)
        .nets(buses().flat_map(|bus| [bus.scl, bus.sda]))
        .parts(stuck.iter().map(|s| s.part))
        .related_parts(controllers.iter().copied())
        .related_nets(supplies.iter().copied())
        .message(format!(
            "{} on I2C bus {} {has} no reset or enable that the board drives, and nothing switches {is} ({}): when a reset of {} cuts a transfer off, a device that holds SDA low stays that way",
            designators(cx, stuck.iter().map(|s| s.part)),
            and_list(&names),
            and_list(&rails),
            designators(cx, controllers.iter().copied()),
        ))
        .fix("reset pins on a GPIO, or a load switch for the peripherals; at the least SCL on a pin that firmware can toggle by hand, to clock the device free");
    for s in stuck {
        let name = &b.part(s.part).designator;
        f = f
            .fact(
                format!("{name} clock timeout"),
                "none in its part data",
                s.source,
            )
            .input("device", name);
    }
    Some(f.build())
}

/// The device, when nothing but a power cycle of the board can free it
fn stuck(cx: &Ctx, part: PartId) -> Option<Stuck> {
    let b = cx.board();
    let entry = cx.part_data().get(part)?;
    if entry.data.i2c.is_none() || entry.data.figures.contains_key(TIMEOUT) {
        return None;
    }
    let escape = |u: PinUse| u.is_enable() || matches!(u, PinUse::Reset { .. });
    if cx
        .pins()
        .of_part(cx.view(), part, escape)
        .any(|pin| driven(cx, pin))
    {
        return None;
    }
    let supplies: BTreeSet<NetId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Supply)
        .filter_map(|pin| b.pin(pin).net)
        .collect();
    (!supplies.is_empty() && supplies.iter().all(|net| never_switched(cx, *net))).then(|| Stuck {
        part,
        supplies,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// Whether a pin of another part may set the net of `pin`: anything but resistors, capacitors, diodes and test points
fn driven(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let Some(net) = b.pin(pin).net else {
        return false;
    };
    let part = b.pin(pin).part;
    reached(cx, net, Mode::Dc, SERIES_MAX)
        .into_iter()
        .flat_map(|n| net_pins(b, n))
        .map(|p| b.pin(p).part)
        .any(|other| {
            let class = cx.classes().get(other);
            other != part
                && cx.fitted(other)
                && !(class.is_resistor()
                    || class.is_capacitor()
                    || matches!(class, PartClass::Diode { .. } | PartClass::TestPoint))
        })
}

/// Whether a supply comes from a known source and no pin on the board takes it off. A switch that a person operates
/// takes the whole board off as a rule.
fn never_switched(cx: &Ctx, net: NetId) -> bool {
    let states = cx.power_states();
    let by_hand = |driver: PinId| cx.classes().get(cx.board().pin(driver).part).is_switch();
    states.has_origin(net)
        && states
            .feeds
            .iter()
            .all(|f| f.to != net || f.control.value != Control::Unknown)
        && states
            .switches(net)
            .iter()
            .all(|f| matches!(&f.control.value, Control::Driven { driver, .. } if by_hand(*driver)))
}

inventory::submit!(Registered(&Dbg20));

#[cfg(test)]
mod tests {
    #[test]
    fn devices_that_stay_stuck() {
        // U2 has no reset pin, U3 one with only a resistor and a capacitor on it. Right: U4 (reset from U1), U5 (a
        // clock timeout), U6 (its supply switched by U1), U8 (no part data)
        let found = crate::testing::fingerprints(&super::Dbg20, "dbg-20_stuck_bus");
        assert_eq!(
            found,
            ["DBG-20:net /SCL_A|net /SDA_A|part U2|part U3"],
            "{found:?}"
        );
    }
}
