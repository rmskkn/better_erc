//! Crystals and clock parts as the `CLK` checks read them: a crystal's signal nets, the frequency and load
//! capacitance it states, and which parts are oscillators or clock buffers

use crate::Ctx;
use erc_model::{NetId, NetKind, PartClass, PartId, Provenance, Unit, Value};
use std::collections::BTreeSet;

/// The lowest frequency of a crystal, Hz: a smaller number is one without its unit (`32.768`)
const FREQUENCY_MIN: f64 = 1e4;

/// The load capacitances crystals are made for, farads
const LOAD_MIN: f64 = 1e-12;
const LOAD_MAX: f64 = 1e-10;

/// Fields that state a crystal's load capacitance, lower case, letters only
const LOAD_FIELDS: &[&str] = &["cl", "loadcapacitance", "loadcap", "cload", "capload"];

/// A fitted crystal and the two nets it sits between
pub(super) struct Crystal {
    pub part: PartId,
    pub nets: [NetId; 2],
}

/// The fitted crystals with exactly two nets besides grounds, rails and open pins
pub(super) fn crystals(cx: &Ctx) -> Vec<Crystal> {
    let b = cx.board();
    cx.view()
        .fitted_components()
        .filter(|part| cx.classes().get(*part) == PartClass::Crystal)
        .filter_map(|part| {
            let nets: BTreeSet<NetId> = b
                .part(part)
                .pins
                .iter()
                .filter_map(|p| b.pin(*p).net)
                .filter(|n| !cx.power().is_power_net(*n) && b.net(*n).kind != NetKind::Unconnected)
                .collect();
            let nets: Vec<NetId> = nets.into_iter().collect();
            Some(Crystal {
                part,
                nets: nets.try_into().ok()?,
            })
        })
        .collect()
}

/// A figure a part states, in its base unit, and where
pub(super) struct Stated {
    pub value: f64,
    pub source: Provenance,
}

/// A crystal's frequency in hertz: its value, else the one frequency its texts name
pub(super) fn frequency(cx: &Ctx, part: PartId) -> Option<Stated> {
    let own = cx.values().get(part);
    if let (Some(value), Some(Unit::Hertz), Some(source)) = (own.value, own.unit, &own.source)
        && value >= FREQUENCY_MIN
    {
        return Some(Stated {
            value,
            source: source.clone(),
        });
    }
    texts(cx, part).into_iter().find_map(|(text, source)| {
        let value = written(&text, "mhz")
            .map(|f| f * 1e6)
            .or_else(|| written(&text, "khz").map(|f| f * 1e3))?;
        (value >= FREQUENCY_MIN).then_some(Stated { value, source })
    })
}

/// The load capacitance a crystal is made for, in farads: a field for it, else the part database, else the one
/// capacitance its texts name
pub(super) fn load(cx: &Ctx, part: PartId) -> Option<Stated> {
    let in_range = |value: f64| (LOAD_MIN..=LOAD_MAX).contains(&value);
    let field = cx.board().part(part).fields.iter().find_map(|f| {
        let name: String = f
            .name
            .chars()
            .filter(char::is_ascii_alphabetic)
            .collect::<String>()
            .to_ascii_lowercase();
        if !LOAD_FIELDS.contains(&name.as_str()) {
            return None;
        }
        let fact = cx.view().field_fact(part, &f.name)?;
        let quantity = Value::read(&fact.value, Some(Unit::Farad))
            .value
            .quantity()?;
        (quantity.unit == Unit::Farad && in_range(quantity.value)).then(|| Stated {
            value: quantity.value,
            source: fact.source.clone(),
        })
    });
    let data = || {
        let entry = cx.part_data().get(part)?;
        Some(Stated {
            value: entry.data.figures.get("cap_load")?.typ?,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        })
    };
    field.or_else(data).or_else(|| {
        texts(cx, part).into_iter().find_map(|(text, source)| {
            let value = written(&text, "pf")? * 1e-12;
            in_range(value).then_some(Stated { value, source })
        })
    })
}

/// Whether a part makes or distributes clocks: an oscillator, or an IC whose description says so
pub(super) fn is_clock_part(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    if class == PartClass::Oscillator {
        return true;
    }
    class.is_ic()
        && !class.is_programmable()
        && texts(cx, part).iter().any(|(text, _)| {
            let text = text.to_lowercase();
            text.contains("clock")
                && !text.contains("real-time")
                && !text.contains("real time")
                && [
                    "buffer",
                    "generator",
                    "fanout",
                    "fan-out",
                    "distribution",
                    "synthesizer",
                ]
                .iter()
                .any(|w| text.contains(w))
        })
}

/// What a part says of itself: its value, its description field, its symbol's description
pub(super) fn texts(cx: &Ctx, part: PartId) -> Vec<(String, Provenance)> {
    let b = cx.board();
    let own = cx.values().get(part);
    let value = own.source.clone().map(|s| (own.text.clone(), s));
    let field = cx
        .view()
        .field_fact(part, "Description")
        .map(|f| (f.value.clone(), f.source.clone()));
    let symbol = b.part(part).symbol.map(|s| {
        (
            b.symbols[s.index()].description.clone(),
            Provenance::Derived {
                rule: "the symbol's description".into(),
            },
        )
    });
    value.into_iter().chain(field).chain(symbol).collect()
}

/// The number written before `unit` (lower case) in a text; `None` when several differ
fn written(text: &str, unit: &str) -> Option<f64> {
    let text = text.to_lowercase();
    let mut found: Option<f64> = None;
    for (at, _) in text.match_indices(unit) {
        let after = text[at + unit.len()..].chars().next();
        if after.is_some_and(char::is_alphanumeric) {
            continue;
        }
        let before = text[..at].trim_end();
        let head = before.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
        let Ok(number) = before[head.len()..].parse::<f64>() else {
            continue;
        };
        if found.is_some_and(|f| f != number) {
            return None;
        }
        found = Some(number);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::written;

    #[test]
    fn numbers_before_a_unit() {
        assert_eq!(written("Crystal 12MHz 10 pF ±30ppm", "pf"), Some(10.0));
        assert_eq!(written("Crystal 12MHz 10 pF ±30ppm", "mhz"), Some(12.0));
        assert_eq!(written("CL 12.5pF", "pf"), Some(12.5));
        assert_eq!(written("CL 7 pF or 12.5 pF", "pf"), None);
        assert_eq!(written("Four pin crystal", "pf"), None);
    }
}
