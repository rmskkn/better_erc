//! The board layout: footprints with their pads, courtyards, silk and fab graphics, tracks, vias, zones, the
//! board outline and the stackup. Coordinates are integer nanometres (KiCad's internal unit), so geometry
//! compares exactly and the dump is deterministic. The whole layout comes from one board file, named in
//! [`Layout::file`]; attributes another source can contradict (a footprint's fields) are facts.

use crate::design::{Field, NetId, PartId};
use serde::{Deserialize, Serialize};
use std::fmt;

pub use draw_check::Pt;

/// A point from millimetres as KiCad files write them, rounded to the nanometre
pub fn pt_mm(x: f64, y: f64) -> Pt {
    Pt::new(mm_to_nm(x), mm_to_nm(y))
}

/// A point in nanometres that prints as `10.16,-2.54` in millimetres
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MmPt(pub Pt);

impl fmt::Display for MmPt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{},{}", Nm(self.0.x), Nm(self.0.y))
    }
}

/// Millimetres to nanometres, rounded
pub fn mm_to_nm(mm: f64) -> i64 {
    (mm * 1e6).round() as i64
}

/// A length in nanometres that prints as millimetres without trailing zeros (`2540000` as `2.54`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nm(pub i64);

impl fmt::Display for Nm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let a = self.0.unsigned_abs();
        let int = a / 1_000_000;
        let frac = a % 1_000_000;
        if frac == 0 {
            write!(f, "{sign}{int}")
        } else {
            let s = format!("{frac:06}");
            write!(f, "{sign}{int}.{}", s.trim_end_matches('0'))
        }
    }
}

impl Nm {
    /// Parses `2.54`, `-0.1`, `3` (millimetres) exactly, without going through a float
    pub fn parse(text: &str) -> Option<i64> {
        let (neg, t) = match text.strip_prefix('-') {
            Some(t) => (true, t),
            None => (false, text),
        };
        let (int, frac) = t.split_once('.').unwrap_or((t, ""));
        if int.is_empty() && frac.is_empty() || frac.len() > 6 {
            return None;
        }
        if !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
        let frac: i64 = format!("{frac:0<6}").parse().ok()?;
        let v = int.checked_mul(1_000_000)?.checked_add(frac)?;
        Some(if neg { -v } else { v })
    }
}

macro_rules! id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(pub u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }

            pub fn from_index(i: usize) -> Self {
                Self(i as u32)
            }
        }
    };
}

id!(
    /// A footprint on the board
    FootprintId
);
id!(
    /// A pad of a footprint
    PadId
);

/// A drawn shape on one layer
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub layer: String,
    pub geom: Geom,
    /// Stroke width; 0 for none
    pub width: i64,
    pub filled: bool,
}

/// Geometry of a shape
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Geom {
    Line(Pt, Pt),
    Rect(Pt, Pt),
    Circle {
        center: Pt,
        radius: i64,
    },
    Arc {
        start: Pt,
        mid: Pt,
        end: Pt,
    },
    Poly(Vec<Pt>),
    /// A Bézier curve by its four control points
    Bezier([Pt; 4]),
}

/// Front or back of the board
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Side {
    Front,
    Back,
}

/// A board layer from the layer table
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerDef {
    /// KiCad's layer number (changed between KiCad 8 and 9; kept as the file writes it)
    pub ordinal: i32,
    /// Canonical name (`F.Cu`, `In1.Cu`, `F.SilkS`)
    pub name: String,
    /// `signal`, `power`, `mixed`, `jumper`, `user`
    pub kind: String,
    /// User-given name, when set
    pub user_name: Option<String>,
}

/// One layer of the stackup (copper, dielectric, mask, silk, paste)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StackupLayer {
    pub name: String,
    /// `copper`, `core`, `prepreg`, `Top Solder Mask`, ...
    pub kind: String,
    pub thickness: Option<i64>,
    pub material: Option<String>,
    pub epsilon_r: Option<f64>,
}

/// The footprint attributes KiCad writes in `(attr ...)` and as flags
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FootprintAttrs {
    /// `smd`, `through_hole`, or none
    pub mount: Option<String>,
    pub board_only: bool,
    pub exclude_from_pos_files: bool,
    pub exclude_from_bom: bool,
    pub allow_missing_courtyard: bool,
    pub dnp: bool,
    pub allow_soldermask_bridges: bool,
}

