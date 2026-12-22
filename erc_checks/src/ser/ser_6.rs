//! `SER-6` Not the whole bus is connected to a device

use super::bus_lines::{End, Line, devices, end_of, is_joined, meant_fact, missing_lines, ties};
use crate::meta::*;
use crate::mux::pin_names;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::names::{Signal, interface_signals};
use erc_model::{PartId, PinId};

pub struct Ser6;

static META: CheckMeta = CheckMeta {
    id: "SER-6",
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
    params: &[],
};

impl Check for Ser6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Slaves that leave a clock or data line of their SPI bus open which another slave of the bus has, and slaves on
    /// a bus with nothing that selects them. A line that no slave has is SER-5's, a select held low SER-2's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for missing in missing_lines(cx) {
            if missing.with.is_empty() {
                continue;
            }
            for (_, pins) in &missing.without {
                out.push(left_out(cx, missing.line, pins, &missing.with));
            }
        }
        out.extend(unselected(cx));
        out
    }
}

/// What the slave does without the line
fn effect(line: Line) -> &'static str {
    match line {
        Line::Select => "the slave never answers",
        Line::Clock => "the slave gets no clock",
        Line::DataIn => "the slave gets no commands",
        Line::DataOut => "nothing reads what the slave answers",
    }
}

fn left_out(cx: &Ctx, line: Line, pins: &[PinId], with: &[PinId]) -> Finding {
    let what = pin_list(cx, pins);
    let f = cx
        .finding(&META)
        .pins(pins.iter().copied())
        .related_pins(with.iter().copied())
        .message(format!(
            "{what} reaches no other part, while {} on the same SPI bus has its {} connected: {}",
            pin_list(cx, with),
            line.name(),
            effect(line)
        ))
        .fix("connect the pin to the bus, or put a no-connect flag on it if the line is not used");
    meant_fact(f, &what).build()
}

/// Whether the part has an I2C side too, on which its chip select stays high or open
fn speaks_i2c(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    b.part(part).pins.iter().any(|p| {
        interface_signals(pin_names(b, *p))
            .iter()
            .any(|s| matches!(s, Signal::Scl | Signal::Sda))
    })
}

/// SPI slaves with a clock and data, whose chip selects nothing drives
fn unselected(cx: &Ctx) -> Vec<Finding> {
    let devices = devices(cx);
    let peers: Vec<PinId> = devices.iter().flat_map(|d| &d.selects).copied().collect();
    let mut out = Vec::new();
    for device in &devices {
        let on_bus = is_joined(cx, device.pins(Line::Clock))
            && (is_joined(cx, device.pins(Line::DataIn))
                || is_joined(cx, device.pins(Line::DataOut)));
        let open = device.selects.iter().all(|p| {
            end_of(cx, *p, &peers) == End::Open
                && ties(cx, *p, |n| cx.power().is_ground(n)).is_empty()
        });
        if !on_bus || !open || speaks_i2c(cx, device.part) {
            continue;
        }
        let what = pin_list(cx, &device.selects);
        let f = cx
            .finding(&META)
            .pins(device.selects.iter().copied())
            .message(format!(
                "{what} reaches nothing that can select it, while the clock and data of its SPI bus are connected: {}",
                effect(Line::Select)
            ))
            .fix("connect the chip select to the controller");
        out.push(meant_fact(f, &what).build());
    }
    out
}

inventory::submit!(Registered(&Ser6));

#[cfg(test)]
mod tests {
    #[test]
    fn devices_left_out() {
        // U4 has no data output, U5 no clock, U6 a chip select with only its pull-up. Right: U2, U3 behind a series
        // resistor, U7 with a no-connect flag on its data output
        let found = crate::testing::fingerprints(&super::Ser6, "ser-6_device_left_out");
        assert_eq!(
            found,
            ["SER-6:pin U4.4", "SER-6:pin U5.6", "SER-6:pin U6.1"],
            "{found:?}"
        );
    }
}
