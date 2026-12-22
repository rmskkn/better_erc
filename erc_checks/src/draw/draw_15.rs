//! `DRAW-15` Decoupling capacitors drawn far from the supply pins of their rail, or on a sheet without one

use super::drawn_nets::drawn_pins;
use super::links::{Placed, placed};
use super::sheet_frame::sheet_list;
use super::{nm, sheet_subject};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Scene, Tie};
use erc_analysis::supply::{caps_to_ground, power_in_pins};
use erc_model::class::DiodeKind;
use erc_model::design::LabelKind;
use erc_model::geometry::Rect;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw15;

const DISTANCE_MAX: Param = Param {
    name: "distance_max",
    default: 50.0,
    unit: "mm",
    doc: "farthest a row of capacitors on a rail may stand from the nearest part it could serve, gap between the symbols",
    choices: &[],
};

const MAX_DECOUPLING: Param = Param {
    name: "max_decoupling",
    default: 1e-6,
    unit: "F",
    doc: "the largest capacitor counted as local decoupling",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-15",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses, Need::Rails, Need::Values],
    overlaps: &["LAY-17"],
    params: &[DISTANCE_MAX, MAX_DECOUPLING],
};

/// Capacitors wired to each other and to a supply symbol or label, and to no part: nothing drawn says what they serve
struct Row {
    net: NetId,
    /// The decoupling capacitors among them
    caps: Vec<PartId>,
    /// The outlines of all of them
    outlines: Vec<Rect>,
}

/// The row a tie draws; `None` when the tie reaches a part, another sheet, or no decoupling capacitor of a rail
fn row(cx: &Ctx, scene: &Scene, tie: &Tie, max: f64) -> Option<Row> {
    let b = cx.board();
    let g = scene.geometry;
    let port = |l: &usize| g.labels[*l].kind == LabelKind::Hierarchical;
    if !tie.sheet_pins.is_empty() || tie.labels.iter().any(port) {
        return None;
    }
    let mut net = None;
    let mut drawn: BTreeMap<PartId, Rect> = BTreeMap::new();
    for r in &tie.pins {
        let s = &g.symbols[r.symbol];
        if s.power {
            continue;
        }
        let part = b.part_by_designator(&s.reference)?;
        match cx.classes().get(part) {
            PartClass::TestPoint => continue,
            PartClass::Capacitor { .. } => {}
            _ => return None,
        }
        let number = &s.pins[r.pin].number;
        net = net.or_else(|| {
            let mut pins = b.part(part).pins.iter().map(|q| b.pin(*q));
            pins.find(|q| q.number == *number).and_then(|q| q.net)
        });
        drawn.insert(part, s.outline());
    }
    let net = net.filter(|n| cx.power().is_rail(*n) && !cx.power().is_ground(*n))?;
    let to_ground = caps_to_ground(cx.view(), cx.classes(), cx.power(), net);
    let small = |p: &PartId| cx.values().get(*p).value.is_some_and(|v| v <= max);
    let caps: Vec<PartId> = drawn
        .keys()
        .copied()
        .filter(|p| to_ground.contains(p) && small(p))
        .collect();
    (!caps.is_empty()).then(|| Row {
        net,
        caps,
        outlines: drawn.into_values().collect(),
    })
}

/// Whether a part draws current from a rail, or feeds it, so that a capacitor beside it has a purpose there
fn serves(class: PartClass) -> bool {
    !matches!(
        class,
        PartClass::Capacitor { .. }
            | PartClass::Resistor
            | PartClass::TestPoint
            | PartClass::Jumper
            | PartClass::MountingHole
            | PartClass::Fiducial
            | PartClass::Diode {
                kind: Some(DiodeKind::Led)
            }
    )
}

/// The rail pins of the parts on this sheet a capacitor could serve, with the outline of each one's symbol
fn served(cx: &Ctx, scene: &Scene, parts: &[Placed], net: NetId) -> Vec<(PinId, Rect)> {
    parts
        .iter()
        .filter(|p| serves(cx.classes().get(p.part)))
        .flat_map(|p| {
            let s = &scene.geometry.symbols[p.symbol];
            let pins = drawn_pins(cx, s, p.part).into_iter();
            pins.filter(move |(_, n)| *n == net)
                .map(move |(pin, _)| (pin, s.outline()))
        })
        .collect()
}

