//! The solder paste opening of a pad: how far it goes past the pad's copper, or stays inside it, as KiCad 9 and 10
//! plot it (`PAD::GetSolderPasteMargin`, `plot_board_layers.cpp`). Paste margins set by custom DRC rules (KiCad 10)
//! are not read.

use crate::layout::{FootprintSettings, Pad, Pt};

/// A board's paste settings, for pads that set none and whose footprint sets none; all zero when the setup has none
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PasteDefaults {
    /// `pad_to_paste_clearance`, mm
    pub margin: f64,
    /// `pad_to_paste_clearance_ratio`, a share of the pad's size
    pub ratio: f64,
}

impl PasteDefaults {
    /// From a board's design settings ([`crate::Layout::setup`])
    pub fn of_setup(setup: &[(String, String)]) -> PasteDefaults {
        let get = |key: &str| {
            setup
                .iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| v.parse::<f64>().ok())
                .unwrap_or(0.0)
        };
        PasteDefaults {
            margin: get("pad_to_paste_clearance"),
            ratio: get("pad_to_paste_clearance_ratio"),
        }
    }
}

/// What the paste opening adds on each side of the pad in x and y, mm, negative where it is smaller than the pad.
///
/// The margin plus the ratio of the pad's size along that axis, each from the pad, else its footprint, else the
/// board. A pad without copper is its own opening and gets none; a trapezoid and a custom shape take the x margin all
/// round. An opening never shrinks past nothing, but for a custom shape, whose size is only its anchor's.
pub fn paste_margin(pad: &Pad, footprint: &FootprintSettings, board: PasteDefaults) -> [f64; 2] {
    if !pad.layers.iter().any(|l| l.ends_with(".Cu")) {
        return [0.0; 2];
    }
    let mm = |nm: i64| nm as f64 / 1e6;
    let margin = pad
        .solder_paste_margin
        .or(footprint.solder_paste_margin)
        .map_or(board.margin, mm);
    let ratio = pad
        .solder_paste_ratio
        .or(footprint.solder_paste_ratio)
        .unwrap_or(board.ratio);
    let Pt { x: w, y: h } = pad.size;
    let grow = |side: i64| margin + ratio * mm(side);
    let clamped = |side: i64| grow(side).max(-mm(side) / 2.0);
    match pad.shape.as_str() {
        "custom" => [grow(w); 2],
        "trapezoid" => [clamped(w); 2],
        _ => [clamped(w), clamped(h)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{FootprintId, PadDetails, pt_mm};

    /// A pad of 2 by 1 mm that sets no paste margins
    fn pad(shape: &str, layers: &[&str]) -> Pad {
        Pad {
            footprint: FootprintId(0),
            number: "1".into(),
            kind: "smd".into(),
            shape: shape.into(),
            at: Pt::default(),
            rotation: 0.0,
            size: pt_mm(2.0, 1.0),
            drill: None,
            layers: layers.iter().map(|l| (*l).to_owned()).collect(),
            net_name: None,
            net: None,
            property: None,
            pin_function: None,
            pin_type: None,
            solder_mask_margin: None,
            solder_paste_margin: None,
            solder_paste_ratio: None,
            zone_connect: None,
            primitives: Vec::new(),
            details: PadDetails::default(),
        }
    }

    const COPPER: &[&str] = &["F.Cu", "F.Mask", "F.Paste"];
    const BOARD: PasteDefaults = PasteDefaults {
        margin: -0.05,
        ratio: -0.1,
    };

    fn near(got: [f64; 2], want: [f64; 2]) {
        assert!(
            (got[0] - want[0]).abs() < 1e-9 && (got[1] - want[1]).abs() < 1e-9,
            "{got:?}, not {want:?}"
        );
    }

    #[test]
    fn the_ratio_is_of_each_side() {
        let none = FootprintSettings::default();
        // x: -0.05 - 0.1 * 2, y: -0.05 - 0.1 * 1
        near(
            paste_margin(&pad("rect", COPPER), &none, BOARD),
            [-0.25, -0.15],
        );
        // One value all round, from the width
        for shape in ["trapezoid", "custom"] {
            near(
                paste_margin(&pad(shape, COPPER), &none, BOARD),
                [-0.25, -0.25],
            );
        }
    }

    #[test]
    fn a_pad_without_copper_is_its_own_opening() {
        let settings = FootprintSettings {
            solder_paste_margin: Some(-100_000),
            ..FootprintSettings::default()
        };
        near(
            paste_margin(&pad("rect", &["F.Paste"]), &settings, BOARD),
            [0.0, 0.0],
        );
    }

    /// The margin and the ratio are looked up each on its own: pad, footprint, board
    #[test]
    fn pad_before_footprint_before_board() {
        let settings = FootprintSettings {
            solder_paste_margin: Some(-100_000),
            ..FootprintSettings::default()
        };
        let mut p = pad("rect", COPPER);
        near(paste_margin(&p, &settings, BOARD), [-0.3, -0.2]);
        p.solder_paste_margin = Some(0);
        p.solder_paste_ratio = Some(-0.2);
        near(paste_margin(&p, &settings, BOARD), [-0.4, -0.2]);
        p.solder_paste_ratio = Some(-0.6);
        near(paste_margin(&p, &settings, BOARD), [-1.0, -0.5]);
    }

    #[test]
    fn board_defaults_from_the_setup() {
        let setup = [
            ("pad_to_mask_clearance", "0.05"),
            ("pad_to_paste_clearance", "-0.02"),
            ("pad_to_paste_clearance_ratio", "-0.12"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()));
        assert_eq!(
            PasteDefaults::of_setup(&setup),
            PasteDefaults {
                margin: -0.02,
                ratio: -0.12
            }
        );
        assert_eq!(PasteDefaults::of_setup(&[]), PasteDefaults::default());
    }
}
