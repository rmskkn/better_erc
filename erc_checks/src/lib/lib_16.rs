//! `LIB-16` Symbol pin without a footprint pad, pad without a pin, or a pin mapped to a pad twice

use super::lib_13_nets::repeated_pins;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::package::peg_name;
use erc_model::layout::{Footprint, Layout, Pad, PadId};
use erc_model::{Board, EcadPinType, NetId, PartId, PinId, Provenance, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib16;

static META: CheckMeta = CheckMeta {
    id: "LIB-16",
    category: "LIB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout, Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// How many pins or pads a message names before it counts the rest
const NAMED_MAX: usize = 12;

/// `a, b, c` or, past [`NAMED_MAX`], `a, b, ... and 7 more`
fn list(names: &[String]) -> String {
    let shown = names
        .iter()
        .take(NAMED_MAX)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    match names.len().saturating_sub(NAMED_MAX) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// A pin with its name as a message writes it: `U1.5 (OUT)`
fn pin_text(b: &Board, pin: PinId) -> String {
    let name = &b.pin(pin).name;
    if name.is_empty() {
        b.pin_name(pin)
    } else {
        format!("{} ({name})", b.pin_name(pin))
    }
}

/// Whether the pin's net reaches another pin
fn wired(b: &Board, pin: PinId) -> bool {
    b.pin(pin).net.is_some_and(|n| b.net(n).pins.len() > 1)
}

/// The pins of `part` whose number no pad of the footprint has; a no-connect pin wired to nothing needs none
fn pins_without_pad(b: &Board, part: PartId, numbers: &BTreeSet<&str>) -> Vec<PinId> {
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|q| {
            let pin = b.pin(*q);
            let unused = pin.etype.get() == Some(&EcadPinType::NoConnect) && !wired(b, *q);
            !numbers.contains(pin.number.as_str()) && !unused
        })
        .collect()
}

/// A numbered pad that is soldered or a contact: copper, not a bare hole, not a fiducial
fn electrical(pad: &Pad) -> bool {
    !pad.number.is_empty()
        && pad.kind != "np_thru_hole"
        && pad.layers.iter().any(|l| l.ends_with(".Cu"))
        && !pad
            .property
            .as_deref()
            .is_some_and(|p| p.starts_with("pad_prop_fiducial"))
}

/// A shell, shield or mounting pad, which a symbol may leave out
fn mechanical(pad: &Pad) -> bool {
    pad.property.as_deref() == Some("pad_prop_mechanical") || peg_name(&pad.number)
}

/// The electrical pads of `f` whose number the symbol of `part` does not have, one per number. A pad given a net on
/// the board by hand is connected and left out. Empty when the symbol's numbers are not all known: an unplaced unit
/// with stacked pin numbers (`[1,2]`).
fn pads_without_pin(b: &Board, layout: &Layout, f: &Footprint, part: PartId) -> Vec<PadId> {
    let p = b.part(part);
    let mut numbers: BTreeSet<&str> = p.pins.iter().map(|q| b.pin(*q).number.as_str()).collect();
    if let Some(def) = p.symbol.map(|s| &b.symbols[s.index()]) {
        let placed = |unit: u32| unit == 0 || p.units.iter().any(|u| u.unit == unit);
        if def
            .pins
            .iter()
            .any(|d| d.number.starts_with('[') && !placed(d.unit))
        {
            return Vec::new();
        }
        numbers.extend(def.pins.iter().map(|d| d.number.as_str()));
    }
    if numbers.is_empty() {
        return Vec::new();
    }
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    f.pads
        .iter()
        .copied()
        .filter(|id| {
            let pad = layout.pad(*id);
            electrical(pad)
                && pad.net_name.is_none()
                && !numbers.contains(pad.number.as_str())
                && seen.insert(pad.number.as_str())
        })
        .collect()
}

/// The finding of one placed footprint whose pads and the symbol's pins do not match
fn mismatch(cx: &Ctx, layout: &Layout, f: &Footprint, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let numbers: BTreeSet<&str> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id).number.as_str())
        .collect();
    let pins = pins_without_pad(b, part, &numbers);
    let mut pads = pads_without_pin(b, layout, f, part);
    // Beside a pin without a pad every spare pad may be the one it means, whatever its name
    if pins.is_empty() {
        pads.retain(|id| !mechanical(layout.pad(*id)));
    }
    if pins.is_empty() && pads.is_empty() {
        return None;
    }
    let mut said = Vec::new();
    if !pins.is_empty() {
        let names: Vec<String> = pins.iter().map(|q| pin_text(b, *q)).collect();
        said.push(format!("no pad for {}", list(&names)));
    }
    if !pads.is_empty() {
        let names: Vec<String> = pads
            .iter()
            .map(|id| layout.pad(*id).number.clone())
            .collect();
        said.push(format!("no symbol pin for pad {}", list(&names)));
    }
    let severity = if pins.iter().any(|q| wired(b, *q)) {
        Severity::Error
    } else {
        Severity::Warning
    };
    let finding = cx
        .finding(&META)
        .part(part)
        .pins(pins)
        .severity(severity)
        .message(format!(
            "{} on footprint {}: {}",
            b.part(part).designator,
            f.lib_id,
            said.join("; ")
        ))
        .fact(
            "footprint",
            &f.lib_id,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fix(
            "pick the footprint of the symbol's package, or make the pin and pad numbers match in the library; \
             give an exposed pad a pin",
        );
    let board = cx.board_id;
    Some(
        pads.into_iter()
            .fold(finding, |found, id| found.subject(Subject::Pad(board, id)))
            .build(),
    )
}

impl Check for Lib16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each part's placed footprint: its pad numbers against the symbol's pin numbers, one finding per part. An
    /// error when a pin without a pad is wired to another pin, else a warning. And a pin number drawn twice in one
    /// unit on two nets, which one pad cannot carry. A footprint without pads (a position file's) is not looked at.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let components: BTreeSet<PartId> = cx.components().collect();
        let mut seen: BTreeSet<PartId> = BTreeSet::new();
        let mut out = Vec::new();
        for f in &layout.footprints {
            let Some(part) = f.part.filter(|p| components.contains(p)) else {
                continue;
            };
            if f.pads.is_empty() || !seen.insert(part) {
                continue;
            }
            out.extend(mismatch(cx, layout, f, part));
        }
        for twice in repeated_pins(cx) {
            if !seen.contains(&twice.part) {
                continue;
            }
            let mut by_unit: BTreeMap<usize, BTreeSet<NetId>> = BTreeMap::new();
            for n in &twice.nets {
                by_unit.entry(n.placement).or_default().insert(n.net);
            }
            let Some(nets) = by_unit.into_values().find(|nets| nets.len() > 1) else {
                continue;
            };
            let Some(pin) = b.pins_by_number(twice.part, &twice.number).next() else {
                continue;
            };
            let names: Vec<String> = nets.iter().map(|n| b.net(*n).name.clone()).collect();
            out.push(
                cx.finding(&META)
                    .part(twice.part)
                    .pin(pin)
                    .nets(nets)
                    .message(format!(
                        "{} is drawn more than once in the symbol, on nets {}: its pad can carry only one of them",
                        b.pin_name(pin),
                        list(&names)
                    ))
                    .fix("give each symbol pin a number of its own, the one of its pad")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lib16));

#[cfg(test)]
mod tests {
    use crate::{RunOptions, Severity, run_with};
    use erc_model::{ImportOptions, MemFiles};

    const SCHEMATIC: &str = "lib-16_pins_and_pads";

    // U1: a five-pin regulator on three pads, its output wired to J1; the no-connect pin 4 needs no pad. U2: the
    // same symbol on five pads (right). U3: a fourth pad no pin has. U4: pin 3 is pad EP. J1: a mounting pad MP
    // without a pin (right).
    #[test]
    fn pins_and_pads() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib16, SCHEMATIC),
            [
                "LIB-16:pad U3.4|part U3",
                "LIB-16:pad U4.EP|part U4|pin U4.3",
                "LIB-16:part U1|pin U1.5",
            ]
        );
    }

    #[test]
    fn a_wired_pin_is_an_error() {
        let report = crate::testing::report_with(&super::Lib16, SCHEMATIC, &RunOptions::default());
        for f in &report.findings {
            let expected = if f.message.starts_with("U1 ") {
                Severity::Error
            } else {
                Severity::Warning
            };
            assert_eq!(f.severity, expected, "{}", f.message);
        }
    }

    /// U1 with pin 1 drawn twice, labelled `first` and `second`, and its footprint with one pad 1
    fn drawn_twice(first: &str, second: &str) -> Vec<String> {
        let sheet = format!(
            r#"(kicad_sch (version 20231120) (generator "eeschema")
                (uuid "00000000-0000-4000-8000-000000000016") (paper "A4")
                (lib_symbols (symbol "T:TWICE" (in_bom yes) (on_board yes)
                    (property "Reference" "U" (at 0 0 0))
                    (property "Value" "TWICE" (at 0 0 0))
                    (symbol "TWICE_1_1"
                        (pin passive line (at -7.62 5.08 0) (length 1.27) (name "A") (number "1"))
                        (pin passive line (at -7.62 0 0) (length 1.27) (name "A") (number "1")))))
                (symbol (lib_id "T:TWICE") (at 50.8 50.8 0) (unit 1) (in_bom yes) (on_board yes) (dnp no)
                    (uuid "00000001-0000-4000-8000-000000000016")
                    (property "Reference" "U1" (at 50.8 50.8 0))
                    (property "Value" "TWICE" (at 50.8 50.8 0))
                    (instances (project "sheet" (path "/00000000-0000-4000-8000-000000000016"
                        (reference "U1") (unit 1)))))
                (label "{first}" (at 43.18 45.72 0))
                (label "{second}" (at 43.18 50.8 0)))"#
        );
        let board = r#"(kicad_pcb (version 20240108) (generator "pcbnew")
            (footprint "T:ONE" (layer "F.Cu") (at 0 0)
                (property "Reference" "U1" (at 0 0 0) (layer "F.SilkS"))
                (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu"))))"#;
        let files = MemFiles::default()
            .with("sheet.kicad_sch", sheet)
            .with("sheet.kicad_pcb", board);
        let design = erc_kicad::project::read(&files, "sheet.kicad_sch", &ImportOptions::default())
            .unwrap()
            .design;
        run_with(&[&super::Lib16], &design, &RunOptions::default())
            .unwrap()
            .findings
            .iter()
            .map(|f| f.fingerprint_names().to_owned())
            .collect()
    }

    #[test]
    fn a_pin_on_two_nets() {
        assert_eq!(
            drawn_twice("V33", "V50"),
            ["LIB-16:net /V33|net /V50|part U1|pin U1.1"]
        );
        assert!(drawn_twice("V33", "V33").is_empty());
    }
}
