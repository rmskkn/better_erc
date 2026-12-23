//! Packages: what a part's footprint says about how it is assembled. The footprint name gives the case size of a
//! chip part (`R_0402_1005Metric` is an 0402) and the mount type (`Resistor_SMD`, `PinHeader_1x04_P2.54mm`,
//! `TO-220-3_Vertical`); the board file, when it was read, says the side a footprint sits on and, through its pads,
//! the mount type for sure ([`PadMount`]). The footprint's own attribute (`attr smd` or `through_hole`) comes from
//! the library and is often wrong: a QFN with thermal vias or a USB-C receptacle with shell pegs marked through-hole.

use erc_model::layout::{Footprint, Layout, Pad, Side};
use erc_model::{Board, PartId};
use serde::{Deserialize, Serialize};

/// How a part is soldered
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mount {
    Smd,
    Tht,
}

impl Mount {
    pub fn name(self) -> &'static str {
        match self {
            Mount::Smd => "SMD",
            Mount::Tht => "THT",
        }
    }
}

/// A part's package as its footprint tells it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    /// The footprint library (`Resistor_SMD`), empty when the field has no `library:` prefix
    pub library: String,
    /// The footprint name without its library (`R_0402_1005Metric`)
    pub name: String,
    /// The imperial case code of a chip part (`0402`), from the name
    pub size: Option<&'static str>,
    /// SMD or through-hole: the footprint's pads when the board file was read and the footprint is in the BOM,
    /// else its attribute, else the name's reading
    pub mount: Option<Mount>,
    /// The side of the board, when the board file was read
    pub side: Option<Side>,
}

/// Imperial chip case codes with their metric names, smallest first
const SIZES: &[(&str, &str)] = &[
    ("01005", "0402Metric"),
    ("0201", "0603Metric"),
    ("0402", "1005Metric"),
    ("0603", "1608Metric"),
    ("0805", "2012Metric"),
    ("1008", "2520Metric"),
    ("1206", "3216Metric"),
    ("1210", "3225Metric"),
    ("1806", "4516Metric"),
    ("1812", "4532Metric"),
    ("2010", "5025Metric"),
    ("2220", "5750Metric"),
    ("2512", "6332Metric"),
];

/// A chip case size, ordered from the smallest (01005) to the largest
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CaseSize(usize);

impl CaseSize {
    /// Imperial 0402, metric 1005
    pub const IMPERIAL_0402: CaseSize = CaseSize(2);

    /// Every size, smallest first
    pub fn all() -> impl Iterator<Item = CaseSize> {
        (0..SIZES.len()).map(CaseSize)
    }

    /// The size of an imperial code (`0402`) or a metric name (`1005Metric`)
    pub fn parse(text: &str) -> Option<CaseSize> {
        SIZES
            .iter()
            .position(|(imperial, metric)| text == *imperial || text == *metric)
            .map(CaseSize)
    }

    /// The imperial code (`0402`)
    pub fn code(self) -> &'static str {
        SIZES[self.0].0
    }

    /// The nominal body length in mm: the first two digits of the metric code, in tenths
    pub fn length_mm(self) -> f64 {
        let tenths: u32 = SIZES[self.0].1[..2]
            .parse()
            .expect("every metric name in SIZES starts with two digits");
        f64::from(tenths) / 10.0
    }

    /// The nominal body width in mm: the next two digits of the metric code, in tenths
    pub fn width_mm(self) -> f64 {
        let tenths: u32 = SIZES[self.0].1[2..4]
            .parse()
            .expect("every metric name in SIZES starts with four digits");
        f64::from(tenths) / 10.0
    }
}

/// Name tokens of through-hole packages
const THT_WORDS: &[&str] = &[
    "THT",
    "DIP",
    "PDIP",
    "TO-92",
    "TO-220",
    "TO-247",
    "TO-3P",
    "Radial",
    "Axial",
    "PinHeader",
    "PinSocket",
    "IDC",
    "Terminal",
    "TerminalBlock",
    "DIN",
    "SIP",
    "ZIP",
];

