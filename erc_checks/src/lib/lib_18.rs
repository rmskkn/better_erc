//! `LIB-18` Footprint built from a bottom-view drawing: the pinout is mirrored

use super::model_entries::{board_file, groups_by_index};
use crate::meta::*;
use crate::package_pins::PackagePins;
use crate::{Ctx, Finding};
use erc_model::layout::{FootprintId, Pad, Pt};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

pub struct Lib18;

static META: CheckMeta = CheckMeta {
    id: "LIB-18",
    category: "LIB",
    severity: Severity::Error,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[],
};

/// From this many leads on, every package of the families [`PackagePins`] reads has them numbered counter-clockwise.
/// Leadless packages with three pads have no common order.
const LEADS_MIN: u32 = 4;

/// Packages with two leads on one side and the third on the other, all numbered alike
const THREE_LEADS: &[&str] = &[
    "SOT-23",
    "SOT-23-3",
    "TSOT-23",
    "TSOT-23-3",
    "SOT-23W",
    "SOT-323",
    "SOT-346",
    "SOT-416",
    "SOT-523",
    "SOT-723",
    "SC-59",
    "SC-70",
    "SC-70-3",
];

/// Packages whose name does not state the count of their leads, which go around counter-clockwise. The `R` of
/// `SOT-143R` stands for the reverse order, so it is another word.
const FIXED_LEADS: &[(&str, u32)] = &[
    ("SOT-143", 4),
    ("SOT-553", 5),
    ("SOT-563", 6),
    ("SOT-665", 5),
    ("SOT-666", 6),
    ("SOT-963", 6),
];

/// The smallest turn from one lead to the next that has a direction, radians
const TURN_MIN: f64 = 1e-6;

/// How the pads of a package are numbered, by its name
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Numbering {
    /// 1 to this number, counter-clockwise around the package seen from the top
    Around(u32),
    /// A letter for the row and a number for the column: with A1 at the top left, letters go down and numbers to the
    /// right
    Grid,
}

impl Numbering {
    /// `None` for a name that tells no package with a common order, or that states the other order
    fn of(lib_id: &str) -> Option<Numbering> {
        let name = lib_id.rsplit(':').next()?;
        let lower = name.to_lowercase();
        if lower.contains("reverse") || lower.contains("clockwise") {
            return None;
        }
        let leads = PackagePins::of_footprint(name)
            .map(|p| p.leads)
            .filter(|n| *n >= LEADS_MIN);
        if let Some(leads) = leads {
            return Some(Numbering::Around(leads));
        }
        if name.split('_').any(|word| THREE_LEADS.contains(&word)) {
            return Some(Numbering::Around(3));
        }
        let fixed = |word: &str| FIXED_LEADS.iter().find(|(name, _)| *name == word);
        if let Some((_, leads)) = name.split('_').find_map(fixed) {
            return Some(Numbering::Around(*leads));
        }
        ["BGA", "CSP", "WLP", "LGA"]
            .iter()
            .any(|grid| name.contains(grid))
            .then_some(Numbering::Grid)
    }
}

/// Whether leads 1, 2, 3... go around their middle in one direction: `Some(true)` for clockwise seen from the top
/// (y points down), `None` where they jump to and fro
fn clockwise(leads: &[Pt]) -> Option<bool> {
    let middle = |of: fn(&Pt) -> i64| {
        let least = leads.iter().map(of).min()?;
        let most = leads.iter().map(of).max()?;
        Some((least as f64 + most as f64) / 2.0)
    };
    let (cx, cy) = (middle(|p| p.x)?, middle(|p| p.y)?);
    let angles: Vec<f64> = leads
        .iter()
        .map(|p| (p.y as f64 - cy).atan2(p.x as f64 - cx))
        .collect();
    let turns: Vec<f64> = angles
        .iter()
        .zip(angles.iter().cycle().skip(1))
        .map(|(a, b)| (b - a + PI).rem_euclid(TAU) - PI)
        .collect();
    let once = (turns.iter().sum::<f64>().abs() - TAU).abs() < 1e-3;
    if once && turns.iter().all(|t| *t > TURN_MIN) {
        Some(true)
    } else if once && turns.iter().all(|t| *t < -TURN_MIN) {
        Some(false)
    } else {
        None
    }
}

/// `B12` as its row and column
fn row_and_column(number: &str) -> Option<(&str, u32)> {
    let digits = number.find(|c: char| c.is_ascii_digit())?;
    let (row, column) = number.split_at(digits);
    let letters = !row.is_empty() && row.bytes().all(|b| b.is_ascii_uppercase());
    letters.then_some((row, column.parse().ok()?))
}

/// Whether every ball with a next one in its row and in its column has them in the mirrored order; `None` where the
/// balls disagree or none has both
fn mirrored_grid(balls: &BTreeMap<(&str, u32), Pt>) -> Option<bool> {
    // `B` comes before `AA`
    let mut rows: Vec<&str> = balls.keys().map(|(row, _)| *row).collect();
    rows.sort_by_key(|row| (row.len(), *row));
    rows.dedup();
    let columns: BTreeSet<u32> = balls.keys().map(|(_, column)| *column).collect();
    let mut seen = BTreeSet::new();
    for ((row, column), at) in balls {
        let along = columns
            .range(column + 1..)
            .find_map(|c| balls.get(&(*row, *c)));
        let down = rows
            .iter()
            .skip_while(|r| *r != row)
            .skip(1)
            .find_map(|r| balls.get(&(*r, *column)));
        let Some((along, down)) = along.zip(down) else {
            continue;
        };
        let (ax, ay) = ((along.x - at.x) as f64, (along.y - at.y) as f64);
        let (dx, dy) = ((down.x - at.x) as f64, (down.y - at.y) as f64);
        seen.insert(ax * dy - ay * dx < 0.0);
    }
    match (seen.first(), seen.len()) {
        (Some(mirrored), 1) => Some(*mirrored),
        _ => None,
    }
}

