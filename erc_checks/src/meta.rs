//! What a check is: the [`Check`] trait, its [`CheckMeta`] (catalogue id, severity, tier, scope, declared data
//! [`Need`]s, overlaps, thresholds) and the static registry every check file adds itself to.

use crate::ctx::Ctx;
use crate::finding::Finding;
use serde::{Deserialize, Serialize};
use std::fmt;

/// How bad a finding is: the catalogue's three levels (🛑 ⚠️ 💡) plus info, worst first
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The board will not work or gets damaged
    Error,
    /// A risk or a margin that depends on the design
    Warning,
    /// Debug aids, tidiness, conventions
    Suggestion,
    /// Facts worth knowing, nothing to fix
    Info,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Suggestion => "suggestion",
            Severity::Info => "info",
        }
    }

    pub fn from_name(name: &str) -> Option<Severity> {
        Some(match name {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            "suggestion" => Severity::Suggestion,
            "info" => Severity::Info,
            _ => return None,
        })
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// How hard a check is to implement, as the catalogue's `impl:` says
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// The netlist alone
    Easy,
    /// Part data or a project setting first
    Mid,
    /// Analysis such as power states, signal following, layout geometry
    Hard,
    /// Not a rule: a human or an LLM judges candidates
    Judgement,
}

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Tier::Easy => "easy",
            Tier::Mid => "mid",
            Tier::Hard => "hard",
            Tier::Judgement => "judgement",
        }
    }

    pub fn from_name(name: &str) -> Option<Tier> {
        Some(match name {
            "easy" => Tier::Easy,
            "mid" => Tier::Mid,
            "hard" => Tier::Hard,
            "judgement" => Tier::Judgement,
            _ => return None,
        })
    }
}

/// What a check looks at: one board, or the system of boards joined through connectors
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Board,
    System,
}

/// A piece of data a check needs: the explicit data contract. Before a run the engine works out per board which
/// needs are available ([`crate::Availability`]); a check with a missing need is reported as not run, with what
/// would enable it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    /// Parts, pins and nets
    Graph,
    /// What kind each part is (resistor, MOSFET, connector)
    PartClasses,
    /// The Value fields
    Values,
    /// Power rails and grounds (NET-5)
    Rails,
    /// Rail voltages with their sources (NET-5)
    RailVoltages,
    /// What each pin is for (NET-7)
    PinRoles,
    /// Input thresholds and output levels of pins (NET-7)
    PinThresholds,
    /// Alternate and reset-time pin functions (NET-12)
    PinFunctions,
    /// Which rails can be off while others are on (NET-8)
    PowerStates,
    /// Signal following through parts (NET-10)
    Conduction,
    /// What each passive is for (NET-23)
    PassiveRoles,
    /// What each passive is made of, with its parameters (NET-24)
    PassiveTech,
    /// The board file
    Layout,
    /// The schematic drawing: labels, no-connect flags, sheet pins
    Drawing,
    /// The sheets as drawn: symbol boxes, wires, text extents (NET-26)
    Geometry,
    /// KiCad colour themes given to the run (`DRAW-42`)
    ColourTheme,
    /// The schematic tool's own project file (`.kicad_pro`): ERC and DRC rule severities and exclusions
    EcadProject,
    /// What is fitted: DNP flags and variant overrides the design states
    Variant,
    /// Part data from the part database or the lab's part store (CFG-5)
    PartDb,
    /// The parts snapshot beside the project, `parts.lock.toml` (CFG-9)
    PartsLock,
    /// The KiCad libraries and 3D model files of this PC, read on request (`libraries.read`)
    Libraries,
    /// A key of the better_erc project file (CFG-2): a section (`nets`), a net's fact, or a setting (`drawing.notes`),
    /// which `--set` may give too
    Project(&'static str),
    /// Several boards joined through connectors (NET-13)
    MultiBoard,
}

impl Need {
    /// A short name (`layout`, `project:nets.voltage`)
    pub fn name(self) -> String {
        match self {
            Need::Graph => "graph".into(),
            Need::PartClasses => "part classes".into(),
            Need::Values => "values".into(),
            Need::Rails => "rails".into(),
            Need::RailVoltages => "rail voltages".into(),
            Need::PinRoles => "pin roles".into(),
            Need::PinThresholds => "pin thresholds".into(),
            Need::PinFunctions => "pin functions".into(),
            Need::PowerStates => "power states".into(),
            Need::Conduction => "signal following".into(),
            Need::PassiveRoles => "passive roles".into(),
            Need::PassiveTech => "passive technology".into(),
            Need::Layout => "layout".into(),
            Need::Drawing => "schematic drawing".into(),
            Need::Geometry => "drawing geometry".into(),
            Need::ColourTheme => "colour theme".into(),
            Need::EcadProject => "KiCad project".into(),
            Need::Variant => "fitted parts".into(),
            Need::PartDb => "part data".into(),
            Need::PartsLock => "parts snapshot".into(),
            Need::Libraries => "libraries".into(),
            Need::Project(key) => format!("project file: {key}"),
            Need::MultiBoard => "multi-board".into(),
        }
    }
}

