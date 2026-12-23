//! Which gate belongs to which source and drain on a part with one or more transistors.

use super::{PinUse, Pins};
use erc_model::{PartId, PinId, PinInst, View};
use std::collections::BTreeSet;

/// The pins of one transistor
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransistorPins {
    /// The gate or base
    pub control: PinId,
    /// The source or emitter pins
    pub source: Vec<PinId>,
    /// The drain or collector pins
    pub drain: Vec<PinId>,
}

/// What tells one transistor's pins from another's
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Unit,
    /// The number in the pin's name (`G1`, `1G`)
    Number,
}

impl Key {
    fn of(self, pin: &PinInst) -> Option<u32> {
        match self {
            Key::Unit => (pin.unit != 0).then_some(pin.unit),
            Key::Number => {
                let digits: String = pin.name.chars().filter(char::is_ascii_digit).collect();
                digits.parse().ok()
            }
        }
    }
}

pub fn transistors(pins: &Pins, view: View, part: PartId) -> Vec<TransistorPins> {
    let of =
        |wanted: fn(PinUse) -> bool| -> Vec<PinId> { pins.of_part(view, part, wanted).collect() };
    let controls = of(|u| matches!(u, PinUse::Gate | PinUse::Base));
    let sources = of(|u| matches!(u, PinUse::Source | PinUse::Emitter));
    let drains = of(|u| matches!(u, PinUse::Drain | PinUse::Collector));
    let Some(first) = controls.first() else {
        return Vec::new();
    };
    let key_of = |key: Key, pin: &PinId| key.of(view.board.pin(*pin));
    let key = [Key::Unit, Key::Number].into_iter().find(|key| {
        let keys: BTreeSet<u32> = controls.iter().filter_map(|c| key_of(*key, c)).collect();
        keys.len() == controls.len()
    });
    // Without numbers, gates on one net are the pads of one gate. `G1` and `G2` are two, also with both on one rail
    let net = |pin: &PinId| view.board.pin(*pin).net;
    let pads = net(first).is_some() && controls.iter().all(|c| net(c) == net(first));
    if controls.len() == 1 || key.is_none() && pads {
        return vec![TransistorPins {
            control: *first,
            source: sources,
            drain: drains,
        }];
    }
    let Some(key) = key else {
        return Vec::new();
    };
    // A pin without a key is common to all (one `S` for two gates)
    let own = |control: &PinId, all: &[PinId]| -> Vec<PinId> {
        let wanted = key_of(key, control);
        all.iter()
            .filter(|p| key_of(key, p).is_none_or(|k| Some(k) == wanted))
            .copied()
            .collect()
    };
    controls
        .iter()
        .map(|control| TransistorPins {
            control: *control,
            source: own(control, &sources),
            drain: own(control, &drains),
        })
        .collect()
}
