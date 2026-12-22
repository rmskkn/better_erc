//! `WIRE-9` No-connect flag on a pin that must be tied

use crate::meta::*;
use crate::package_pins::{Wanted, connected, exposed_pads, from_entry};
use crate::ser::spi_lines::must_be_set;
use crate::text::pin_list;
use crate::{Availability, Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_model::part_data::{RequiredKind, RequiredTo};
use erc_model::{PartId, PinId, Provenance, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Wire9;

static META: CheckMeta = CheckMeta {
    id: "WIRE-9",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Drawing,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The checks that report an open control input whose datasheet forbids it, with or without a flag
const OPEN_INPUT_CHECKS: &[&str] = &[
    "ANA-11", "CLK-13", "I2C-17", "IO-12", "IO-14", "MEM-4", "MEM-11", "RAIL-14", "RAIL-17",
    "RAIL-24", "SEQ-2", "SER-15", "SER-17", "SER-19",
];

/// Why a pin must be connected
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reason {
    Ground,
    Tied,
    Supply,
    Input,
}

impl Reason {
    fn of_tie(to: &RequiredTo) -> Reason {
        match to {
            RequiredTo::Ground => Reason::Ground,
            RequiredTo::Supply | RequiredTo::Pin(_) => Reason::Tied,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Reason::Ground => "the datasheet requires a connection to ground",
            Reason::Tied => "the datasheet requires a connection",
            Reason::Supply => "the part takes its supply there",
            Reason::Input => "the datasheet does not allow the input open",
        }
    }

    fn fix(self) -> &'static str {
        match self {
            Reason::Ground => "remove the flag and connect the pin to ground",
            Reason::Tied => "remove the flag and connect the pin as the datasheet says",
            Reason::Supply => "remove the flag and connect the pin to its supply",
            Reason::Input => "remove the flag and tie an unused input to ground or the supply",
        }
    }
}

/// What the part data says of a pin that must be connected
struct Must {
    reason: Reason,
    doc: String,
    source: Provenance,
}

/// The pins of a part that its data says must be connected, each with the first statement on it
fn must_connect(cx: &Ctx, part: PartId) -> BTreeMap<PinId, Must> {
    let mut out: BTreeMap<PinId, Must> = BTreeMap::new();
    let Some(entry) = cx.part_data().get(part) else {
        return out;
    };
    let mut add = |pins: &[PinId], reason: Reason, doc: &str, source: &Provenance| {
        for pin in pins {
            out.entry(*pin).or_insert_with(|| Must {
                reason,
                doc: doc.to_owned(),
                source: source.clone(),
            });
        }
    };
    for pad in exposed_pads(cx, part) {
        if let Wanted::Tied(to) = pad.wanted {
            add(&pad.pins, Reason::of_tie(to), pad.doc, &pad.source);
        }
    }
    let source = from_entry(entry);
    for tie in &entry.data.required {
        if tie.kind == RequiredKind::Tie {
            let pins = named_pins(cx.view(), part, &tie.pins);
            add(&pins, Reason::of_tie(&tie.to), &tie.doc, &source);
        }
    }
    for data in &entry.data.pins {
        if let Some(supply) = &data.supply {
            let pins = named_pins(cx.view(), part, std::slice::from_ref(supply));
            add(&pins, Reason::Supply, &data.doc, &source);
        }
    }
    for pin in &cx.board().part(part).pins {
        if let Some(open) = must_be_set(cx, *pin) {
            let doc = open.note.as_deref().unwrap_or("part data");
            add(&[*pin], Reason::Input, doc, &open.source);
        }
    }
    out
}

/// The pins the [`OPEN_INPUT_CHECKS`] that run on this board report
fn reported_open(cx: &Ctx) -> BTreeSet<PinId> {
    let runs = |check: &&'static dyn Check| {
        let meta = check.meta();
        !cx.config().disabled.contains(meta.id)
            && !meta
                .needs
                .iter()
                .any(|n| matches!(cx.availability(*n), Availability::Missing { .. }))
    };
    OPEN_INPUT_CHECKS
        .iter()
        .filter_map(|id| crate::meta::check(id))
        .filter(runs)
        .flat_map(|check| check.run(cx))
        .flat_map(|finding| finding.subjects)
        .filter_map(|s| match s.subject {
            Subject::Pin(_, pin) => Some(pin),
            _ => None,
        })
        .collect()
}

impl Check for Wire9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins with a no-connect flag and nothing else on their net that the part data ties to a net, names as a
    /// supply or forbids to leave open: one finding per part and reason. A pin that is connected in spite of its flag
    /// is WIRE-7's; an open control input that another check reports is left to it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut found: BTreeMap<(PartId, Reason), Vec<(PinId, Must)>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            let pins = &b.part(part).pins;
            if !pins.iter().any(|p| b.pin(*p).no_connect) {
                continue;
            }
            for (pin, must) in must_connect(cx, part) {
                if b.pin(pin).no_connect && connected(cx, pin, &[pin]).is_none() {
                    found
                        .entry((part, must.reason))
                        .or_default()
                        .push((pin, must));
                }
            }
        }
        if found.keys().any(|(_, reason)| *reason == Reason::Input) {
            let reported = reported_open(cx);
            for ((_, reason), pins) in &mut found {
                pins.retain(|(pin, _)| *reason != Reason::Input || !reported.contains(pin));
            }
        }
        found
            .into_iter()
            .filter(|(_, pins)| !pins.is_empty())
            .map(|((part, reason), pins)| {
                let ids: Vec<PinId> = pins.iter().map(|(pin, _)| *pin).collect();
                let has = if ids.len() == 1 { "has" } else { "have" };
                let mut f = cx
                    .finding(&META)
                    .part(part)
                    .message(format!(
                        "{} {has} a no-connect flag, but {}",
                        pin_list(cx, &ids),
                        reason.text()
                    ))
                    .pins(ids);
                for (pin, must) in pins {
                    f = f.fact(
                        b.pin_name(pin),
                        format!("must be connected ({})", must.doc),
                        must.source,
                    );
                }
                f.fix(reason.fix()).build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Wire9));

#[cfg(test)]
mod tests {
    #[test]
    fn flags_on_pins_that_must_be_tied() {
        // U1: the inputs of its unused gate; U2: the exposed pad; U3: the supply; U4: the ground pin. Right: U5 with
        // its unused inputs tied and only the output flagged, U6 whose pad must stay open. U7's flagged pin is on a
        // label with R1, which is WIRE-7's
        let found = crate::testing::fingerprints(&super::Wire9, "wire-9_flagged_required_pins");
        assert_eq!(
            found,
            [
                "WIRE-9:part U1|pin U1.5|pin U1.6",
                "WIRE-9:part U2|pin U2.17",
                "WIRE-9:part U3|pin U3.8",
                "WIRE-9:part U4|pin U4.13",
            ],
            "{found:?}"
        );
    }
}