impl Need {
    /// Every need without a parameter, in declaration order: what `--require` and its completion offer
    pub const FIXED: &'static [Need] = &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinThresholds,
        Need::PinFunctions,
        Need::PowerStates,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
        Need::Layout,
        Need::Drawing,
        Need::Geometry,
        Need::ColourTheme,
        Need::EcadProject,
        Need::Variant,
        Need::PartDb,
        Need::PartsLock,
        Need::Libraries,
        Need::MultiBoard,
    ];

    /// The name on a command line (`pin-roles`, `project:nets.voltage`)
    pub fn slug(self) -> String {
        match self {
            Need::Graph => "graph".into(),
            Need::PartClasses => "part-classes".into(),
            Need::Values => "values".into(),
            Need::Rails => "rails".into(),
            Need::RailVoltages => "rail-voltages".into(),
            Need::PinRoles => "pin-roles".into(),
            Need::PinThresholds => "pin-thresholds".into(),
            Need::PinFunctions => "pin-functions".into(),
            Need::PowerStates => "power-states".into(),
            Need::Conduction => "conduction".into(),
            Need::PassiveRoles => "passive-roles".into(),
            Need::PassiveTech => "passive-tech".into(),
            Need::Layout => "layout".into(),
            Need::Drawing => "drawing".into(),
            Need::Geometry => "geometry".into(),
            Need::ColourTheme => "colour-theme".into(),
            Need::EcadProject => "ecad-project".into(),
            Need::Variant => "variant".into(),
            Need::PartDb => "part-db".into(),
            Need::PartsLock => "parts-lock".into(),
            Need::Libraries => "libraries".into(),
            Need::Project(key) => format!("project:{key}"),
            Need::MultiBoard => "multi-board".into(),
        }
    }

    /// The need a [`Need::slug`] names; `project:KEY` only for a key some registered check declares
    pub fn from_slug(slug: &str) -> Option<Need> {
        if let Some(key) = slug.strip_prefix("project:") {
            return registered()
                .iter()
                .flat_map(|c| c.meta().needs)
                .find(|n| matches!(n, Need::Project(k) if *k == key))
                .copied();
        }
        Need::FIXED.iter().find(|n| n.slug() == slug).copied()
    }

    /// One line on what the need is, for completion and help
    pub fn about(self) -> &'static str {
        match self {
            Need::Graph => "parts, pins and nets",
            Need::PartClasses => "what kind each part is",
            Need::Values => "the Value fields",
            Need::Rails => "power rails and grounds (NET-5)",
            Need::RailVoltages => "rail voltages with their sources (NET-5)",
            Need::PinRoles => "what each pin is for (NET-7)",
            Need::PinThresholds => "input thresholds and output levels (NET-7)",
            Need::PinFunctions => "alternate and reset-time pin functions (NET-12)",
            Need::PowerStates => "which rails can be off while others are on (NET-8)",
            Need::Conduction => "signal following through parts (NET-10)",
            Need::PassiveRoles => "what each passive is for (NET-23)",
            Need::PassiveTech => "what each passive is made of, with its parameters (NET-24)",
            Need::Layout => "the board file",
            Need::Drawing => "labels, no-connect flags, sheet pins",
            Need::Geometry => "the sheets as drawn: symbol boxes, wires, text extents (NET-26)",
            Need::ColourTheme => "KiCad colour themes, given with --theme",
            Need::EcadProject => {
                "the KiCad project file: ERC and DRC rule severities and exclusions"
            }
            Need::Variant => "DNP flags and variant overrides: what is fitted",
            Need::PartDb => "part data (CFG-5)",
            Need::PartsLock => "the parts snapshot, parts.lock.toml (CFG-9)",
            Need::Libraries => {
                "the KiCad libraries and 3D model files of this PC, read with --set libraries.read=yes"
            }
            Need::Project(_) => {
                "a key of the better_erc project file (CFG-2), or a setting given with --set"
            }
            Need::MultiBoard => "several boards joined through connectors (NET-13)",
        }
    }
}

/// The unit of a setting that names files, relative to the project directory and separated by commas; `default` is
/// unused and an unset path setting has no files
pub const PATHS: &str = "paths";

/// The unit of a setting that takes a free text (a font family); `default` is unused and an unset text setting has
/// no text
pub const TEXT: &str = "text";

/// The unit of a setting that takes a colour as KiCad writes it, `rgb(r, g, b)`; `default` is unused and an unset
/// colour setting has no colour
pub const COLOUR: &str = "colour";

