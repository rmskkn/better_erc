//! `LIB-4` Wrong pin electrical type

use crate::meta::*;
use crate::package_pins::{Wanted, exposed_pads, from_entry};
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::power_tree::ConverterKind;
use erc_model::{EcadPinType, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib4;

static META: CheckMeta = CheckMeta {
    id: "LIB-4",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PinRoles, Need::PartDb],
    overlaps: &[],
    params: &[],
};

/// How many pins a message names before it gives their number
const NAMED_MAX: usize = 8;

/// The figures only an entry of a regulator with an output of its own has
const REGULATOR_FIGURES: &[&str] = &["vout", "vfb", "dropout", "output_cap"];

/// What the part data makes of a pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    TiedPad,
    FreePad,
    Supply,
    RegulatorOutput,
    Input,
    Gpio,
}

impl Role {
    /// Whether the electrical type fits the role
    fn fits(self, etype: EcadPinType) -> bool {
        use EcadPinType as T;
        match self {
            Role::TiedPad => matches!(etype, T::PowerIn | T::Passive | T::Free | T::Unspecified),
            Role::FreePad => matches!(
                etype,
                T::PowerIn | T::Passive | T::Free | T::Unspecified | T::NoConnect
            ),
            Role::Supply => matches!(etype, T::PowerIn | T::PowerOut),
            Role::RegulatorOutput => etype == T::PowerOut,
            Role::Input => matches!(
                etype,
                T::Input | T::Bidirectional | T::TriState | T::OpenCollector | T::OpenEmitter
            ),
            Role::Gpio => matches!(etype, T::Bidirectional | T::TriState),
        }
    }

    /// Whether a second pin of the same name on the same net may carry the type for both: stacked pins
    fn shared(self) -> bool {
        matches!(self, Role::Supply | Role::RegulatorOutput)
    }

    fn text(self) -> &'static str {
        match self {
            Role::TiedPad | Role::FreePad => "an exposed pad",
            Role::Supply => "a supply pin",
            Role::RegulatorOutput => "a regulator's output",
            Role::Input => "a logic input",
            Role::Gpio => "a GPIO",
        }
    }

    fn fix(self) -> &'static str {
        match self {
            Role::TiedPad | Role::FreePad => "type the pad power_in or passive in the library",
            Role::Supply => "type the pin power_in in the library",
            Role::RegulatorOutput => "type the pin power_out in the library",
            Role::Input => "type the pin input in the library, bidirectional if it drives",
            Role::Gpio => "type the pin bidirectional in the library",
        }
    }
}

/// A pin's role and where the data states it
struct Stated {
    role: Role,
    doc: String,
    source: Provenance,
}

/// The roles the part data and the MCU pin table state, by pin: the first statement on a pin counts
fn stated(cx: &Ctx, part: PartId) -> BTreeMap<PinId, Stated> {
    let b = cx.board();
    let mut out: BTreeMap<PinId, Stated> = BTreeMap::new();
    let mut add = |pin: PinId, role: Role, doc: &str, source: &Provenance| {
        out.entry(pin).or_insert_with(|| Stated {
            role,
            doc: doc.to_owned(),
            source: source.clone(),
        });
    };
    for pad in exposed_pads(cx, part) {
        let role = match pad.wanted {
            Wanted::Tied(_) => Role::TiedPad,
            Wanted::Open | Wanted::Free => Role::FreePad,
        };
        for pin in &pad.pins {
            add(*pin, role, pad.doc, &pad.source);
        }
    }
    if let Some(entry) = cx.part_data().get(part) {
        let source = from_entry(entry);
        for data in &entry.data.pins {
            let Some(supply) = &data.supply else {
                continue;
            };
            for pin in named_pins(cx.view(), part, std::slice::from_ref(supply)) {
                add(pin, Role::Supply, &data.doc, &source);
            }
        }
        let figure = REGULATOR_FIGURES
            .iter()
            .find_map(|key| entry.data.figures.get(*key));
        let linear = cx
            .power_tree()
            .of_part(part)
            .any(|c| matches!(c.kind, ConverterKind::Linear));
        if let Some(figure) = figure.filter(|_| linear) {
            let outputs = cx
                .pins()
                .of_part(cx.view(), part, |u| u == PinUse::PowerOutput);
            for pin in outputs {
                add(pin, Role::RegulatorOutput, &figure.doc, &source);
            }
        }
    }
    for pin in &b.part(part).pins {
        let Some(model) = cx.pins().get(*pin) else {
            continue;
        };
        let threshold = [&model.vih, &model.vil]
            .into_iter()
            .flatten()
            .find(|level| matches!(level.source, Provenance::PartDb { .. }));
        if let Some(level) = threshold {
            let doc = level.note.as_deref().unwrap_or("input threshold");
            add(*pin, Role::Input, doc, &level.source);
        }
        let reset = matches!(cx.pins().what(*pin), Some(PinUse::Reset { .. }));
        let gpio = cx.mcu_pins().pins.get(pin).map(|mcu| mcu.gpio.as_str());
        if let Some(gpio) = gpio.filter(|g| !g.is_empty() && !reset) {
            let source = Provenance::Vendor {
                name: "MCU pin data".to_owned(),
            };
            add(*pin, Role::Gpio, gpio, &source);
        }
    }
    out
}

