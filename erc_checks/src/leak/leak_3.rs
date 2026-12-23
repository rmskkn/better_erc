//! `LEAK-3` NC pins: set them to analog or pull them

use crate::meta::*;
use crate::text::first_of;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_model::part_data::PartEntry;
use erc_model::{PartId, PinId, Provenance, natural_cmp};
use std::collections::BTreeMap;

pub struct Leak3;

static META: CheckMeta = CheckMeta {
    id: "LEAK-3",
    category: "LEAK",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartDb],
    overlaps: &[],
    params: &[],
};

/// Pins written out in a message; the finding carries all of them
const NAMES_MAX: usize = 8;

/// The unconnected pins of a part that its datasheet says are inputs without a pull from reset on, with where it
/// says so
fn floating<'e>(cx: &Ctx, part: PartId, entry: &'e PartEntry) -> BTreeMap<PinId, &'e str> {
    let mut out = BTreeMap::new();
    for data in &entry.data.pins {
        if data.reset_input != Some(true) {
            continue;
        }
        // One name at a time: over a whole list the best match of any name would hide the others
        for name in &data.names {
            for pin in named_pins(cx.view(), part, std::slice::from_ref(name)) {
                if connected(cx, pin).is_none() {
                    out.insert(pin, data.doc.as_str());
                }
            }
        }
    }
    out
}

impl Check for Leak3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The fitted parts with unconnected pins that the part data marks as inputs with nothing to hold them from reset
    /// on (`reset_input`): one finding for each part
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            if !cx.fitted(*part) {
                continue;
            }
            let pins = floating(cx, *part, entry);
            let Some(doc) = pins.values().next() else {
                continue;
            };
            let mut names: Vec<&str> = pins.keys().map(|p| b.pin(*p).name.as_str()).collect();
            names.sort_by(|x, y| natural_cmp(x, y));
            let designator = &b.part(*part).designator;
            let (noun, verb) = match names.len() {
                1 => ("unconnected pin", "is a floating input"),
                _ => ("unconnected pins", "are floating inputs"),
            };
            out.push(
                cx.finding(&META)
                    .part(*part)
                    .related_pins(pins.keys().copied())
                    .message(format!(
                        "{designator}: {} {noun} {verb} from reset on, and may draw current and toggle with noise until firmware sets them up: {}",
                        names.len(),
                        first_of(&names, NAMES_MAX)
                    ))
                    .fact(
                        format!("{designator} pins after reset"),
                        format!("input without a pull ({doc})"),
                        Provenance::PartDb {
                            file: entry.file.clone(),
                            entry: entry.entry.clone(),
                        },
                    )
                    .input("pins", names.join(", "))
                    .fix(
                        "have the firmware set unused pins to analog mode, or to an output driven low, early after reset; where it cannot, hold them with a pull",
                    )
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Leak3));

#[cfg(test)]
mod tests {
    // U1: spare pins of an MCU that resets them to floating inputs. U2: the same MCU with all of them connected
    // (right). U3, U5: an MCU that resets its pins to analog mode, with spare pins on U5 (right). U4: not fitted.
    #[test]
    fn spare_pins() {
        let found = crate::testing::fingerprints(&super::Leak3, "leak-3_spare_pins");
        assert_eq!(found, ["LEAK-3:part U1"], "{found:?}");
    }
}