/// The largest copper pad of each number: beside it a lead may have a via or a second land pattern
fn largest(pads: &[Pad]) -> BTreeMap<&str, &Pad> {
    let area = |p: &Pad| p.size.x as f64 * p.size.y as f64;
    let mut out: BTreeMap<&str, &Pad> = BTreeMap::new();
    for pad in pads.iter().filter(|p| {
        matches!(p.kind.as_str(), "smd" | "thru_hole")
            && !p.number.is_empty()
            && p.layers.iter().any(|l| l.ends_with(".Cu"))
    }) {
        let kept = out.entry(&pad.number).or_insert(pad);
        if area(pad) > area(kept) {
            *kept = pad;
        }
    }
    out
}

/// What is wrong with a footprint's numbers when they are the mirror image of its package's
fn mirrored(numbering: Numbering, pads: &[Pad]) -> Option<String> {
    let pads = largest(pads);
    match numbering {
        Numbering::Around(leads) => {
            let at: Vec<Pt> = (1..=leads)
                .map(|n| pads.get(n.to_string().as_str()).map(|p| p.at))
                .collect::<Option<_>>()?;
            clockwise(&at)?.then(|| {
                format!(
                    "pads 1 to {leads} go clockwise seen from the top, and the leads of this package counter-clockwise"
                )
            })
        }
        Numbering::Grid => {
            let balls: BTreeMap<(&str, u32), Pt> = pads
                .iter()
                .filter_map(|(number, pad)| Some((row_and_column(number)?, pad.at)))
                .collect();
            mirrored_grid(&balls)?.then(|| {
                "with row A at the top, the column numbers go from right to left seen from the top, and those of \
                 this package from left to right"
                    .to_owned()
            })
        }
    }
}

impl Check for Lib18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint named after a package whose pads have one order everywhere, against that order as the
    /// library draws it (a footprint on the back is turned to the front first): one finding per footprint over all
    /// its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        groups_by_index(cx, |i, _, f| {
            let numbering = Numbering::of(&f.lib_id)?;
            let local = layout.local_footprint(FootprintId::from_index(i));
            mirrored(numbering, &local.pads)
        })
        .into_iter()
        .map(|g| {
            cx.finding(&META)
                .parts(g.parts)
                .message(format!(
                    "{} ({}) is the mirror image of its package: {}",
                    g.lib_id, g.refs, g.what
                ))
                .fact("pad order", "mirrored", board_file(cx))
                .input("footprint", &g.lib_id)
                .input("pad order", &g.what)
                .fix(
                    "draw the pads from the top view of the package, or mirror the bottom view first; then update the \
                     board from the library and route the part again",
                )
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib18));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_with_a_common_order() {
        for (name, wanted) in [
            (
                "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm",
                Some(Numbering::Around(8)),
            ),
            ("Package_TO_SOT_SMD:SOT-23", Some(Numbering::Around(3))),
            (
                "Package_TO_SOT_SMD:SOT-323_SC-70",
                Some(Numbering::Around(3)),
            ),
            (
                "Package_TO_SOT_SMD:SOT-353_SC-70-5",
                Some(Numbering::Around(5)),
            ),
            (
                "Package_BGA:BGA-9_1.6x1.6mm_Layout3x3_P0.5mm",
                Some(Numbering::Grid),
            ),
            (
                "Package_CSP:LFCSP-16-1EP_3x3mm_P0.5mm_EP1.6x1.6mm",
                Some(Numbering::Around(16)),
            ),
            ("Package_TO_SOT_SMD:SOT-563", Some(Numbering::Around(6))),
            ("Package_TO_SOT_SMD:SOT-143R", None),
            ("Package_SO:TSOP-I-32_18.4x8mm_P0.5mm_Reverse", None),
            ("Package_DFN_QFN:DFN-3_1x1mm_P0.65mm", None),
            ("Package_TO_SOT_SMD:TO-263-2", None),
        ] {
            assert_eq!(Numbering::of(name), wanted, "{name}");
        }
    }

    #[test]
    fn directions() {
        let around = [(-1, -1), (-1, 1), (1, 1), (1, -1)].map(|(x, y)| Pt::new(x, y));
        assert_eq!(clockwise(&around), Some(false));
        let mut back = around;
        back.reverse();
        assert_eq!(clockwise(&back), Some(true));
        // Two rows numbered to and fro, as on a header
        let header = [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(x, y)| Pt::new(x, y));
        assert_eq!(clockwise(&header), None);
    }

    #[test]
    fn ball_names() {
        assert_eq!(row_and_column("A1"), Some(("A", 1)));
        assert_eq!(row_and_column("AB12"), Some(("AB", 12)));
        assert_eq!(row_and_column("12"), None);
        assert_eq!(row_and_column("EP"), None);
    }

    // U1: SOIC-8 drawn from below. Q1: the same mistake on a SOT-23. U3: a BGA with its columns from right to left.
    // U5: an LFCSP, which is no ball grid. Right: U2 (SOIC-8), Q2 (SOT-23 on the back of the board), U4 (BGA), J1 (a header numbered clockwise).
    #[test]
    fn mirrored_footprints() {
        let found = crate::testing::fingerprints(&Lib18, "lib-18_mirrored_footprint");
        assert_eq!(
            found,
            [
                "LIB-18:part Q1",
                "LIB-18:part U1",
                "LIB-18:part U3",
                "LIB-18:part U5"
            ],
            "{found:?}"
        );
    }
}
