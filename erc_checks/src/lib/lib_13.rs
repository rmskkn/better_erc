//! `LIB-13` Units of one multi-unit symbol with different footprints, values or power nets

use super::lib_13_nets::{drawn_unit, repeated_pins};
use super::lib_14::unit_name;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::geometry::DrawnSymbol;
use erc_model::{NetId, PartId, Provenance, SheetId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib13;

static META: CheckMeta = CheckMeta {
    id: "LIB-13",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Variant, Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// The fields that describe the part as a whole
const FIELDS: [&str; 2] = ["Value", "Footprint"];

/// A field's text as the unit states it, `None` for an empty one or one the symbol lacks
fn stated<'a>(symbol: &'a DrawnSymbol, field: &str) -> Option<&'a str> {
    let text = if field == "Value" {
        symbol.value.as_str()
    } else {
        let drawn = symbol.fields.iter().find(|f| f.name == field)?;
        let text = drawn.text.text.as_str();
        // A field drawn with its name reads `Footprint: ...`
        text.strip_prefix(field)
            .and_then(|t| t.strip_prefix(": "))
            .unwrap_or(text)
    };
    Some(text.trim()).filter(|t| !t.is_empty())
}

/// One placed unit: its name, its sheet and how it is drawn
struct Unit<'a> {
    name: String,
    sheet: SheetId,
    symbol: &'a DrawnSymbol,
}

/// `TLV9062 (unit A, C), TLV9064 (unit B)` for a field the units state differently, `None` when they agree
fn split(units: &[Unit], field: &str) -> Option<String> {
    let mut by_text: Vec<(&str, Vec<&str>)> = Vec::new();
    for u in units {
        let Some(text) = stated(u.symbol, field) else {
            continue;
        };
        match by_text.iter_mut().find(|(t, _)| *t == text) {
            Some((_, names)) => names.push(u.name.as_str()),
            None => by_text.push((text, vec![u.name.as_str()])),
        }
    }
    (by_text.len() > 1).then(|| {
        by_text
            .iter()
            .map(|(text, names)| format!("{text} (unit {})", names.join(", ")))
            .collect::<Vec<_>>()
            .join(", ")
    })
}

/// The units of `part` when it is a multi-unit symbol; empty when its designator joins different symbols, which is
/// a duplicate reference and no disagreement between units
fn units<'a>(cx: &Ctx<'a>, part: PartId) -> Vec<Unit<'a>> {
    let b = cx.board();
    let p = b.part(part);
    let Some(def) = p.symbol.map(|s| &b.symbols[s.index()]) else {
        return Vec::new();
    };
    if def.units < 2 || p.units.len() < 2 {
        return Vec::new();
    }
    let units: Vec<Unit> = p
        .units
        .iter()
        .filter_map(|u| {
            Some(Unit {
                name: unit_name(&def.unit_names, u.unit),
                sheet: u.sheet,
                symbol: drawn_unit(cx, u)?,
            })
        })
        .collect();
    if units.iter().any(|u| u.symbol.lib_id != p.lib_id) {
        return Vec::new();
    }
    units
}

/// The finding of a part whose units state different values or footprints
fn fields_finding(cx: &Ctx, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let units = units(cx, part);
    let mut differ = Vec::new();
    let mut fields = Vec::new();
    for field in FIELDS {
        if let Some(text) = split(&units, field) {
            differ.push(format!("{field} {text}"));
            fields.push(field);
        }
    }
    if differ.is_empty() {
        return None;
    }
    let mut f = cx.finding(&META).part(part).message(format!(
        "{}: the units of one part disagree: {}",
        b.part(part).designator,
        differ.join("; ")
    ));
    for field in fields {
        for u in &units {
            if let Some(text) = stated(u.symbol, field) {
                f = f.fact(
                    format!("unit {} {field}", u.name),
                    text,
                    Provenance::Schematic {
                        file: b.sheet(u.sheet).file.clone(),
                    },
                );
            }
        }
    }
    Some(
        f.fix("set the same value and footprint on every unit (Edit Symbol Fields does all of them at once)")
            .build(),
    )
}

