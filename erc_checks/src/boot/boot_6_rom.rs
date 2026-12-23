//! The interfaces that the ROM bootloaders of a board's MCUs listen on, by board pin, for `BOOT-6`, `IO-9` and
//! `SER-21`

use crate::Ctx;
use erc_model::part_data::{PartEntry, RomInterface};
use erc_model::{PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// One interface of a ROM bootloader on the board
pub(crate) struct RomPort<'c> {
    pub mcu: PartId,
    pub data: &'c RomInterface,
    /// The pins of `data.pins`, in that order
    pub pins: Vec<PinId>,
}

/// The ROM bootloader interfaces of the fitted MCUs with such data, by MCU. An interface is left out when one of its
/// pins is not found, or when the package joins it with another pin of the bootloader (PA9 and PA11 on one pad).
pub(crate) fn rom_ports<'c>(cx: &'c Ctx) -> Vec<RomPort<'c>> {
    cx.part_data()
        .entries
        .iter()
        .filter(|(part, _)| cx.fitted(**part))
        .flat_map(|(part, entry)| ports_of(cx, *part, entry))
        .collect()
}

fn ports_of<'c>(cx: &Ctx, mcu: PartId, entry: &'c PartEntry) -> Vec<RomPort<'c>> {
    let interfaces = &entry.data.rom_interfaces;
    let named: BTreeMap<&str, Vec<PinId>> = interfaces
        .iter()
        .flat_map(|i| &i.pins)
        .map(|name| (name.as_str(), pins_named(cx, mcu, name)))
        .collect();
    let found: BTreeMap<&str, PinId> = named
        .keys()
        .filter_map(|name| Some((*name, only_pin(&named, name)?)))
        .collect();
    let shared = |name: &str, pin: PinId| found.iter().any(|(n, p)| *n != name && *p == pin);
    interfaces
        .iter()
        .filter_map(|data| {
            let pins = data
                .pins
                .iter()
                .map(|name| {
                    let pin = *found.get(name.as_str())?;
                    (!shared(name, pin)).then_some(pin)
                })
                .collect::<Option<Vec<PinId>>>()?;
            Some(RomPort { mcu, data, pins })
        })
        .collect()
}

/// The pins with `name` among the words of theirs: `PA9/UCPD1_DBCC1` and `PA11 [PA9]` for `PA9`
fn pins_named(cx: &Ctx, part: PartId, name: &str) -> Vec<PinId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|pin| {
            b.pin(*pin)
                .name
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case(name))
        })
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
        let open = BTreeMap::from([("PA9", vec![a, b])]);
        assert_eq!(only_pin(&open, "PA9"), None);
    }
}