/// Name tokens of surface-mount packages
const SMD_WORDS: &[&str] = &[
    "SMD", "SMT", "SOT", "SOIC", "SO", "SOP", "SSOP", "TSSOP", "MSOP", "VSSOP", "QFN", "VQFN",
    "WQFN", "UQFN", "DFN", "WDFN", "UDFN", "SON", "WSON", "VSON", "QFP", "LQFP", "TQFP", "BGA",
    "LGA", "WLCSP", "CSP", "SOD", "TO-252", "TO-263", "DPAK", "D2PAK", "PowerPAK", "SC-70",
    "SC-88", "MELF", "MiniMELF",
];

impl Package {
    /// Reads a footprint field (`Resistor_SMD:R_0402_1005Metric`); `None` for an empty one
    pub fn from_footprint(footprint: &str) -> Option<Package> {
        let footprint = footprint.trim();
        if footprint.is_empty() {
            return None;
        }
        let (library, name) = footprint.split_once(':').unwrap_or(("", footprint));
        let tokens: Vec<&str> = name.split(['_', ' ']).collect();
        let size = tokens.iter().find_map(|t| {
            SIZES
                .iter()
                .find(|(imperial, metric)| t == imperial || t == metric)
                .map(|(imperial, _)| *imperial)
        });
        let words = |list: &[&str]| {
            [library, name].iter().any(|s| {
                s.split(['_', ' ', ':']).any(|t| {
                    list.iter()
                        .any(|w| t.eq_ignore_ascii_case(w) || starts_with_word(t, w))
                })
            })
        };
        // An SMD header (`PinHeader_1x04_P1.27mm_Vertical_SMD`) is SMD: the explicit word wins
        let mount = if words(&["SMD", "SMT"]) {
            Some(Mount::Smd)
        } else if words(THT_WORDS) {
            Some(Mount::Tht)
        } else if size.is_some() || words(SMD_WORDS) {
            Some(Mount::Smd)
        } else {
            None
        };
        Some(Package {
            library: library.to_string(),
            name: name.to_string(),
            size,
            mount,
            side: None,
        })
    }

    /// A part's package: its Footprint field, with the board file's side and mount type (by the pads, else the
    /// attribute) when the layout was read and has the part's footprint
    pub fn of(board: &Board, part: PartId) -> Option<Package> {
        let field = board.part(part).field("Footprint").unwrap_or("");
        let placed = board.layout.as_ref().and_then(|l| {
            l.footprints
                .iter()
                .find(|f| f.part == Some(part))
                .map(|f| (l, f))
        });
        let mut p = match Package::from_footprint(field) {
            Some(p) => p,
            None => Package::from_footprint(&placed?.1.lib_id)?,
        };
        if let Some((layout, f)) = placed {
            p.side = Some(f.side);
            // A footprint left out of the BOM (a test point, a net tie, a logo) is not assembled: its pads say
            // nothing about a soldering step
            let assembled = !f.attrs.exclude_from_bom && !f.attrs.board_only;
            if let Some(m) = PadMount::of(layout, f)
                .filter(|_| assembled)
                .map(|r| r.mount)
                .or_else(|| attribute_mount(f))
            {
                p.mount = Some(m);
            }
        }
        Some(p)
    }

    /// The pad pitch the footprint name gives (`PinHeader_1x04_P2.54mm_Vertical`), mm
    pub fn pitch_mm(&self) -> Option<f64> {
        self.name
            .split('_')
            .find_map(|t| t.strip_prefix('P')?.strip_suffix("mm")?.parse().ok())
    }

    /// The case size when there is one, else the footprint name: what tells two packages of one value apart
    pub fn short(&self) -> &str {
        self.size.unwrap_or(&self.name)
    }
}

/// The mount type a footprint's attribute claims (`attr smd`, `attr through_hole`); `None` when unspecified
pub fn attribute_mount(f: &Footprint) -> Option<Mount> {
    match f.attrs.mount.as_deref() {
        Some("smd") => Some(Mount::Smd),
        Some("through_hole") => Some(Mount::Tht),
        _ => None,
    }
}