/// The sheets that draw one of these pins
fn sheets_of<'s, 'a>(cx: &'s Ctx<'a>, pins: &BTreeSet<PinId>) -> Vec<&'s Scene<'a>> {
    cx.scenes()
        .iter()
        .filter(|scene| {
            placed(cx, scene).iter().any(|p| {
                drawn_pins(cx, &scene.geometry.symbols[p.symbol], p.part)
                    .iter()
                    .any(|(pin, _)| pins.contains(pin))
            })
        })
        .collect()
}

/// The finding on the rows of one rail on one sheet
fn judge(cx: &Ctx, scene: &Scene, parts: &[Placed], net: NetId, rows: &[Row]) -> Option<Finding> {
    let b = cx.board();
    let units = cx.units();
    let max = nm(cx, &META, &DISTANCE_MAX);
    let supply: BTreeSet<PinId> = power_in_pins(cx.view(), net).into_iter().collect();
    let here = served(cx, scene, parts, net);
    let name = &b.net(net).name;
    let f = cx.finding(&META).subject(sheet_subject(cx, scene)).net(net);
    if here.is_empty() {
        let sheets = sheets_of(cx, &supply);
        if sheets.is_empty() {
            return None;
        }
        let caps: Vec<PartId> = rows.iter().flat_map(|r| r.caps.iter().copied()).collect();
        let f = sheets
            .iter()
            .fold(f, |f, s| f.related(sheet_subject(cx, s)));
        return Some(
            f.message(format!(
                "no part on this sheet is supplied from {name}, the rail of {}: its supply pins are on {}",
                designators(cx, caps.iter().copied()),
                sheet_list(cx, &sheets)
            ))
            .parts(caps)
            .fix("draw each capacitor beside the supply pin it serves, on that part's sheet")
            .build(),
        );
    }
    if !here.iter().any(|(pin, _)| supply.contains(pin)) {
        return None;
    }
    let nearest = |r: &Row| {
        here.iter()
            .flat_map(|(pin, at)| r.outlines.iter().map(move |o| (o.gap(*at), *pin)))
            .min()
    };
    let far: Vec<(&Row, (i64, PinId))> = rows
        .iter()
        .filter_map(|r| Some((r, nearest(r)?)))
        .filter(|(_, (gap, _))| *gap > max)
        .collect();
    let (gap, pin) = far.iter().map(|(_, near)| *near).min()?;
    let caps: Vec<PartId> = far
        .iter()
        .flat_map(|(r, _)| r.caps.iter().copied())
        .collect();
    let stand = if caps.len() == 1 { "stands" } else { "stand" };
    Some(
        f.message(format!(
            "{} on {name} {stand} {} from the nearest pin to serve ({}), more than {}, and no wire says which one is meant",
            designators(cx, caps.iter().copied()),
            units.len(gap),
            b.pin_name(pin),
            units.num(max)
        ))
        .parts(caps)
        .related_pins([pin])
        .input("gap", units.len(gap))
        .fix("draw each capacitor beside the supply pin it serves, wired to it")
        .build(),
    )
}

impl Check for Draw15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet and rail, the rows of capacitors wired to no part: far from every part on the rail, or on a sheet
    /// that draws no part of the rail while another sheet does
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let max = cx.param(&META, MAX_DECOUPLING.name);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let mut rows: BTreeMap<NetId, Vec<Row>> = BTreeMap::new();
            for row in scene.ties.iter().filter_map(|t| row(cx, scene, t, max)) {
                rows.entry(row.net).or_default().push(row);
            }
            if rows.is_empty() {
                continue;
            }
            let parts = placed(cx, scene);
            for (net, rows) in &rows {
                out.extend(judge(cx, scene, &parts, *net, rows));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw15));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    #[test]
    fn far_and_on_another_sheet() {
        assert_eq!(
            fingerprints(&super::Draw15, "draw-15_distant_decoupling"),
            [
                "DRAW-15:net +1V8|part C6|part C7|sheet /",
                "DRAW-15:net +3V3|part C1|part C2|sheet /"
            ]
        );
    }

    #[test]
    fn farther_limit_is_quiet() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-15.distance_max", 200.0).unwrap();
        assert_eq!(
            fingerprints_with(&super::Draw15, "draw-15_distant_decoupling", &opts),
            ["DRAW-15:net +1V8|part C6|part C7|sheet /"]
        );
    }
}
