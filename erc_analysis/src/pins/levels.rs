//! The part database's statements on a pin, and the generic levels of a digital input without any.

use super::context::{Context, Family};
use super::pin_text::{Same, alternates, plain, same_pin, stem};
use super::{Drive, Pin, PinUse};
use crate::names::{Signal, interface_signals};
use erc_model::class::{LogicFamily, MemoryKind, PartClass};
use erc_model::part_data::{Level, PartEntry, PinData};
use erc_model::{Fact, Provenance};

/// The data of a pin known by `names` (the symbol's name, the vendor's name of an MCU's port)
pub fn pin_data<'a>(entry: &'a PartEntry, names: &[&str]) -> Option<&'a PinData> {
    let mut best: Option<(Same, &PinData)> = None;
    for data in &entry.data.pins {
        let agreement = data
            .names
            .iter()
            .flat_map(|own| names.iter().filter_map(|name| same_pin(own, name)))
            .max();
        if let Some(agreement) = agreement
            && best.is_none_or(|(found, _)| agreement > found)
        {
            best = Some((agreement, data));
        }
    }
    best.map(|(_, data)| data)
}

/// Fills in what the part database says of the pin
pub fn from_data(pin: &mut Pin, entry: &PartEntry, data: &PinData) {
    let source = || Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    };
    let fact = |level: Option<Level>| {
        level.map(|level| Fact::new(level, source()).with_note(data.doc.clone()))
    };
    pin.vih = fact(data.vih);
    pin.vil = fact(data.vil);
    pin.abs_max = fact(data.abs_max);
    pin.operating_max = fact(data.operating_max);
    pin.when_open = data
        .when_open
        .map(|open| Fact::new(open, source()).with_note(data.doc.clone()));
    pin.reset = data
        .reset
        .map(|state| Fact::new(state, source()).with_note(data.doc.clone()));
    pin.fail_safe = data
        .fail_safe
        .map(|safe| Fact::new(safe, source()).with_note(data.doc.clone()));
    let current =
        |amps: Option<f64>| amps.map(|amps| Fact::new(amps, source()).with_note(data.doc.clone()));
    pin.leakage = current(data.leakage);
    pin.sink_current = current(data.sink_current);
    pin.current_max = current(data.current_max);
    pin.current_source = data
        .current_source
        .map(|allowed| Fact::new(allowed, source()).with_note(data.doc.clone()));
    if pin.pull.is_none() {
        pin.pull = data.pull.clone().map(|pull| {
            let doc = pull.doc.clone();
            Fact::new(pull, source()).with_note(doc)
        });
    }
}

/// The levels of a CMOS input for a digital pin without data
pub fn assume_cmos(pin: &mut Pin, name: &str, part_text: &str, context: &Context) {
    let digital = matches!(
        pin.what.as_ref().map(|f| f.value),
        Some(
            PinUse::Data
                | PinUse::ChipSelect { .. }
                | PinUse::WriteProtect { .. }
                | PinUse::Hold { .. }
                | PinUse::OutputEnable { .. }
                | PinUse::Mode
                | PinUse::Direction
                | PinUse::Address
                | PinUse::Strap
                | PinUse::Gpio
                | PinUse::ClockIn
        )
    );
    let listens = matches!(
        pin.drive.as_ref().map(|f| f.value),
        Some(Drive::Input | Drive::Bidirectional | Drive::Tristate)
    );
    let stated = pin.vih.is_some() || pin.vil.is_some();
    if !digital || !listens || stated || !is_cmos_part(part_text, context) || is_line(name, context)
    {
        return;
    }
    let level = |share: f64| {
        Some(Fact::new(
            Level::OfSupply(share),
            Provenance::Assumed {
                rule: "CMOS input: low below 0.3, high above 0.7 of the supply".to_owned(),
            },
        ))
    };
    pin.vih = level(0.7);
    pin.vil = level(0.3);
}

/// Inputs that refer to the supply. A converter's control pins have a fixed threshold, DRAM inputs refer to a
/// reference, 74HCT, AHCT and ACT inputs take TTL levels.
fn is_cmos_part(part_text: &str, context: &Context) -> bool {
    let ttl_class = matches!(
        context.class,
        PartClass::Logic {
            family: Some(LogicFamily::Hct | LogicFamily::Ahct | LogicFamily::Act)
        } | PartClass::Memory {
            kind: Some(MemoryKind::Dram)
        }
    );
    let text = part_text.to_uppercase();
    let ttl_name = [
        "74HCT", "74AHCT", "74ACT", "74VHCT", "74LS", "74ALS", "74ABT",
    ]
    .iter()
    .any(|family| text.contains(family));
    context.class.is_ic() && context.family != Family::Converter && !ttl_class && !ttl_name
}

/// A pin on a differential pair or bus with levels of its own (USB, CAN, RS-485, Ethernet), or an input of a
/// driver array
fn is_line(name: &str, context: &Context) -> bool {
    let bus = interface_signals([name]).iter().any(|s| {
        matches!(
            s,
            Signal::UsbDp | Signal::UsbDm | Signal::CanH | Signal::CanL
        )
    });
    bus || alternates(name).iter().any(|function| {
        let plain = plain(function);
        let half = context.is_pair(function)
            || matches!(stem(&plain), "TXP" | "TXN" | "RXP" | "RXN" | "DP" | "DM");
        let bus_line = context.family == Family::Transceiver
            && matches!(plain.as_str(), "A" | "B" | "Y" | "Z" | "LIN");
        let driver = context.family == Family::Generic && stem(&plain) == "I" && plain != "I";
        half || bus_line || driver
    })
}
