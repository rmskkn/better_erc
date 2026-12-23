//! What the ROM bootloader does with each pin, from the part data.
//!
//! `erc_checks` matches the names of the part data to pins the same way for `BOOT-6` and `IO-9`, but keeps it to
//! itself.

use better_erc::model::part_data::PartEntry;
use better_erc::model::{Board, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// What the table says of a pin the bootloader leaves alone
pub(super) const NOT_USED: &str = "not used";

/// The pins the ROM bootloader of one part uses
pub(super) struct RomUse {
    /// `USART1, drives high`, with the document that says so
    pub pins: BTreeMap<PinId, (String, String)>,
    /// The pins of an interface that has others missing in the symbol, each with why its use is not known
    pub unsure: BTreeMap<PinId, String>,
    /// What is to know of the pins in neither map
    pub rest: String,
}

/// The use the ROM of `part` makes of its pins; `None` when the part data does not tell
pub(super) fn rom_uses(board: &Board, part: PartId, entry: &PartEntry) -> Option<RomUse> {
    let interfaces = &entry.data.rom_interfaces;
    if interfaces.is_empty() {
        return None;
    }
    let named: BTreeMap<&str, Vec<PinId>> = interfaces
        .iter()
        .flat_map(|i| &i.pins)
        .map(|name| (name.as_str(), pins_named(board, part, name)))
        .collect();
    let found: BTreeMap<&str, PinId> = named
        .keys()
        .filter_map(|name| Some((*name, only_pin(&named, name)?)))
        .collect();
    let is_shared = |name: &str, pin: PinId| found.iter().any(|(n, p)| *n != name && *p == pin);
    let mut uses: BTreeMap<PinId, (Vec<String>, BTreeSet<&str>)> = BTreeMap::new();
    let mut unsure: BTreeMap<PinId, String> = BTreeMap::new();
    for interface in interfaces {
        let pins: Option<Vec<(&String, PinId)>> = interface
            .pins
            .iter()
            .map(|name| {
                let pin = *found.get(name.as_str())?;
                (!is_shared(name, pin)).then_some((name, pin))
            })
            .collect();
        let Some(pins) = pins else {
            let why = format!(
                "The bootloader uses {} on {}, and not each of them is a pin of its own in the symbol",
                interface.name,
                interface.pins.join(", ")
            );
            let there = interface.pins.iter().filter_map(|n| found.get(n.as_str()));
            unsure.extend(there.map(|pin| (*pin, why.clone())));
            continue;
        };
        for (name, pin) in pins {
            let does = match interface.drives_high.contains(name) {
                true => "drives high",
                false => "listens",
            };
            let (texts, docs) = uses.entry(pin).or_default();
            texts.push(format!("{}, {does}", interface.name));
            docs.insert(&interface.doc);
        }
    }
    let pins = uses.into_iter().map(|(pin, (mut texts, docs))| {
        texts.dedup();
        let docs: Vec<&str> = docs.into_iter().collect();
        (pin, (texts.join("; "), docs.join("; ")))
    });
    Some(RomUse {
        pins: pins.collect(),
        unsure,
        rest: "Not among the pins the part data lists; it leaves out the chip select of an SPI"
            .to_owned(),
    })
}

/// The pins with `name` among the words of theirs: `PA9/UCPD1_DBCC1` and `PA11 [PA9]` for `PA9`
fn pins_named(board: &Board, part: PartId, name: &str) -> Vec<PinId> {
    let has_name = |pin: &PinId| {
        board
            .pin(*pin)
            .name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word.eq_ignore_ascii_case(name))
    };
    board
        .part(part)
        .pins
        .iter()
        .copied()
        .filter(has_name)
        .collect()
}

/// The one pin of a name. Where a pin that can be remapped names two GPIOs, it is that of the name with no other pin.
fn only_pin(named: &BTreeMap<&str, Vec<PinId>>, name: &str) -> Option<PinId> {
    let pins = named.get(name)?;
    if let [pin] = pins[..] {
        return Some(pin);
    }
    let taken: BTreeSet<PinId> = named
        .iter()
        .filter(|(other, _)| **other != name)
        .filter_map(|(_, pins)| match pins[..] {
            [pin] => Some(pin),
            _ => None,
        })
        .collect();
    let mut left = pins.iter().copied().filter(|p| !taken.contains(p));
    let pin = left.next()?;
    left.next().is_none().then_some(pin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remapped_pin_belongs_to_the_name_without_another() {
        let (a, b) = (PinId(1), PinId(2));
        let named = BTreeMap::from([("PA9", vec![a, b]), ("PA11", vec![b]), ("PC4", vec![])]);
        assert_eq!(only_pin(&named, "PA9"), Some(a));
        assert_eq!(only_pin(&named, "PA11"), Some(b));
        assert_eq!(only_pin(&named, "PC4"), None);
    }
}
