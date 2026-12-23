//! `LIB-8` Footprint pads too small or too large for the part's terminals

use super::model_entries::{board_file, groups_by_index};
use crate::component;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::package::{CaseSize, Package};
use erc_model::layout::{Footprint, FootprintId, Pad};
use erc_model::{PartClass, PartId};

pub struct Lib8;

static META: CheckMeta = CheckMeta {
    id: "LIB-8",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "toe_min",
            default: 0.1,
            unit: "mm",
            doc: "least a pad reaches past the end of a chip's body, for the solder at its end",
            choices: &[],
        },
        Param {
            name: "toe_max",
            default: 1.0,
            unit: "mm",
            doc: "most a pad reaches past the end of a chip's body",
            choices: &[],
        },
        Param {
            name: "under_min",
            default: 0.1,
            unit: "",
            doc: "least a pad reaches under a chip's body, as a share of the body's length",
            choices: &[],
        },
        Param {
            name: "width_min",
            default: 0.8,
            unit: "",
            doc: "least width of a pad, as a share of the body's width",
            choices: &[],
        },
        Param {
            name: "width_max",
            default: 1.7,
            unit: "",
            doc: "most width of a pad, as a share of the body's width",
            choices: &[],
        },
        Param {
            name: "uneven_max",
            default: 0.1,
            unit: "",
            doc: "most the smaller pad of a chip may lack of the larger one's area, as a share of it",
            choices: &[],
        },
    ],
};

/// How far the two pads of a chip may be off one axis, nm
const OFF_AXIS_MAX: i64 = 10_000;

/// Nanometres in a millimetre
const NM_PER_MM: f64 = 1e6;

/// Rounding noise of a comparison, mm or a share
const NOISE: f64 = 1e-6;

/// The two pads of a chip, measured along and across the line between them, mm
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    /// From the outer end of one pad to the outer end of the other
    span: f64,
    /// Between the inner ends
    gap: f64,
    widths: [f64; 2],
    /// In the order of `widths`, mm²
    areas: [f64; 2],
}

/// A pad's size along the board's x and y axes; `None` for a pad at an odd angle
fn along_axes(pad: &Pad) -> Option<(i64, i64)> {
    let quarters = pad.rotation / 90.0;
    if (quarters - quarters.round()).abs() > 1e-6 {
        return None;
    }
    let upright = quarters.round().rem_euclid(2.0) < 0.5;
    Some(if upright {
        (pad.size.x, pad.size.y)
    } else {
        (pad.size.y, pad.size.x)
    })
}

impl Pair {
    /// The pads of a footprint in its own frame; `None` unless they are two plain surface pads on one axis
    fn of(pads: &[Pad]) -> Option<Pair> {
        let copper: Vec<&Pad> = pads
            .iter()
            .filter(|p| p.layers.iter().any(|l| l.ends_with(".Cu")))
            .collect();
        let [a, b] = copper[..] else {
            return None;
        };
        let plain = |p: &Pad| {
            p.kind == "smd"
                && !p.number.is_empty()
                && matches!(p.shape.as_str(), "rect" | "roundrect" | "oval" | "circle")
        };
        if !plain(a) || !plain(b) || a.number == b.number {
            return None;
        }
        let (dx, dy) = ((a.at.x - b.at.x).abs(), (a.at.y - b.at.y).abs());
        let (size_a, size_b) = (along_axes(a)?, along_axes(b)?);
        let (apart, off, [(length_a, width_a), (length_b, width_b)]) = if dx >= dy {
            (dx, dy, [size_a, size_b])
        } else {
            (dy, dx, [(size_a.1, size_a.0), (size_b.1, size_b.0)])
        };
        if off > OFF_AXIS_MAX {
            return None;
        }
        let mm = |nm: i64| nm as f64 / NM_PER_MM;
        let reach = mm(length_a + length_b) / 2.0;
        Some(Pair {
            span: mm(apart) + reach,
            gap: mm(apart) - reach,
            widths: [mm(width_a), mm(width_b)],
            areas: [mm(length_a) * mm(width_a), mm(length_b) * mm(width_b)],
        })
    }
}

/// The settings, in the order of [`META`]
struct Limits {
    toe_min: f64,
    toe_max: f64,
    under_min: f64,
    width_min: f64,
    width_max: f64,
    uneven_max: f64,
}

impl Limits {
    fn of(cx: &Ctx) -> Limits {
        let param = |name| cx.param(&META, name);
        Limits {
            toe_min: param("toe_min"),
            toe_max: param("toe_max"),
            under_min: param("under_min"),
            width_min: param("width_min"),
            width_max: param("width_max"),
            uneven_max: param("uneven_max"),
        }
    }

