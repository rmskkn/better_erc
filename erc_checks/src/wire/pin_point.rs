//! The board's pins drawn at one point of a sheet: what a no-connect flag sits on, and whether the pins of a net are
//! one stack

use erc_analysis::scene::Scene;
use erc_model::geometry::{DrawnSymbol, SheetGeometry};
use erc_model::{Board, PartId, PinId, Pt, SheetId};

/// The component pins drawn at `at` on the scene's sheet, hidden and stacked ones included, in the board's order
pub(super) fn pins_at(b: &Board, scene: &Scene, sheet: SheetId, at: Pt) -> Vec<PinId> {
    let mut out = Vec::new();
    for s in &scene.geometry.symbols {
        let numbers: Vec<String> = s
            .pins
            .iter()
            .filter(|p| p.at == at)
            .flat_map(|p| p.numbers())
            .collect();
        if numbers.is_empty() {
            continue;
        }
        let Some(part) = part_of(b, sheet, s) else {
            continue;
        };
        for n in &numbers {
            out.extend(b.pins_by_number(part, n));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether the pins are one stack: pins of one part drawn at one point
pub(super) fn stacked(b: &Board, pins: &[PinId]) -> bool {
    let Some(first) = pins.first() else {
        return false;
    };
    let part = b.pin(*first).part;
    if pins.iter().any(|p| b.pin(*p).part != part) {
        return false;
    }
    let drawn_at = |s: &DrawnSymbol, at: Pt, pin: PinId| {
        s.pins
            .iter()
            .any(|d| d.at == at && d.numbers().contains(&b.pin(pin).number))
    };
    placed(b, part).any(|s| {
        s.pins
            .iter()
            .any(|d| pins.iter().all(|p| drawn_at(s, d.at, *p)))
    })
}

/// The component a symbol drawn on `sheet` is a unit of; `None` for a power symbol or a flag
fn part_of(b: &Board, sheet: SheetId, s: &DrawnSymbol) -> Option<PartId> {
    b.parts
        .iter()
        .position(|p| p.units.iter().any(|u| u.sheet == sheet && u.uuid == s.uuid))
        .map(PartId::from_index)
        .filter(|p| b.is_component(*p))
}

/// The drawn symbols of a part, one per placed unit
fn placed(b: &Board, part: PartId) -> impl Iterator<Item = &DrawnSymbol> {
    let sheets: &[SheetGeometry] = b.geometry.as_ref().map_or(&[], |g| g.sheets.as_slice());
    b.part(part).units.iter().flat_map(move |u| {
        let file = b.sheet(u.sheet).file.as_str();
        sheets
            .iter()
            .filter(move |g| g.file == file)
            .flat_map(|g| &g.symbols)
            .filter(move |s| s.uuid == u.uuid)
    })
}
