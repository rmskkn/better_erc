//! `HS-3` Clocked buses where some signals go through dividers or buffers and others don't

use crate::mem::{card_parts, sd_pins_of};
use crate::meta::*;
use crate::ser::spi_lines::spi_slaves;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::SdPin;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Hs3;

static META: CheckMeta = CheckMeta {
    id: "HS-3",
    category: "HS",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::PinRoles,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_clock",
            default: 10e6,
            unit: "Hz",
            doc: "the lowest clock the lines are compared at, where the project states the speed of the clock net",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 220.0,
            unit: "ohm",
            doc: "the largest series resistor that counts as a termination; a larger one delays the line",
            choices: &[],
        },
    ],
};

/// Most parts on the way from a device to its controller
const PARTS_MAX: usize = 6;

/// A device that takes data on a clock
struct Device {
    part: PartId,
    clocks: Vec<PinId>,
    /// The pins it takes data on with that clock
    data: Vec<PinId>,
}

/// The way of a line from the device to a controller
#[derive(Clone, Default)]
struct Way {
    nets: Vec<NetId>,
    /// The parts on it that delay the signal, in order from the device
    delays: Vec<PartId>,
}

impl Check for Hs3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// SPI devices, SD card sockets and eMMC: the way of the clock and of each line the device takes data on, back to
    /// the same MCU, SoC or FPGA. The buffers, translators, isolators, gates and large resistors on them have to be of
    /// the same kinds. The answers of a SPI device are left out: their delay adds to the clock's in any case.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut devices: Vec<Device> = spi_slaves(cx)
            .into_iter()
            .map(|slave| Device {
                part: slave.part,
                clocks: slave.clocks,
                data: slave.inputs,
            })
            .collect();
        devices.extend(card_parts(cx).into_iter().map(|part| {
            let data = |f: &[SdPin]| f.iter().any(|f| matches!(f, SdPin::Cmd | SdPin::Dat(_)));
            Device {
                part,
                clocks: sd_pins_of(cx, part, &|f| f.contains(&SdPin::Clk)),
                data: sd_pins_of(cx, part, &data),
            }
        }));
        devices
            .iter()
            .filter_map(|device| judged(cx, device))
            .collect()
    }
}

fn judged(cx: &Ctx, device: &Device) -> Option<Finding> {
    let [clock] = device.clocks[..] else {
        return None;
    };
    let ways = ways(cx, device.part, clock);
    // Of several controllers on the clock, the one with the fewest delays
    let (controller, on_clock) = ways.iter().min_by_key(|(_, way)| way.delays.len())?;
    if is_slow(cx, on_clock) {
        return None;
    }
    let differing: Vec<(PinId, Way)> = device
        .data
        .iter()
        .filter_map(|pin| {
            let on_data = self::ways(cx, device.part, *pin).remove(controller)?;
            (kinds(cx, &on_data.delays) != kinds(cx, &on_clock.delays)).then_some((*pin, on_data))
        })
        .collect();
    (!differing.is_empty()).then(|| finding(cx, clock, *controller, on_clock, &differing))
}

/// Whether the project states a speed below `min_clock` for a net the clock runs on
fn is_slow(cx: &Ctx, clock: &Way) -> bool {
    clock
        .nets
        .iter()
        .filter_map(|net| cx.project_net(*net)?.speed)
        .any(|speed| speed < cx.param(&META, "min_clock"))
}

/// What delays a line, by kind: the value of each active part, one word for every resistor
fn kinds(cx: &Ctx, delays: &[PartId]) -> Vec<String> {
    let mut out: Vec<String> = delays
        .iter()
        .map(|part| {
            if cx.classes().get(*part).is_resistor() {
                return "resistor".to_string();
            }
            let value = cx.view().value_text(*part).unwrap_or("");
            value.to_uppercase()
        })
        .collect();
    out.sort();
    out
}

/// The programmable parts a pin's line leads to, each with the way that the fewest parts delay
fn ways(cx: &Ctx, device: PartId, pin: PinId) -> BTreeMap<PartId, Way> {
    let b = cx.board();
    let mut out: BTreeMap<PartId, Way> = BTreeMap::new();
    let Some(start) = connected(cx, pin).filter(|n| !cx.power().is_power_net(*n)) else {
        return out;
    };
    let mut done: BTreeSet<NetId> = BTreeSet::new();
    let mut open: VecDeque<(NetId, Way)> = VecDeque::from([(start, Way::default())]);
    while let Some((net, mut way)) = open.pop_front() {
        if !done.insert(net) {
            continue;
        }
        way.nets.push(net);
        for at in net_pins(b, net) {
            let part = b.pin(at).part;
            if part != device && cx.fitted(part) && cx.classes().get(part).is_programmable() {
                out.entry(part).or_insert_with(|| way.clone());
            }
        }
        if way.nets.len() > PARTS_MAX {
            continue;
        }
        for (part, far, delayed) in steps(cx, net) {
            if cx.power().is_power_net(far) || part == device {
                continue;
            }
            let mut way = way.clone();
            if delayed {
                way.delays.push(part);
                open.push_back((far, way));
            } else {
                open.push_front((far, way));
            }
        }
    }
    out
}

