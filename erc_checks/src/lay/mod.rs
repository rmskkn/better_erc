//! `LAY` - layout, placement and fabrication, on the board file as [`erc_model::layout::Layout`] keeps it

pub(crate) mod copper;
mod lay_1;
mod lay_10;
mod lay_11;
mod lay_12;
mod lay_13;
mod lay_14;
mod lay_15;
mod lay_16;
pub(crate) mod lay_16_copper;
mod lay_16_flow;
mod lay_17;
mod lay_18;
mod lay_20;
mod lay_21;
mod lay_22;
mod lay_23;
mod lay_24;
mod lay_25;
mod lay_4;
mod lay_5;
mod lay_6;
pub(crate) mod lay_6_marks;
mod lay_7;
mod lay_8;
mod lay_9;

use erc_model::layout::{Pad, Pt, Side};

/// Nanometres per millimetre, for thresholds given in millimetres
const NM_PER_MM: f64 = 1e6;

/// The two sides of a board
const SIDES: [Side; 2] = [Side::Front, Side::Back];

/// The distance between two points, nm
fn distance(a: Pt, b: Pt) -> f64 {
    ((a.x - b.x) as f64).hypot((a.y - b.y) as f64)
}

/// Whether a pad is on a side's layer of this kind (`Cu`, `Paste`), named itself (`F.Cu`) or by KiCad's wildcards
/// for both sides (`*.Cu`, `F&B.Cu`)
fn on_layer(pad: &Pad, side: Side, kind: &str) -> bool {
    pad.layers.iter().any(|l| {
        l.split_once('.')
            .is_some_and(|(s, k)| k == kind && (matches!(s, "*" | "F&B") || s == prefix(side)))
    })
}

/// The first letter of a side's layer names
fn prefix(side: Side) -> &'static str {
    match side {
        Side::Front => "F",
        Side::Back => "B",
    }
}

/// How messages name a side
fn side_name(side: Side) -> &'static str {
    match side {
        Side::Front => "top",
        Side::Back => "bottom",
    }
}
