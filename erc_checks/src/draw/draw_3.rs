//! `DRAW-3` Symbol pin, wire end, label anchor or sheet pin off the 1.27 mm connection grid

use super::wire_drawn::{drawn_wires, sheet_pin_item};
use super::{body_of, nm, one};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind, PinRef, Scene};
use erc_model::geometry::DrawnPin;
use erc_model::{EcadPinType, Pt};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw3;

const GRID: Param = Param {
    name: "grid",
    default: 1.27,
    unit: "mm",
    doc: "the connection grid pins, wire ends and labels must lie on",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-3",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &["WIRE-3"],
    params: &[GRID],
};

impl Check for Draw3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One finding per symbol, sheet pin, tie of wires and label. What only follows an item already reported, a wire
    /// drawn straight from an off-grid pin or a label on it, is left out
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let grid = nm(cx, &META, &GRID);
        if grid <= 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for scene in cx.scenes() {
            symbols(cx, scene, grid, &mut out);
            ties(cx, scene, grid, &mut out);
        }
        out
    }
}

/// Whether each coordinate of `p` is on the grid, or is that of one of the `known` off-grid points
fn settled(p: Pt, grid: i64, known: &[Pt]) -> bool {
    let x = p.x % grid == 0 || known.iter().any(|k| k.x == p.x);
    let y = p.y % grid == 0 || known.iter().any(|k| k.y == p.y);
    x && y
}

/// Whether a pin is off the grid; an N.C. pin takes no wire, so its place does not matter
fn pin_off(p: &DrawnPin, grid: i64) -> bool {
    p.etype != EcadPinType::NoConnect && !settled(p.at, grid, &[])
}

/// The symbols with pins off the grid
fn symbols(cx: &Ctx, scene: &Scene, grid: i64, out: &mut Vec<Finding>) {
    let mut off: BTreeMap<usize, Vec<(PinRef, Pt)>> = BTreeMap::new();
    for (r, p) in scene.pins().filter(|(_, p)| pin_off(p, grid)) {
        off.entry(r.symbol).or_default().push((r, p.at));
    }
    for (symbol, pins) in off {
        let (first, at) = pins[0];
        let Some(item) = body_of(scene, symbol).or_else(|| scene.pin_item(first)) else {
            continue;
        };
        // The message names the part, and an item of a pin alone does not
        let reference = &scene.geometry.symbols[symbol].reference;
        let (name, part) = if item.kind == ItemKind::Power {
            (&item.name, None)
        } else {
            (reference, cx.board().part_by_designator(reference))
        };
        let what = counted(name, pins.len(), "a pin", "pins");
        out.push(finding(cx, scene, item, at, grid, what).parts(part).build());
    }
}

/// The sheet pins, wires and labels off the grid, tie by tie
fn ties(cx: &Ctx, scene: &Scene, grid: i64, out: &mut Vec<Finding>) {
    let g = scene.geometry;
    let wires = drawn_wires(scene);
    let labels: Vec<&Item> = scene
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Label)
        .collect();
    for tie in &scene.ties {
        let pins = tie.pins.iter().map(|r| &g.symbols[r.symbol].pins[r.pin]);
        let mut known: Vec<Pt> = pins.filter(|p| pin_off(p, grid)).map(|p| p.at).collect();
        for r in &tie.sheet_pins {
            let at = g.sheets[r.sheet].pins[r.pin].at;
            if settled(at, grid, &[]) {
                continue;
            }
            known.push(at);
            if let Some(item) = sheet_pin_item(scene, *r) {
                let what = format!("{} is", item.name);
                out.push(finding(cx, scene, item, at, grid, what).build());
            }
        }
        let ends: BTreeSet<Pt> = tie
            .wires
            .iter()
            .flat_map(|w| [g.wires[*w].a, g.wires[*w].b])
            .filter(|p| !settled(*p, grid, &known))
            .collect();
        if let Some(at) = ends.first() {
            let mut own = tie.wires.iter().map(|w| wires[*w]);
            if let Some((_, item)) = own.find(|(w, _)| w.a == *at || w.b == *at) {
                let what = counted(&item.name, ends.len(), "an end", "ends");
                out.push(finding(cx, scene, item, *at, grid, what).build());
            }
        }
        known.extend(&ends);
        for l in &tie.labels {
            let at = g.labels[*l].at;
            if !settled(at, grid, &known) {
                let what = format!("{} is", labels[*l].name);
                out.push(finding(cx, scene, labels[*l], at, grid, what).build());
            }
        }
    }
}

/// `R1 has a pin`, `R1 has 3 pins`
fn counted(name: &str, n: usize, single: &str, plural: &str) -> String {
    if n == 1 {
        format!("{name} has {single}")
    } else {
        format!("{name} has {n} {plural}")
    }
}

/// `what` is off the grid, `at` its first such point
fn finding<'c, 'a>(
    cx: &'c Ctx<'a>,
    scene: &Scene,
    item: &Item,
    at: Pt,
    grid: i64,
    what: String,
) -> FindingBuilder<'c, 'a> {
    let u = cx.units();
    one(cx, &META, scene, item, at)
        .message(format!(
            "{what} off the {} connection grid, at {}",
            u.len(grid),
            u.xy(at.x, at.y)
        ))
        .fix("move it onto the grid, then check that what it was drawn to still touches it")
}

inventory::submit!(Registered(&Draw3));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&Draw3, "draw-3_off_grid"),
            [
                "DRAW-3:item R2 body|part R2|sheet /",
                "DRAW-3:item label MID|sheet /",
                "DRAW-3:item power GND|sheet /",
                "DRAW-3:item sheet Child pin B|sheet /",
                "DRAW-3:item wire of STB|sheet /"
            ]
        );
    }

    #[test]
    fn a_wire_straight_from_an_off_grid_pin_is_settled() {
        let pin = Pt::new(5, 100);
        assert!(!settled(pin, 10, &[]));
        assert!(settled(Pt::new(5, 200), 10, &[pin]));
        assert!(!settled(Pt::new(200, 105), 10, &[pin]));
        assert!(settled(Pt::new(-20, 0), 10, &[]));
    }
}