impl Check for Lib13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted multi-unit parts whose placed units state different Value or Footprint texts (an empty one states
    /// nothing), one finding per part; and each pin number several units share that is drawn on different nets in
    /// two of them, one finding per pin. A shared pin whose net the drawing does not tell is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out: Vec<Finding> = cx
            .view()
            .fitted_components()
            .filter_map(|p| fields_finding(cx, p))
            .collect();
        for shared in repeated_pins(cx) {
            if !cx.fitted(shared.part) {
                continue;
            }
            let part = b.part(shared.part);
            let mut by_net: BTreeMap<NetId, BTreeSet<u32>> = BTreeMap::new();
            for n in &shared.nets {
                by_net.entry(n.net).or_default().insert(n.unit);
            }
            let units: BTreeSet<u32> = shared.nets.iter().map(|n| n.unit).collect();
            if by_net.len() < 2 || units.len() < 2 {
                continue;
            }
            let Some(pin) = b.pins_by_number(shared.part, &shared.number).next() else {
                continue;
            };
            let names = part
                .symbol
                .map_or(&[][..], |s| &b.symbols[s.index()].unit_names[..]);
            let drawn: Vec<String> = by_net
                .iter()
                .map(|(net, units)| {
                    let units: Vec<String> = units.iter().map(|u| unit_name(names, *u)).collect();
                    format!("{} (unit {})", b.net(*net).name, units.join(", "))
                })
                .collect();
            out.push(
                cx.finding(&META)
                    .part(shared.part)
                    .pin(pin)
                    .nets(by_net.keys().copied())
                    .message(format!(
                        "{} ({}) is one pin on different nets in different units: {}; the part joins them",
                        b.pin_name(pin),
                        b.pin(pin).name,
                        drawn.join(", ")
                    ))
                    .fix("wire the shared pin to one net in every unit, or give the symbol a separate power unit")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lib13));

#[cfg(test)]
mod tests {
    // U1: unit B has another value. U2: unit C has another footprint. U3: every unit the same (right). U4: unit B
    // states no footprint (right).
    #[test]
    fn unit_fields() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib13, "lib-13_units_disagree"),
            ["LIB-13:part U1", "LIB-13:part U2"]
        );
    }

    /// A symbol of the library `T`: one pin in each of units 1 and 2, pin 14 in both
    const LIBRARY: &str = r#"
        (symbol "T:INV" (in_bom yes) (on_board yes)
            (property "Reference" "U" (at 0 0 0))
            (property "Value" "INV" (at 0 0 0))
            (symbol "INV_0_1"
                (pin power_in line (at -7.62 5.08 0) (length 1.27) (name "VCC") (number "14")))
            (symbol "INV_1_1"
                (pin input line (at -7.62 0 0) (length 1.27) (name "A") (number "1")))
            (symbol "INV_2_1"
                (pin input line (at -7.62 0 0) (length 1.27) (name "B") (number "3"))))"#;

    /// Two units of U1 with pin 14 labelled `first` in unit A and `second` in unit B; an empty name: no label
    fn sheet(first: &str, second: &str) -> String {
        let unit = |unit: u32, x: f64| {
            format!(
                r#"(symbol (lib_id "T:INV") (at {x} 50.8 0) (unit {unit}) (in_bom yes) (on_board yes) (dnp no)
                    (uuid "0000000{unit}-0000-4000-8000-000000000013")
                    (property "Reference" "U1" (at {x} 50.8 0))
                    (property "Value" "INV" (at {x} 50.8 0))
                    (instances (project "sheet" (path "/00000000-0000-4000-8000-000000000013"
                        (reference "U1") (unit {unit})))))"#
            )
        };
        let label = |name: &str, x: &str| {
            if name.is_empty() {
                String::new()
            } else {
                format!(r#"(label "{name}" (at {x} 45.72 0))"#)
            }
        };
        format!(
            r#"(kicad_sch (version 20231120) (generator "eeschema")
                (uuid "00000000-0000-4000-8000-000000000013") (paper "A4")
                (lib_symbols {LIBRARY})
                {} {} {} {})"#,
            unit(1, 50.8),
            unit(2, 101.6),
            label(first, "43.18"),
            label(second, "93.98"),
        )
    }

    #[test]
    fn shared_pin_nets() {
        let found =
            |first, second| crate::testing::fingerprints_of(&super::Lib13, &sheet(first, second));
        assert_eq!(
            found("V33", "V50"),
            ["LIB-13:net /V33|net /V50|part U1|pin U1.14"]
        );
        assert!(found("V33", "V33").is_empty());
        assert!(found("V33", "").is_empty(), "the net of unit B is not told");
    }
}