/// Three numbers of a model entry: millimetres (`offset`), degrees (`rotate`) or a dimensionless factor (`scale`)
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Xyz {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Xyz {
    pub const fn new(x: f64, y: f64, z: f64) -> Xyz {
        Xyz { x, y, z }
    }
}

/// A footprint's `(model ...)` entry: its 3D shape file and how it sits against the footprint's own frame
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelEntry {
    /// As the file writes it, `${VAR}` references included
    pub path: String,
    /// Millimetres
    pub offset: Xyz,
    /// Dimensionless; `(1, 1, 1)` is no scaling
    pub scale: Xyz,
    /// Degrees, applied in KiCad's order: X, then Y, then Z
    pub rotate: Xyz,
    /// Left out of rendering and export
    pub hide: bool,
    /// `1.0` is opaque
    pub opacity: f64,
}

impl Default for ModelEntry {
    fn default() -> ModelEntry {
        ModelEntry {
            path: String::new(),
            offset: Xyz::default(),
            scale: Xyz::new(1.0, 1.0, 1.0),
            rotate: Xyz::default(),
            hide: false,
            opacity: 1.0,
        }
    }
}

/// A footprint placed on the board
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Footprint {
    pub reference: String,
    /// The schematic part this footprint belongs to, when the board belongs to a schematic: by
    /// [`schematic_path`](Self::schematic_path), else by designator
    pub part: Option<PartId>,
    /// KiCad's link to the schematic symbol: `/sheet-uuid/.../symbol-uuid` (not in the canonical dump)
    #[serde(default)]
    pub schematic_path: Option<String>,
    pub lib_id: String,
    pub value: String,
    pub side: Side,
    pub at: Pt,
    /// Degrees, counter-clockwise
    pub rotation: f64,
    pub attrs: FootprintAttrs,
    /// Fields other than Reference and Value (`Footprint`, `Datasheet`, `Mpn1`, ...)
    pub fields: Vec<Field>,
    pub pads: Vec<PadId>,
    /// Courtyard, silk, fab and other graphics of the footprint, absolute coordinates
    pub graphics: Vec<Shape>,
    /// Texts of the footprint (reference and value included): layer, text, position
    pub texts: Vec<BoardText>,
    /// Pad groups connected inside the footprint (net ties)
    pub net_tie_pad_groups: Vec<Vec<String>>,
    /// 3D model entries
    pub models: Vec<ModelEntry>,
    /// Clearance, mask, paste and thermal settings the footprint sets for all its pads
    #[serde(default)]
    pub settings: FootprintSettings,
    /// Copper zones and rule areas (keepouts) of the footprint, absolute coordinates
    #[serde(default)]
    pub zones: Vec<Zone>,
}

/// Settings a footprint sets for all its pads, unless a pad sets its own
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FootprintSettings {
    pub clearance: Option<i64>,
    pub solder_mask_margin: Option<i64>,
    pub solder_paste_margin: Option<i64>,
    pub solder_paste_ratio: Option<f64>,
    /// Zone connection: 0 none, 1 thermal, 2 solid, 3 through-hole thermal only
    pub zone_connect: Option<i32>,
    pub thermal_width: Option<i64>,
    pub thermal_gap: Option<i64>,
}

/// A text on the board or in a footprint
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardText {
    pub layer: String,
    pub text: String,
    pub at: Pt,
    /// Character height
    pub size: i64,
    pub hidden: bool,
    pub mirrored: bool,
}

/// A pad of a footprint
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pad {
    pub footprint: FootprintId,
    pub number: String,
    /// `smd`, `thru_hole`, `np_thru_hole`, `connect`
    pub kind: String,
    /// `rect`, `circle`, `oval`, `roundrect`, `trapezoid`, `chamfered_rect`, `custom`
    pub shape: String,
    /// Absolute position
    pub at: Pt,
    /// Absolute rotation, degrees
    pub rotation: f64,
    pub size: Pt,
    /// Drill diameter (x, y for an oval drill)
    pub drill: Option<Pt>,
    pub layers: Vec<String>,
    /// The board's net name for the pad
    pub net_name: Option<String>,
    /// The schematic net with that name, when the board belongs to a schematic
    pub net: Option<NetId>,
    /// `pad_prop_testpoint`, `pad_prop_fiducial_glob`, `pad_prop_heatsink`, ...
    pub property: Option<String>,
    pub pin_function: Option<String>,
    pub pin_type: Option<String>,
    pub solder_mask_margin: Option<i64>,
    pub solder_paste_margin: Option<i64>,
    pub solder_paste_ratio: Option<f64>,
    /// Zone connection override: 0 none, 1 thermal, 2 solid, 3 through-hole thermal only
    pub zone_connect: Option<i32>,
    /// Extra shapes of a custom pad, relative to the pad
    pub primitives: Vec<Shape>,
    /// Shape parameters, drill offset, clearance and thermal settings
    #[serde(default)]
    pub details: PadDetails,
}

/// The rest of a pad's shape and settings: what a footprint review compares beyond number, size and position
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PadDetails {
    /// Corner radius of a `roundrect` (or rounded `chamfered_rect`) as a ratio of the smaller side
    pub roundrect_rratio: Option<f64>,
    /// Chamfer size of a `chamfered_rect` as a ratio of the smaller side
    pub chamfer_ratio: Option<f64>,
    /// The chamfered corners: `top_left`, `top_right`, `bottom_left`, `bottom_right`
    pub chamfer: Vec<String>,
    /// Size difference of a `trapezoid`'s sides, x and y
    pub rect_delta: Option<Pt>,
    /// Offset of the pad's shape from its drill, relative to the pad
    pub drill_offset: Option<Pt>,
    /// Anchor shape of a `custom` pad (`rect`, `circle`)
    pub anchor: Option<String>,
    /// Clearance shape of a `custom` pad (`outline`, `convexhull`)
    pub custom_clearance: Option<String>,
    pub clearance: Option<i64>,
    pub thermal_bridge_width: Option<i64>,
    pub thermal_gap: Option<i64>,
    /// Degrees
    pub thermal_bridge_angle: Option<f64>,
    /// A KiCad 9+ padstack (shapes per copper layer), as canonical s-expression text without UUIDs
    pub padstack: Option<String>,
}

/// A track segment or arc
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub layer: String,
    pub start: Pt,
    /// The middle point of an arc track
    pub mid: Option<Pt>,
    pub end: Pt,
    pub width: i64,
    pub net_name: Option<String>,
}

