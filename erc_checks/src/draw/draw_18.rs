//! `DRAW-18` Sheet too dense to read at its paper size

use super::draw_16::{FRAME_MARGIN, Page, TITLE_HEIGHT, TITLE_WIDTH};
use super::sheet_subject;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::Scene;
use std::collections::BTreeSet;

pub struct Draw18;

const DENSITY_MAX: Param = Param {
    name: "density_max",
    default: 7.0,
    unit: "",
    doc: "most symbols per dm² of paper, power symbols aside, on a sheet that is also filled above `filled_max`",
    choices: &[],
};

const FILLED_MAX: Param = Param {
    name: "filled_max",
    default: 0.5,
    unit: "",
    doc: "largest share of the 10 mm squares inside the frame that may hold something on a sheet above `density_max`",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-18",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[
        DENSITY_MAX,
        FILLED_MAX,
        FRAME_MARGIN,
        TITLE_WIDTH,
        TITLE_HEIGHT,
    ],
};

/// The side of the squares the filled share is counted in, nanometres: about a small part with its fields
const SQUARE: i64 = 10_000_000;

/// A square decimetre in square nanometres
const DM2: f64 = 1e16;

/// The share of the squares inside the frame, the title block's aside, that an item of the sheet reaches into
fn filled(scene: &Scene, page: &Page) -> f64 {
    let Page { inside, title } = page;
    let (columns, rows) = (inside.width() / SQUARE, inside.height() / SQUARE);
    let square = |x: i64, y: i64| {
        let min = erc_model::Pt::new(inside.min.x + x * SQUARE, inside.min.y + y * SQUARE);
        let max = erc_model::Pt::new(min.x + SQUARE, min.y + SQUARE);
        erc_model::geometry::Rect::of(min, max)
    };
    let free: BTreeSet<(i64, i64)> = (0..columns)
        .flat_map(|x| (0..rows).map(move |y| (x, y)))
        .filter(|(x, y)| !square(*x, *y).overlaps(*title))
        .collect();
    let mut used: BTreeSet<(i64, i64)> = BTreeSet::new();
    for item in &scene.items {
        let column = |x: i64| (x - inside.min.x).div_euclid(SQUARE);
        let row = |y: i64| (y - inside.min.y).div_euclid(SQUARE);
        let xs = column(item.rect.min.x).max(0)..=column(item.rect.max.x).min(columns - 1);
        for x in xs {
            let ys = row(item.rect.min.y).max(0)..=row(item.rect.max.y).min(rows - 1);
            used.extend(ys.map(|y| (x, y)).filter(|s| free.contains(s)));
        }
    }
    used.len() as f64 / free.len().max(1) as f64
}

impl Check for Draw18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the symbols per area of paper and the share of the paper that is drawn on: a finding when both are
    /// above their limits. Rows of small parts with paper left around them read well at any count.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let density_max = cx.param(&META, DENSITY_MAX.name);
        let filled_max = cx.param(&META, FILLED_MAX.name);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let Some(page) = Page::of(cx, &META, scene) else {
                continue;
            };
            let g = scene.geometry;
            let known = |r: &str| cx.board().part_by_designator(r).is_some();
            let symbols = g
                .symbols
                .iter()
                .filter(|s| !s.power && known(&s.reference))
                .count();
            let area = g.paper_size.0 as f64 * g.paper_size.1 as f64 / DM2;
            let density = symbols as f64 / area;
            if density <= density_max {
                continue;
            }
            let share = filled(scene, &page);
            if share <= filled_max {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .subject(sheet_subject(cx, scene))
                    .message(format!(
                        "{symbols} symbols on {} paper, {density:.1} per dm² (more than {density_max}), and {:.0} % of the area inside the frame is drawn on (more than {:.0} %)",
                        g.paper,
                        share * 100.0,
                        filled_max * 100.0
                    ))
                    .fix("split the sheet by function, or take a larger paper")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw18));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    #[test]
    fn dense_and_filled() {
        assert_eq!(
            fingerprints(&super::Draw18, "draw-18_dense_sheet"),
            ["DRAW-18:sheet /Dense/"]
        );
    }

    #[test]
    fn packed_rows_leave_paper_free() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-18.filled_max", 0.0).unwrap();
        assert_eq!(
            fingerprints_with(&super::Draw18, "draw-18_dense_sheet", &opts),
            ["DRAW-18:sheet /Dense/", "DRAW-18:sheet /Rows/"]
        );
    }
}