/// The parts that pass a signal on from `net`: each with its other net, and whether it delays the signal
fn steps(cx: &Ctx, net: NetId) -> Vec<(PartId, NetId, bool)> {
    let ohms_max = cx.param(&META, "max_series");
    let mut out: Vec<(PartId, NetId, bool)> = cx
        .conduction()
        .edges_at(net)
        .filter_map(|edge| {
            let delayed = match edge.element {
                Element::Resistor(Some(ohms)) => ohms > ohms_max,
                Element::Inductor | Element::Ferrite | Element::Short | Element::PassGate => false,
                Element::Buffered | Element::Isolated => true,
                _ => return None,
            };
            Some((edge.part, edge.far(net), delayed))
        })
        .collect();
    let b = cx.board();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if let Some([input, output]) = gate(cx, part)
            && let (Some(from), Some(to)) = (b.pin(input).net, b.pin(output).net)
        {
            out.push((part, if from == net { to } else { from }, true));
        }
    }
    out
}

/// The input and the output of a fitted logic part with one of each, a buffer or an inverter
fn gate(cx: &Ctx, part: PartId) -> Option<[PinId; 2]> {
    if !cx.fitted(part) || !matches!(cx.classes().get(part), PartClass::Logic { .. }) {
        return None;
    }
    let b = cx.board();
    let one = |drive: Drive| {
        let mut pins = b.part(part).pins.iter().copied().filter(|pin| {
            let net = b.pin(*pin).net;
            cx.pins().drive(*pin) == Some(drive) && net.is_some_and(|n| !cx.power().is_power_net(n))
        });
        let first = pins.next()?;
        pins.next().is_none().then_some(first)
    };
    Some([one(Drive::Input)?, one(Drive::PushPull)?])
}

/// `through U3`, `straight`
fn passing(cx: &Ctx, delays: &[PartId]) -> String {
    if delays.is_empty() {
        "straight".into()
    } else {
        format!("through {}", designators(cx, delays.iter().copied()))
    }
}

fn finding(
    cx: &Ctx,
    clock: PinId,
    controller: PartId,
    on_clock: &Way,
    differing: &[(PinId, Way)],
) -> Finding {
    let b = cx.board();
    let device = b.pin(clock).part;
    let mut ways: BTreeMap<&[PartId], Vec<PinId>> = BTreeMap::new();
    for (pin, way) in differing {
        ways.entry(way.delays.as_slice()).or_default().push(*pin);
    }
    let data: Vec<String> = ways
        .iter()
        .map(|(delays, pins)| {
            let name = |pin: &PinId| b.pin(*pin).name.clone();
            let names: Vec<String> = pins.iter().map(name).collect();
            format!(
                "{} ({}) {}",
                pin_list(cx, pins),
                names.join(", "),
                passing(cx, delays)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(device)
        .pin(clock)
        .pins(differing.iter().map(|(pin, _)| *pin))
        .related_parts([controller])
        .related_parts(on_clock.delays.iter().copied())
        .related_parts(differing.iter().flat_map(|(_, way)| way.delays.iter().copied()))
        .message(format!(
            "clock {} ({}) comes from {} {}, but {}: the skew between them comes off the setup or hold time",
            b.pin_name(clock),
            b.pin(clock).name,
            b.part(controller).designator,
            passing(cx, &on_clock.delays),
            data.join(" and ")
        ))
        .fact(
            "max_series",
            format_si(cx.param(&META, "max_series"), Unit::Ohm),
            cx.param_source(&META, "max_series"),
        );
    let delays = on_clock
        .delays
        .iter()
        .chain(differing.iter().flat_map(|(_, way)| &way.delays))
        .collect::<BTreeSet<_>>();
    for part in delays {
        let value = cx.view().value_text(*part).unwrap_or("");
        f = f.input(format!("{}.value", b.part(*part).designator), value);
    }
    f.fix("clock and data through the same kind of part, best through channels of one package; for a slow bus state `speed` of the clock net in the project file")
        .build()
}

inventory::submit!(Registered(&Hs3));

#[cfg(test)]
mod tests {
    #[test]
    fn unequal_delays() {
        // Right: U3 behind one translator for every line, U4 straight, U6 with MISO alone buffered, J1 all direct
        let found = crate::testing::fingerprints(&super::Hs3, "hs-3_buffered_clock");
        assert_eq!(
            found,
            [
                "HS-3:part J2|pin J2.1|pin J2.2|pin J2.3|pin J2.5|pin J2.7|pin J2.8",
                "HS-3:part U5|pin U5.5|pin U5.6",
                "HS-3:part U7|pin U7.5|pin U7.6",
            ],
            "{found:?}"
        );
    }
}
