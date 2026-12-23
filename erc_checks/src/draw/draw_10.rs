//! `DRAW-10` Labels stacked next to each other but not aligned: anchors a grid step or two apart

use super::{ALIGN_SNAP, location, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use draw_check::line_up;
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::LabelKind;
use erc_model::geometry::{Dir, DrawnLabel};

pub struct Draw10;

const ROW_GAP: Param = Param {
    name: "row_gap",
    default: 7.62,
    unit: "mm",
    doc: "farthest apart in y two labels may be and still be neighbours in a column",
    choices: &[],
};

const ALIGNED_MIN: Param = Param {
    name: "aligned_min",
    default: 3.0,
    unit: "",
    doc: "fewest labels on one x that make a column another label can be off",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-10",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[ROW_GAP, ALIGNED_MIN, ALIGN_SNAP],
};

/// Whether a label can slide along its wire: it names a net and a wire runs through its anchor the way its text does
fn slides(scene: &Scene, l: &DrawnLabel) -> bool {
    let names = matches!(
        l.kind,
        LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical
    );
    let ways = [l.runs, l.runs.opposite()];
    names && l.runs.is_horizontal() && ways.iter().any(|d| scene.run_end(l.at, *d) != l.at)
}

/// Whether a label is the next one down in a column: of the column's kind and justification, below its last label by
/// no more than `row`, its anchor less than `snap` off every other
fn continues(labels: &[DrawnLabel], column: &[usize], l: &DrawnLabel, row: i64, snap: i64) -> bool {
    let alike = column
        .iter()
        .map(|i| &labels[*i])
        .all(|o| o.kind == l.kind && o.runs == l.runs && (o.at.x - l.at.x).abs() < snap);
    let below = column.last().map(|i| l.at.y - labels[*i].at.y);
    alike && below.is_some_and(|d| d > 0 && d <= row)
}

/// The columns of a sheet's labels, each from top to bottom, by index into the geometry's labels
fn columns(scene: &Scene, row: i64, snap: i64) -> Vec<Vec<usize>> {
    let labels = &scene.geometry.labels;
    let mut order: Vec<usize> = (0..labels.len())
        .filter(|i| slides(scene, &labels[*i]))
        .collect();
    order.sort_by_key(|i| (labels[*i].at.y, labels[*i].at.x));
    let mut out: Vec<Vec<usize>> = Vec::new();
    for i in order {
        let l = &labels[i];
        let nearest = out
            .iter_mut()
            .filter(|c| continues(labels, c, l, row, snap))
            .min_by_key(|c| c.last().map(|o| (labels[*o].at.x - l.at.x).abs()));
        match nearest {
            Some(c) => c.push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

/// Whether a label can move along its wire to `x`: the wire reaches it, or has an open end to draw on. A wire that
/// bends or meets a pin before `x` holds the label where it is.
fn reaches(scene: &Scene, l: &DrawnLabel, x: i64) -> bool {
    let dir = if x < l.at.x { Dir::Left } else { Dir::Right };
    let end = scene.run_end(l.at, dir);
    let there = if x < l.at.x { end.x <= x } else { end.x >= x };
    there || !scene.bends_at(end, dir) && scene.pins().all(|(_, p)| p.at != end)
}

/// The labels of a column that slipped off the x most of its labels share: that x, and each label alone on its own x.
/// `None` when fewer than `aligned_min` labels share it, or as many are off it as on it. Labels that share another x
/// are a column of their own.
fn slipped(
    labels: &[DrawnLabel],
    column: &[usize],
    snap: i64,
    aligned_min: usize,
) -> Option<(i64, Vec<usize>)> {
    let anchors: Vec<(i64, usize)> = column.iter().map(|i| (labels[*i].at.x, *i)).collect();
    // Which of two equal groups is the line does not matter: neither outnumbers the other
    let line = line_up(&anchors, snap, true).into_iter().next()?;
    let on = column.len() - line.off.len();
    if on < aligned_min || line.off.len() >= on {
        return None;
    }
    let alone = |x: i64| line.off.iter().filter(|(o, _)| *o == x).count() == 1;
    let slips: Vec<usize> = line
        .off
        .iter()
        .filter(|(x, _)| alone(*x))
        .map(|(_, i)| *i)
        .collect();
    (!slips.is_empty()).then_some((line.at, slips))
}

impl Check for Draw10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each column of labels with one or more slipped off the x that most of them share: one finding on the column,
    /// naming the slipped ones
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let row = nm(cx, &META, &ROW_GAP);
        let snap = nm(cx, &META, &ALIGN_SNAP);
        let aligned_min = cx.param(&META, ALIGNED_MIN.name).max(1.0) as usize;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            let labels = &scene.geometry.labels;
            let items: Vec<&Item> = scene.items.iter().filter(|i| i.kind == K::Label).collect();
            for column in columns(scene, row, snap) {
                let Some((x, mut slips)) = slipped(labels, &column, snap, aligned_min) else {
                    continue;
                };
                slips.retain(|i| reaches(scene, &labels[*i], x));
                if slips.is_empty() {
                    continue;
                }
                let on: Vec<usize> = column
                    .iter()
                    .copied()
                    .filter(|i| labels[*i].at.x == x)
                    .collect();
                let mut f = cx.finding(&META).subject(sheet);
                for i in on.iter().chain(&slips) {
                    f = f.scene_item(sheet, items[*i]).location(location(
                        scene,
                        items[*i],
                        labels[*i].at,
                    ));
                }
                let off: Vec<String> = slips
                    .iter()
                    .map(|i| {
                        let x = cx.units().coord(labels[*i].at.x);
                        format!("{} at x {x}", items[*i].name)
                    })
                    .collect();
                out.push(
                    f.message(format!(
                        "column of {} labels at x {}, off it: {}",
                        on.len(),
                        cx.units().coord(x),
                        off.join(", ")
                    ))
                    .fix("put the labels' anchors on one x")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw10));

#[cfg(test)]
mod tests {
    /// Quiet on the same sheet: two labels alone (`TWO`), two that share another x (`AX4`, `AX5`), rows far apart
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw10, "draw-10_label_column"),
            [
                "DRAW-10:item label IN1|item label IN2|item label IN3|item label IN4|item label IN5|item label IN6|sheet /"
            ]
        );
    }

    /// A label at the corner of its wire cannot move to the column (`BEND`); one at an open end can (`FREE`)
    #[test]
    fn wire_that_bends_before_the_column() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw10, "draw-10_bent_wire"),
            ["DRAW-10:item label A|item label B|item label C|item label FREE|sheet /"]
        );
    }
}