/// A threshold of a check with its default; the project file will override it per project (CFG-2). A name starting
/// with `drawing.` is a setting several checks share, overridden under that name alone
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param {
    pub name: &'static str,
    pub default: f64,
    /// `ohm`, `V`, `A`, empty for a plain number, [`PATHS`] for a setting that names files, [`TEXT`] for a free text,
    /// [`COLOUR`] for a colour
    pub unit: &'static str,
    pub doc: &'static str,
    /// The words a word setting takes, in order; it holds the index of its word, `default` included. Empty for a
    /// number.
    pub choices: &'static [&'static str],
}

/// Everything about a check but its code. Id, severity and tier must match the catalogue line (a test asserts it).
#[derive(Debug)]
pub struct CheckMeta {
    /// The catalogue id (`I2C-3`)
    pub id: &'static str,
    /// The catalogue category (`I2C`)
    pub category: &'static str,
    /// The catalogue's severity; a project can override it
    pub severity: Severity,
    pub tier: Tier,
    pub scope: Scope,
    pub needs: &'static [Need],
    /// Checks this one supersedes on the same subjects (the catalogue's `≈`): their finding is folded into this
    /// one's as "also ..."
    pub overlaps: &'static [&'static str],
    pub params: &'static [Param],
}

impl CheckMeta {
    /// The default of a threshold
    pub fn param(&self, name: &str) -> Option<&Param> {
        self.params.iter().find(|p| p.name == name)
    }

    /// The page explaining the check: `docs/checks/i2c/i2c-3.md`
    pub fn doc_link(&self) -> String {
        doc_link(self.id)
    }
}

/// `docs/checks/i2c/i2c-3.md` for `I2C-3`
pub fn doc_link(id: &str) -> String {
    let category = id.split('-').next().unwrap_or(id).to_lowercase();
    format!("docs/checks/{category}/{}.md", id.to_lowercase())
}

/// The style checks: the DRAW checks that judge only how the drawing looks (orientation, alignment, spacing,
/// overlaps, wire routing, colours, note form). Editors show their findings as a group of their own, apart from the
/// findings that can point at a mistake in the circuit or the notes' meaning.
pub const STYLE: &[&str] = &[
    "DRAW-1", "DRAW-2", "DRAW-5", "DRAW-7", "DRAW-8", "DRAW-9", "DRAW-10", "DRAW-11", "DRAW-12",
    "DRAW-13", "DRAW-14", "DRAW-16", "DRAW-17", "DRAW-18", "DRAW-21", "DRAW-24", "DRAW-27",
    "DRAW-28", "DRAW-29", "DRAW-30", "DRAW-31", "DRAW-32", "DRAW-33", "DRAW-34", "DRAW-35",
    "DRAW-36", "DRAW-37", "DRAW-38", "DRAW-40", "DRAW-41", "DRAW-42", "DRAW-43", "DRAW-44",
    "DRAW-45", "DRAW-46", "DRAW-47", "DRAW-48", "DRAW-49", "DRAW-52", "DRAW-53", "DRAW-54",
    "DRAW-56",
];

/// Whether a check is one of the [`STYLE`] checks
pub fn is_style(id: &str) -> bool {
    STYLE.contains(&id)
}

/// A check: a pure function from the context (the design and its analyses) to findings
pub trait Check: Sync {
    fn meta(&self) -> &'static CheckMeta;

    /// The findings on the context's board; only called when every need is available
    fn run(&self, cx: &Ctx) -> Vec<Finding>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn need_slugs_round_trip() {
        for n in Need::FIXED {
            assert_eq!(Need::from_slug(&n.slug()), Some(*n), "{}", n.slug());
        }
        assert_eq!(Need::from_slug("pin-roles"), Some(Need::PinRoles));
        assert_eq!(Need::from_slug("pin roles"), None);
        assert_eq!(Need::from_slug("project:no.such.key"), None);
    }

    #[test]
    fn style_leaves_out_checks_that_can_hide_mistakes() {
        for n in [3, 4, 6, 15, 19, 20, 22, 23, 25, 26, 39, 50, 51] {
            assert!(!is_style(&format!("DRAW-{n}")), "DRAW-{n}");
        }
        assert!(is_style("DRAW-32"), "DRAW-32");
        assert_eq!(STYLE.len(), 42, "{STYLE:?}");
        assert!(STYLE.iter().all(|id| id.starts_with("DRAW-")), "{STYLE:?}");
    }
}

/// A check in the static registry; each check file submits one with `inventory::submit!`
pub struct Registered(pub &'static dyn Check);

inventory::collect!(Registered);

/// Every registered check, in catalogue order (category order of the catalogue, then number)
pub fn registered() -> Vec<&'static dyn Check> {
    let mut checks: Vec<&'static dyn Check> = inventory::iter::<Registered>
        .into_iter()
        .map(|r| r.0)
        .collect();
    checks.sort_by_key(|c| crate::catalogue::order_key(c.meta().id));
    checks
}

/// The registered check with this id
pub fn check(id: &str) -> Option<&'static dyn Check> {
    inventory::iter::<Registered>
        .into_iter()
        .map(|r| r.0)
        .find(|c| c.meta().id == id)
}