/// Why a plated through-hole pad does not make its footprint through-hole
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NotSoldered {
    /// A via of an exposed or thermal pad: the number of an SMD pad, or a small drill inside one
    ThermalVia,
    /// A shell, shield or mounting peg: a shield or mount number or pin name (`SH`, `S1`, `MP`, `SHIELD`), an
    /// unnumbered pad, or KiCad's mechanical or castellated fabrication property
    Peg,
}

impl NotSoldered {
    /// How a finding names pads of this kind (`thermal vias`)
    pub fn name(self) -> &'static str {
        match self {
            NotSoldered::ThermalVia => "thermal vias",
            NotSoldered::Peg => "shell or mounting pegs",
        }
    }
}

/// A plated through-hole pad the mount type leaves out
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PegPad {
    /// The pad number, empty for an unnumbered pad
    pub number: String,
    /// Why it does not count
    pub why: NotSoldered,
    /// KiCad's fabrication property says so too (`pad_prop_heatsink`, `pad_prop_mechanical`,
    /// `pad_prop_castellated`), so KiCad's DRC also leaves the pad out of its footprint type check
    pub marked: bool,
}

/// A footprint's mount type read from its pads: through-hole when at least one soldered pin is a plated
/// through-hole pad, else SMD when it has a numbered SMD copper pad. A footprint with SMD pins and through-hole
/// shell pegs is SMD: the pegs go through the board as pin-in-paste in the same reflow pass
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadMount {
    /// What the pads say
    pub mount: Mount,
    /// The numbers of the soldered plated through-hole pads, in pad order, each once
    pub through: Vec<String>,
    /// The plated through-hole pads left out, in pad order
    pub left_out: Vec<PegPad>,
}

/// Number prefixes and pin names of shields, shells and mounting pegs; a number may add digits (`S1`, `MP2`)
const PEG_WORDS: &[&str] = &[
    "S", "SH", "SHLD", "SHIELD", "SHELL", "MP", "MH", "MNT", "MOUNT", "CASE",
];

/// The largest drill that counts as a thermal via inside an SMD pad, nm
const THERMAL_VIA_DRILL_MAX_NM: i64 = 500_000;

/// `SH`, `S1`, `MP2`, `shield`: a peg word with digits after it, or a pin name that is one
pub fn peg_name(text: &str) -> bool {
    let base = text.trim_end_matches(|c: char| c.is_ascii_digit());
    PEG_WORDS.iter().any(|w| base.eq_ignore_ascii_case(w))
}

fn on_copper(pad: &Pad) -> bool {
    pad.layers.iter().any(|l| l.ends_with(".Cu"))
}

/// `pt` lies inside the pad's rectangle (its rotation counted the way KiCad turns pads, y down)
pub fn inside(pad: &Pad, pt: erc_model::layout::Pt) -> bool {
    let (dx, dy) = ((pt.x - pad.at.x) as f64, (pt.y - pad.at.y) as f64);
    let (sin, cos) = pad.rotation.to_radians().sin_cos();
    let (lx, ly) = (dx * cos - dy * sin, dx * sin + dy * cos);
    lx.abs() <= pad.size.x as f64 / 2.0 && ly.abs() <= pad.size.y as f64 / 2.0
}

impl PadMount {
    /// The mount type of a placed footprint by its pads; `None` when it has no soldered pad (a mounting hole, a
    /// logo)
    pub fn of(layout: &Layout, f: &Footprint) -> Option<PadMount> {
        let pads: Vec<&Pad> = f.pads.iter().map(|id| layout.pad(*id)).collect();
        let smd: Vec<&Pad> = pads
            .iter()
            .copied()
            .filter(|p| p.kind == "smd" && on_copper(p))
            .collect();
        let mut through: Vec<String> = Vec::new();
        let mut left_out = Vec::new();
        for pad in pads.iter().filter(|p| p.kind == "thru_hole") {
            let property = pad.property.as_deref().unwrap_or("");
            let marked = matches!(
                property,
                "pad_prop_heatsink" | "pad_prop_mechanical" | "pad_prop_castellated"
            );
            let small = pad
                .drill
                .is_some_and(|d| d.x.max(d.y) <= THERMAL_VIA_DRILL_MAX_NM);
            let why = if property == "pad_prop_mechanical"
                || peg_name(&pad.number)
                || pad.pin_function.as_deref().is_some_and(peg_name)
            {
                Some(NotSoldered::Peg)
            } else if property == "pad_prop_heatsink"
                || smd
                    .iter()
                    .any(|s| s.number == pad.number || (small && inside(s, pad.at)))
            {
                Some(NotSoldered::ThermalVia)
            } else if marked || pad.number.is_empty() {
                Some(NotSoldered::Peg)
            } else {
                None
            };
            match why {
                Some(why) => left_out.push(PegPad {
                    number: pad.number.clone(),
                    why,
                    marked,
                }),
                None if !through.contains(&pad.number) => through.push(pad.number.clone()),
                None => {}
            }
        }
        let mount = if !through.is_empty() {
            Mount::Tht
        } else if smd.iter().any(|p| !p.number.is_empty()) {
            Mount::Smd
        } else {
            return None;
        };
        Some(PadMount {
            mount,
            through,
            left_out,
        })
    }
}