    /// What is wrong with the pads for a body of this size
    fn judge(&self, pair: Pair, case: CaseSize) -> Vec<String> {
        let (length, width) = (case.length_mm(), case.width_mm());
        let toe = (pair.span - length) / 2.0;
        let under = (length - pair.gap) / 2.0;
        let narrow = pair.widths[0].min(pair.widths[1]);
        let wide = pair.widths[0].max(pair.widths[1]);
        let small = pair.areas[0].min(pair.areas[1]);
        let large = pair.areas[0].max(pair.areas[1]);
        let mut out = Vec::new();
        if toe < -NOISE {
            out.push(format!(
                "the pads end {:.2} mm inside each end of the body",
                -toe
            ));
        } else if toe < self.toe_min - NOISE {
            out.push(format!(
                "the pads reach only {toe:.2} mm past each end of the body"
            ));
        } else if toe > self.toe_max + NOISE {
            out.push(format!(
                "the pads reach {toe:.2} mm past each end of the body"
            ));
        }
        if under < NOISE {
            out.push(format!(
                "the {:.2} mm between the pads leave none of the body on them",
                pair.gap
            ));
        } else if under < self.under_min * length - NOISE {
            out.push(format!(
                "only {under:.2} mm of each end of the body lie on a pad"
            ));
        }
        if narrow < self.width_min * width - NOISE {
            out.push(format!("a pad is {narrow:.2} mm wide"));
        }
        if wide > self.width_max * width + NOISE {
            out.push(format!("a pad is {wide:.2} mm wide"));
        }
        if small < (1.0 - self.uneven_max) * large - NOISE {
            out.push(format!(
                "one pad has {:.0} % of the other's area, so the solder pulls unevenly",
                100.0 * small / large
            ));
        }
        out
    }
}

/// The two-terminal parts made in chip cases
fn is_chip(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_thermistor()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_fuse()
        || matches!(class, PartClass::Inductor | PartClass::FerriteBead)
}

/// The case the footprint's name gives, else the one of the part's first MPN that the parts snapshot has a case for
fn case_of(cx: &Ctx, part: PartId, f: &Footprint) -> Option<CaseSize> {
    let named = Package::from_footprint(&f.lib_id).and_then(|p| p.size);
    if let Some(code) = named {
        return CaseSize::parse(code);
    }
    component::candidates(cx, part)
        .iter()
        .find_map(|c| c.text("case_eia"))
        .and_then(|text| CaseSize::parse(&component::case_code(text)))
}

impl Check for Lib8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The two pads of each chip resistor, capacitor, inductor, bead, diode, LED and fuse against the body of its
    /// case size: one finding per library footprint over all its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let limits = Limits::of(cx);
        groups_by_index(cx, |i, part, f| {
            if !is_chip(cx.classes().get(part)) {
                return None;
            }
            let case = case_of(cx, part, f)?;
            let local = layout.local_footprint(FootprintId::from_index(i));
            let wrong = limits.judge(Pair::of(&local.pads)?, case);
            (!wrong.is_empty()).then(|| {
                format!(
                    "for case {}, a body of {:.1} × {:.1} mm, {}",
                    case.code(),
                    case.length_mm(),
                    case.width_mm(),
                    wrong.join(", ")
                )
            })
        })
        .into_iter()
        .map(|g| {
            cx.finding(&META)
                .parts(g.parts)
                .message(format!("{} ({}): {}", g.lib_id, g.refs, g.what))
                .fact("pads", &g.what, board_file(cx))
                .input("footprint", &g.lib_id)
                .input("pads", &g.what)
                .fix(
                    "take the land pattern the part's datasheet recommends, or the footprint of the KiCad library for \
                     this case size; then update the board from the library",
                )
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib8));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints_with, with_lock};

    const SCH: &str = "lib-8_chip_pads";

    // R1: pads that hardly reach past the body. R2: pads that end under it. C1: pads too wide. C2: one pad smaller.
    // D1: pads too far apart to reach under the body. R7: R1's pads, the case known from the MPN only. Right: R3
    // (KiCad's 0402), R4 (KiCad's 2512), C3 (upright, on the back), FB1 (pads turned by 90°), R5 (three pads), R6 (no
    // case known).
    #[test]
    fn chip_pads() {
        let found = fingerprints_with(&Lib8, SCH, &with_lock(SCH));
        assert_eq!(
            found,
            [
                "LIB-8:part C1",
                "LIB-8:part C2",
                "LIB-8:part D1",
                "LIB-8:part R1",
                "LIB-8:part R2",
                "LIB-8:part R7",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn verdicts() {
        let limits = Limits {
            toe_min: 0.1,
            toe_max: 1.0,
            under_min: 0.1,
            width_min: 0.8,
            width_max: 1.7,
            uneven_max: 0.1,
        };
        let case = CaseSize::parse("0603").unwrap();
        let good = Pair {
            span: 2.4,
            gap: 0.8,
            widths: [0.9, 0.9],
            areas: [0.72, 0.72],
        };
        assert!(limits.judge(good, case).is_empty());
        let long = Pair { span: 3.8, ..good };
        assert_eq!(
            limits.judge(long, case),
            ["the pads reach 1.10 mm past each end of the body"]
        );
        let narrow = Pair {
            widths: [0.5, 0.5],
            ..good
        };
        assert_eq!(limits.judge(narrow, case), ["a pad is 0.50 mm wide"]);
    }
}
