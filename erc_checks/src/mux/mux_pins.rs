//! What the checks on MCU pin functions share: the nets a signal reaches, the functions the vendor data gives a pin,
//! and the USB data lines between an MCU and the part at their other end

use crate::Ctx;
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::usb_data;
use erc_analysis::names::Half;
use erc_model::part_data::PeripheralSignal;
use erc_model::{Board, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// `net` and the nets a signal on it reaches through at most `parts_max` parts, without rails and grounds. Empty for
/// a net that is one itself.
pub(crate) fn reached(cx: &Ctx, net: NetId, mode: Mode, parts_max: usize) -> Vec<NetId> {
    let power = cx.power();
    if power.is_power_net(net) {
        return Vec::new();
    }
    let limits = Limits {
        parts_max,
        stop_at_power: true,
    };
    let mut out = vec![net];
    out.extend(
        cx.conduction()
            .reach(power, net, mode, limits)
            .into_iter()
            .map(|path| path.end)
            .filter(|n| !power.is_power_net(*n)),
    );
    out
}

/// The signals the vendor data gives a pin; `None` for a pin it does not cover
pub(crate) fn functions<'a>(cx: &'a Ctx, pin: PinId) -> Option<&'a [PeripheralSignal]> {
    Some(cx.mcu_pins().pins.get(&pin)?.signals.as_slice())
}

/// Whether a signal is an analog input: of an ADC, a comparator, an amplifier or the supply monitor
pub(crate) fn is_analog(s: &PeripheralSignal) -> bool {
    let converter = ["ADC", "SDADC", "COMP", "OPAMP"]
        .iter()
        .any(|p| s.peripheral.starts_with(p));
    let input = ["IN", "AIN", "VIN"].iter().any(|p| s.signal.starts_with(p));
    (converter && input) || s.signal == "PVD_IN"
}

/// Whether a programmable IO block takes any digital role on the pin
pub(crate) fn is_programmable_io(signals: &[PeripheralSignal]) -> bool {
    signals.iter().any(|s| s.peripheral.starts_with("PIO"))
}

/// `U1.8 PA9`
pub(crate) fn shown(b: &Board, pin: PinId) -> String {
    format!("{} {}", b.pin_name(pin), b.pin(pin).name)
}

/// The two USB 2.0 data lines between an MCU and a connector or IC whose pins are named D+ and D-
pub(crate) struct UsbLink {
    pub mcu: PartId,
    /// The MCU's pins on the peer's D+ and D- lines
    pub dp: PinId,
    pub dm: PinId,
    pub peer: PartId,
}

/// The USB links of the board: each of the peer's lines reaches one pin of the MCU
pub(crate) fn usb_links(cx: &Ctx, mode: Mode, parts_max: usize) -> Vec<UsbLink> {
    let b = cx.board();
    let mut out = Vec::new();
    for peer in cx.view().fitted_components() {
        let class = cx.classes().get(peer);
        // A switch passes the lines of what is behind it, often to no USB part
        let end = class.is_connector() || (class.is_ic() && class != PartClass::AnalogSwitch);
        if class.is_programmable() || !end {
            continue;
        }
        let ends = |half: Half| -> BTreeSet<PinId> {
            b.part(peer)
                .pins
                .iter()
                .filter(|p| usb_data(&b.pin(**p).name) == Some(half))
                .filter_map(|p| b.pin(*p).net)
                .flat_map(|net| reached(cx, net, mode, parts_max))
                .flat_map(|net| net_pins(b, net))
                .filter(|p| {
                    let part = b.pin(*p).part;
                    cx.fitted(part) && cx.classes().get(part).is_programmable()
                })
                .collect()
        };
        let (plus, minus) = (ends(Half::Pos), ends(Half::Neg));
        let mcus: BTreeSet<PartId> = plus.iter().map(|p| b.pin(*p).part).collect();
        for mcu in mcus {
            let of = |pins: &BTreeSet<PinId>| -> Vec<PinId> {
                pins.iter()
                    .copied()
                    .filter(|p| b.pin(*p).part == mcu)
                    .collect()
            };
            if let ([dp], [dm]) = (of(&plus).as_slice(), of(&minus).as_slice())
                && dp != dm
            {
                out.push(UsbLink {
                    mcu,
                    dp: *dp,
                    dm: *dm,
                    peer,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(peripheral: &str, signal: &str) -> PeripheralSignal {
        PeripheralSignal {
            peripheral: peripheral.to_owned(),
            signal: signal.to_owned(),
            af: None,
        }
    }

    #[test]
    fn analog_inputs() {
        for (p, s) in [
            ("ADC1", "IN5"),
            ("ADC3", "INP0"),
            ("COMP1", "INM2"),
            ("OPAMP2", "VINP"),
            ("SDADC1", "AIN4P"),
            ("PWR", "PVD_IN"),
        ] {
            assert!(is_analog(&signal(p, s)), "{p} {s}");
        }
        for (p, s) in [("COMP1", "OUT"), ("OPAMP1", "VOUT"), ("LPTIM1", "IN1")] {
            assert!(!is_analog(&signal(p, s)), "{p} {s}");
        }
    }
}