/// `TO-220-3` starts with the word `TO-220`, `SOT-23-5` with `SOT`, `QFN-32-1EP` with `QFN`: a word followed by
/// `-` and more
fn starts_with_word(token: &str, word: &str) -> bool {
    token.len() > word.len()
        && token.is_char_boundary(word.len())
        && token[..word.len()].eq_ignore_ascii_case(word)
        && token[word.len()..].starts_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(f: &str) -> (Option<&'static str>, Option<Mount>) {
        let p = Package::from_footprint(f).unwrap();
        (p.size, p.mount)
    }

    #[test]
    fn case_sizes() {
        assert_eq!(CaseSize::IMPERIAL_0402.code(), "0402");
        assert_eq!(CaseSize::parse("1005Metric"), Some(CaseSize::IMPERIAL_0402));
        assert!(CaseSize::parse("0201") < CaseSize::parse("0402"));
        assert_eq!(CaseSize::IMPERIAL_0402.length_mm(), 1.0);
        assert_eq!(CaseSize::parse("2512").map(CaseSize::length_mm), Some(6.3));
        assert_eq!(CaseSize::parse("2512").map(CaseSize::width_mm), Some(3.2));
        assert!(CaseSize::all().all(|c| c.length_mm() > c.width_mm() && c.width_mm() > 0.0));
        assert_eq!(CaseSize::parse("0403"), None);
    }

    #[test]
    fn pitches_in_footprint_names() {
        let pitch = |f: &str| Package::from_footprint(f).unwrap().pitch_mm();
        assert_eq!(
            pitch("Connector_FFC-FPC:Hirose_FH12-4S-1SH_1x04-1MP_P1.00mm_Horizontal"),
            Some(1.0)
        );
        assert_eq!(pitch("Connector_USB:USB_C_Plug"), None);
    }

    #[test]
    fn footprint_names() {
        assert_eq!(
            read("Resistor_SMD:R_0402_1005Metric"),
            (Some("0402"), Some(Mount::Smd))
        );
        assert_eq!(read("C_0603_1608Metric"), (Some("0603"), Some(Mount::Smd)));
        assert_eq!(read("Lib:C_1608Metric"), (Some("0603"), Some(Mount::Smd)));
        assert_eq!(
            read("Connector_PinHeader_2.54mm:PinHeader_1x04_P2.54mm_Vertical"),
            (None, Some(Mount::Tht))
        );
        assert_eq!(
            read("Connector_PinHeader_1.27mm:PinHeader_1x04_P1.27mm_Vertical_SMD"),
            (None, Some(Mount::Smd))
        );
        assert_eq!(
            read("Package_TO_SOT_THT:TO-220-3_Vertical"),
            (None, Some(Mount::Tht))
        );
        assert_eq!(
            read("Package_TO_SOT_SMD:SOT-23-5"),
            (None, Some(Mount::Smd))
        );
        assert_eq!(
            read("Capacitor_THT:CP_Radial_D5.0mm_P2.00mm"),
            (None, Some(Mount::Tht))
        );
        assert_eq!(read("MyLib:Odd"), (None, None));
        assert!(Package::from_footprint("  ").is_none());
    }
}
