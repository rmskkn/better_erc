//! `DRAW-17` Drawing not centred on the sheet

use super::draw_16::{FRAME_MARGIN, Page, TITLE_HEIGHT, TITLE_WIDTH, circuit};
use super::{HEADING_SIZE, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::Pt;
use erc_model::geometry::Rect;

pub struct Draw17;

const OFF_MAX: Param = Param {
    name: "off_max",
    default: 0.1,
    unit: "",
    doc: "farthest the circuit's centre may be off the sheet's, as a share of the width or height above the title block",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-17",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[
        OFF_MAX,
        FRAME_MARGIN,
        TITLE_WIDTH,
        TITLE_HEIGHT,
        HEADING_SIZE,
    ],
};

impl Check for Draw17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The centre of the box around the circuit, as `DRAW-16` measures it, against the centre of the area above the
    /// title block. A circuit may also use the room beside the title block: any height between the centre of that
    /// area and the centre of the whole frame is centred.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let off_max = cx.param(&META, OFF_MAX.name);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let Some((page, circuit)) = Page::of(cx, &META, scene).zip(circuit(cx, &META, scene))
            else {
                continue;
            };
            let above = Rect {
                min: page.inside.min,
                max: Pt::new(page.inside.max.x, page.title.min.y),
            };
            let (c, middle) = (circuit.center(), above.center());
            let dx = c.x - middle.x;
            let dy = c.y - c.y.clamp(middle.y, page.inside.center().y);
            let far = |d: i64, size: i64| d.abs() as f64 > off_max * size as f64;
            let len = |d: i64| cx.units().len(d.abs());
            let mut off = Vec::new();
            if far(dx, above.width()) {
                let side = if dx < 0 { "left of" } else { "right of" };
                off.push(format!("{} {side}", len(dx)));
            }
            if far(dy, above.height()) {
                let side = if dy < 0 { "above" } else { "below" };
                off.push(format!("{} {side}", len(dy)));
            }
            if off.is_empty() {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .subject(sheet_subject(cx, scene))
                    .message(format!(
                        "the circuit's centre at {} is {} the centre of the {} sheet",
                        cx.units().xy(c.x, c.y),
                        off.join(" and "),
                        scene.geometry.paper
                    ))
                    .fix("move the circuit to the middle of the sheet")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw17));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw17, "draw-17_off_centre"),
            ["DRAW-17:sheet /Corner/"]
        );
    }
}