/// A via
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Via {
    pub at: Pt,
    pub size: i64,
    pub drill: i64,
    /// The two copper layers it spans
    pub layers: Vec<String>,
    /// `through`, `blind`, `micro`
    pub kind: String,
    pub net_name: Option<String>,
}

/// A copper zone or a rule area
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub name: Option<String>,
    pub net_name: Option<String>,
    pub layers: Vec<String>,
    pub outline: Vec<Pt>,
    pub priority: u32,
    /// Pad connection: `thermal` (default), `solid`, `none`, `thru_hole_only`
    pub connect_pads: String,
    pub clearance: Option<i64>,
    pub min_thickness: Option<i64>,
    pub thermal_gap: Option<i64>,
    pub thermal_bridge_width: Option<i64>,
    /// A rule area: the keepouts it sets (`tracks`, `vias`, `pads`, `copperpour`, `footprints`), `not_allowed`
    pub keepout: Vec<(String, String)>,
    /// Whether it is filled
    pub filled: bool,
    /// The copper of the fill, one polygon for each island on each layer; empty when the zone was never filled, or
    /// no copper is left of it
    #[serde(default)]
    pub fills: Vec<ZoneFill>,
}

/// One filled polygon of a zone. A hole in it is joined to its outer edge by a slit without width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ZoneFill {
    pub layer: String,
    /// In nm, 32 bits each as in KiCad itself: the fills of a large board have hundreds of thousands of corners
    corners: Vec<[i32; 2]>,
}

impl ZoneFill {
    /// `None` when a corner is farther out than the 2.1 m that 32 bits hold
    pub fn new(layer: &str, corners: &[Pt]) -> Option<ZoneFill> {
        let narrow = |v: i64| i32::try_from(v).ok();
        let mut kept = Vec::with_capacity(corners.len());
        for p in corners {
            kept.push([narrow(p.x)?, narrow(p.y)?]);
        }
        Some(ZoneFill {
            layer: layer.to_owned(),
            corners: kept,
        })
    }

    pub fn corners(&self) -> impl ExactSizeIterator<Item = Pt> + '_ {
        self.corners
            .iter()
            .map(|[x, y]| Pt::new(i64::from(*x), i64::from(*y)))
    }
}

/// The board as read from a `.kicad_pcb`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// The board file, relative to the project directory
    pub file: String,
    /// Board thickness
    pub thickness: Option<i64>,
    pub layers: Vec<LayerDef>,
    pub stackup: Vec<StackupLayer>,
    /// The board's nets: its net table (KiCad 8 and 9), or the nets its items name (KiCad 10 has no table)
    pub net_names: Vec<String>,
    pub footprints: Vec<Footprint>,
    pub pads: Vec<Pad>,
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
    pub zones: Vec<Zone>,
    /// Board-level graphics: outline (`Edge.Cuts`), silk, fab, user layers
    pub graphics: Vec<Shape>,
    pub texts: Vec<BoardText>,
    /// Design settings of the board file (`pad_to_mask_clearance`, ...), as text
    pub setup: Vec<(String, String)>,
}

impl Layout {
    pub fn footprint(&self, id: FootprintId) -> &Footprint {
        &self.footprints[id.index()]
    }

    pub fn pad(&self, id: PadId) -> &Pad {
        &self.pads[id.index()]
    }

    /// Board outline shapes and cutouts (`Edge.Cuts`), those that footprints bring included
    pub fn outline(&self) -> impl Iterator<Item = &Shape> {
        self.graphics
            .iter()
            .chain(self.footprints.iter().flat_map(|f| &f.graphics))
            .filter(|s| s.layer == "Edge.Cuts")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nm_round_trip() {
        for (nm, text) in [
            (2_540_000, "2.54"),
            (-100_000, "-0.1"),
            (3_000_000, "3"),
            (1, "0.000001"),
            (0, "0"),
        ] {
            assert_eq!(Nm(nm).to_string(), text);
            assert_eq!(Nm::parse(text), Some(nm));
        }
        assert_eq!(Nm::parse("1.0000001"), None);
        assert_eq!(Nm::parse("x"), None);
        assert_eq!(MmPt(pt_mm(10.16, -2.54)).to_string(), "10.16,-2.54");
    }
}
