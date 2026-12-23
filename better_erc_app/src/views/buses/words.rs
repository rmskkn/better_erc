//! The words that the table and the diagram share.

use super::query::BusPart;
use better_erc::model::system::primary_name;
use better_erc::workspace::query::{I2cBusRow, I2cDeviceRow, I2cNodeKind, I2cPullUp, Named};

pub(super) const NO_ADDRESS: &str = "The part data gives no I2C address for this part.";
pub(super) const CONTROLLER: &str =
    "It runs firmware: it is taken for the bus's controller, which needs no address.";
pub(super) const NO_PULL_UP: &str = "berc finds no resistor pair from SCL and SDA to one rail, on none of the boards the bus runs over.";
pub(super) const NO_SUPPLY: &str = "berc finds no supply rail of this part.";

/// A part's address: `0x48`, or `0x48 or 0x49` when its straps leave both possible
pub(super) fn address(device: &I2cDeviceRow) -> Option<String> {
    let run = |first: u8| match device.count {
        0 | 1 => format!("0x{first:02X}"),
        n => format!("0x{first:02X} to 0x{:02X}", first.saturating_add(n - 1)),
    };
    if let Some(address) = device.address {
        return Some(run(address));
    }
    let possible: Vec<String> = device.possible.iter().map(|a| run(*a)).collect();
    match &possible[..] {
        [] => None,
        [one] => Some(one.clone()),
        [some @ .., last] => Some(format!("{} or {last}", some.join(", "))),
    }
}

/// What is to say of an address besides its number
pub(super) fn address_help(device: &I2cDeviceRow) -> String {
    let mut said = match (device.address, &device.possible[..]) {
        (None, [_, _, ..]) => {
            "Possible addresses: berc cannot tell which one the straps set.".to_owned()
        }
        _ => "7-bit address".to_owned(),
    };
    if !device.shared.is_empty() {
        let shared: Vec<String> = device.shared.iter().map(|a| format!("0x{a:02X}")).collect();
        said += &format!(
            "\nEvery part of its type answers at {} too.",
            shared.join(", ")
        );
    }
    if !device.doc.is_empty() {
        said += &format!("\n{}", device.doc);
    }
    said
}

/// The values of a pull-up pair: one when both are the same
pub(super) fn pull_up_value(pull_up: &I2cPullUp) -> Option<String> {
    match (&pull_up.scl_value, &pull_up.sda_value) {
        (Some(scl), Some(sda)) if scl == sda => Some(scl.clone()),
        (None, None) => None,
        (scl, sda) => {
            let or_dash = |v: &Option<String>| v.clone().unwrap_or_else(|| "—".to_owned());
            Some(format!("{} / {}", or_dash(scl), or_dash(sda)))
        }
    }
}

/// Why a bus has no pull-up of its own: a tied bus has those of the one it is tied to
pub(super) fn no_pull_up(bus: &I2cBusRow) -> String {
    match &bus.joined[..] {
        [] => NO_PULL_UP.to_owned(),
        joined => format!(
            "No pull-ups of its own: it is one electrical bus with {}.",
            joined.join(", ")
        ),
    }
}

/// What a part does on a bus, when it is not a device with an address
pub(super) fn role(part: &BusPart) -> Option<&'static str> {
    match part.node.kind {
        I2cNodeKind::Device if part.is_controller => Some("controller"),
        I2cNodeKind::Device if part.crossing.is_some() => Some("multiplexer"),
        I2cNodeKind::Device => None,
        I2cNodeKind::Connector => Some("connector"),
        I2cNodeKind::TestPoint => Some("test point"),
        I2cNodeKind::Translator => Some("translator"),
        I2cNodeKind::DiscreteTranslator => Some("transistor translator"),
        I2cNodeKind::Tie => Some("in series"),
        I2cNodeKind::Unknown => Some("other part"),
    }
}

/// Names in a row: `U1, U2`
pub(super) fn names<'a>(
    parts: impl IntoIterator<Item = &'a better_erc::workspace::query::Named>,
) -> String {
    let names: Vec<&str> = parts.into_iter().map(|p| p.name.as_str()).collect();
    names.join(", ")
}

/// Whether it is a multiplexer on the bus where it answers
pub(super) fn is_addressed_switch(part: &BusPart) -> bool {
    part.crossing.is_some() && part.node.device.is_some()
}

/// The name a net goes by on its own board, without those of the boards it is joined to
pub(super) fn own_name(net: &Named) -> &str {
    primary_name(&net.name)
}

/// Why a check did not run, without what its page adds in Markdown about what it looks at
pub(super) fn reason(hint: &str) -> String {
    let why = hint
        .split_once(" (the check looks at: ")
        .map_or(hint, |(why, _)| why);
    why.replace('`', "")
}
