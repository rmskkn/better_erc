//! `DRAW-21` Sheets of one project on mixed paper sizes, or a sheet larger than A3

use super::sheet_frame::{most_common, odd_one, sheet_list};
use super::{MM, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::Scene;

pub struct Draw21;

const LONG_MAX: Param = Param {
    name: "long_max",
    default: 431.8,
    unit: "mm",
    doc: "longest a paper's long side may be: 420 mm on A3, 431.8 mm on US Ledger",
    choices: &[],
};

const SHORT_MAX: Param = Param {
    name: "short_max",
    default: 297.0,
    unit: "mm",
    doc: "longest a paper's short side may be: 297 mm on A3",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-21",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[LONG_MAX, SHORT_MAX],
};

/// Whole millimetres: a custom size typed in mils is off a standard one by a few hundredths
fn whole_mm(nm: i64) -> i64 {
    (nm as f64 / MM).round() as i64
}

/// `A4`, or `User 500 x 300 mm` for a custom size
fn paper(cx: &Ctx, scene: &Scene) -> String {
    let g = scene.geometry;
    if g.paper == "User" {
        let (w, h) = g.paper_size;
        format!("User {} x {}", cx.units().num(w), cx.units().len(h))
    } else {
        g.paper.clone()
    }
}

impl Check for Draw21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The paper of each sheet file: one over the largest size, and among the others one that differs from the most
    /// common size (the first sheet's among equals). Portrait and landscape of a size are one size; a paper of
    /// unknown size is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let (long_max, short_max) = (nm(cx, &META, &LONG_MAX), nm(cx, &META, &SHORT_MAX));
        let mut out = Vec::new();
        let mut sheets: Vec<&Scene> = Vec::new();
        let mut sizes: Vec<(i64, i64)> = Vec::new();
        for scene in cx.scenes() {
            let (w, h) = scene.geometry.paper_size;
            let size = (whole_mm(w.max(h)), whole_mm(w.min(h)));
            if size.1 <= 0 {
                continue;
            }
            if size.0 <= whole_mm(long_max) && size.1 <= whole_mm(short_max) {
                sheets.push(scene);
                sizes.push(size);
                continue;
            }
            out.push(
                cx.finding(&META)
                    .subject(sheet_subject(cx, scene))
                    .message(format!(
                        "the paper is {}, larger than {} x {}: a desk printer does not print it readably",
                        paper(cx, scene),
                        cx.units().num(long_max),
                        cx.units().len(short_max)
                    ))
                    .fix("split the drawing into sheets of A3 or smaller")
                    .build(),
            );
        }
        let Some(usual) = most_common(&sizes) else {
            return out;
        };
        let others: Vec<&Scene> = sheets
            .iter()
            .zip(&sizes)
            .filter(|(_, size)| **size == sizes[usual])
            .map(|(scene, _)| *scene)
            .collect();
        for (scene, size) in sheets.iter().zip(&sizes) {
            if *size == sizes[usual] {
                continue;
            }
            out.push(
                odd_one(cx, &META, scene, &others)
                    .message(format!(
                        "the paper is {}, but {} on {}",
                        paper(cx, scene),
                        paper(cx, sheets[usual]),
                        sheet_list(cx, &others)
                    ))
                    .fix("set one paper size for every sheet in the page settings")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw21));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_of};

    #[test]
    fn paper_sizes() {
        assert_eq!(
            fingerprints(&super::Draw21, "draw-21_paper_sizes"),
            ["DRAW-21:sheet /Mechanical/", "DRAW-21:sheet /Power/"]
        );
    }

    #[test]
    fn largest_paper() {
        let sheet = |paper: &str| {
            let text = format!(
                "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") \
                 (uuid \"d2100000-0000-4000-8000-0000000000ff\") (paper {paper}) (lib_symbols) \
                 (sheet_instances (path \"/\" (page \"1\"))))"
            );
            fingerprints_of(&super::Draw21, &text)
        };
        for quiet in [
            "\"A4\"",
            "\"A3\" portrait",
            "\"B\"",
            "\"User\" 420.0116 297.0022",
            "\"Unheard of\"",
        ] {
            assert!(sheet(quiet).is_empty(), "{quiet}");
        }
        for large in ["\"A2\"", "\"C\"", "\"User\" 700 100"] {
            assert_eq!(sheet(large), ["DRAW-21:sheet /"], "{large}");
        }
    }
}