/// The type of a pin that does not fit its role
fn wrong_type(cx: &Ctx, pin: PinId, role: Role) -> Option<EcadPinType> {
    let b = cx.board();
    let own = b.pin(pin);
    // An alternate function chosen on the sheet, or internals the project states, have a type of their own
    if own.alt.is_some() || b.internals.role(pin).is_some() {
        return None;
    }
    let etype = *own.etype.get()?;
    if role.fits(etype) {
        return None;
    }
    let stacked = role.shared()
        && own.net.is_some()
        && b.part(own.part).pins.iter().map(|p| b.pin(*p)).any(|p| {
            p.net == own.net
                && p.name == own.name
                && p.etype.get().is_some_and(|other| role.fits(*other))
        });
    (!stacked).then_some(etype)
}

/// A library symbol, the role its pins have and the type it gives them
type Mistyped<'c> = (&'c str, Role, EcadPinType);

impl Check for Lib4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins of fitted parts whose role the part data or the MCU's pin table states and whose electrical type does
    /// not fit it: one finding per library symbol, role and type, for all the parts drawn with the symbol
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut found: BTreeMap<Mistyped, Vec<(PinId, Stated)>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            for (pin, stated) in stated(cx, part) {
                if let Some(etype) = wrong_type(cx, pin, stated.role) {
                    found
                        .entry((b.part(part).lib_id.as_str(), stated.role, etype))
                        .or_default()
                        .push((pin, stated));
                }
            }
        }
        found
            .into_iter()
            .map(|((symbol, role, etype), pins)| {
                let ids: Vec<PinId> = pins.iter().map(|(pin, _)| *pin).collect();
                let parts: BTreeSet<PartId> = ids.iter().map(|p| b.pin(*p).part).collect();
                let names = if ids.len() > NAMED_MAX {
                    format!(
                        "{} pins of {}",
                        ids.len(),
                        designators(cx, parts.iter().copied())
                    )
                } else {
                    pin_list(cx, &ids)
                };
                let mut f = cx
                    .finding(&META)
                    .parts(parts)
                    .message(format!(
                        "symbol {symbol} types {names} as {}, but the part data makes it {}",
                        etype.name(),
                        role.text()
                    ))
                    .pins(ids);
                for (pin, stated) in pins.into_iter().take(NAMED_MAX) {
                    f = f.fact(
                        b.pin_name(pin),
                        format!("{} ({})", role.text(), stated.doc),
                        stated.source,
                    );
                }
                f.fix(role.fix()).build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib4));

#[cfg(test)]
mod tests {
    #[test]
    fn types_against_the_part_data() {
        // U1 and U2, one symbol: inputs typed passive. U3: the exposed pad typed as an output. U4: the supply typed
        // passive. Right: U5, with the types the data gives, and U6, a part without data
        let found = crate::testing::fingerprints(&super::Lib4, "lib-4_pin_types");
        assert_eq!(
            found,
            [
                "LIB-4:part U1|part U2|pin U1.4|pin U2.4",
                "LIB-4:part U3|pin U3.17",
                "LIB-4:part U4|pin U4.8",
            ],
            "{found:?}"
        );
    }
}
