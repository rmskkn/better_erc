//! The context a check runs in: the design, the board, the variant, the project's overrides, and the analyses,
//! each built on first use and shared read-only by all checks running in parallel. And [`Availability`]: which
//! data a board has, worked out before a run.

use crate::finding::FindingBuilder;
use crate::internals::PartSettings;
use crate::libraries::{FootprintModels, Libraries};
use crate::meta::{COLOUR, CheckMeta, Need, PATHS, Severity, TEXT};
use crate::project_file::derating::Derating;
use crate::project_file::intent::{ConnectorFacts, Intent};
use crate::project_file::nets::{NetFacts, ProjectNets};
use crate::project_file::part_files;
use crate::project_file::power_states::{self, PowerStateDef};
use crate::units::Units;
use erc_analysis::buses::Inputs as InterfaceInputs;
use erc_analysis::conduction::Conduction;
use erc_analysis::drawing::Drawing;
use erc_analysis::passive_role::{Circuit, PassiveRoles};
use erc_analysis::passive_tech::{PassiveTech, Sources};
use erc_analysis::pins::Pins;
use erc_analysis::power_states::PowerStates;
use erc_analysis::power_tree::PowerTree;
use erc_analysis::scene::Scene;
use erc_analysis::{Feeds, I2cBuses, Interfaces, PartClasses, Power, PowerOptions, Values};
use erc_model::geometry::{Colour, Theme};
use erc_model::part_data::McuPins;
use erc_model::{Board, BoardId, Design, PartId, Provenance, VariantId, View};
use erc_parts::PartsLock;
use erc_parts::db::BoardParts;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// What a project changes about the checks: the hook the project file (CFG-2) fills
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// The project file these come from, for the provenance of an overridden threshold
    pub file: Option<String>,
    /// Severity per check id, over the catalogue's
    pub severity: BTreeMap<String, Severity>,
    /// Thresholds per `CHECK-ID.param` (`I2C-9.min_pull_up`), over the check's defaults; a shared setting by its
    /// own name (`drawing.pin_lead`)
    pub params: BTreeMap<String, f64>,
    /// Check ids not to run
    pub disabled: BTreeSet<String>,
    /// The colour themes the sheets are looked at on
    #[serde(default)]
    pub themes: Vec<Theme>,
    /// What the project states about nets, by net name
    #[serde(default)]
    pub nets: BTreeMap<String, NetFacts>,
    /// The power states the project names (NET-8)
    #[serde(default)]
    pub power_states: BTreeMap<String, PowerStateDef>,
    /// Derating factors per part class and technology
    #[serde(default)]
    pub derating: Derating,
    /// The project's own part database files (`parts/*.toml`), text by file name; [`Config::read_paths`] fills it
    #[serde(default)]
    pub part_files: BTreeMap<String, String>,
    /// What the project states about its connectors, by reference (CFG-2)
    #[serde(default)]
    pub connectors: BTreeMap<String, ConnectorFacts>,
    /// What the design is for (CFG-2)
    #[serde(default)]
    pub intent: Intent,
    /// The files each path setting names (`drawing.notes`), relative to the project directory, as given
    #[serde(default)]
    pub paths: BTreeMap<String, Vec<String>>,
    /// The text settings by their key (`drawing.font`)
    #[serde(default)]
    pub texts: BTreeMap<String, String>,
    /// The text of each file of [`Config::paths`], by its path as given; [`Config::read_paths`] fills it
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// The units of positions and lengths in messages (CFG-10); `None`: not set here, millimetres unless a
    /// config laid over it sets them
    #[serde(default)]
    pub units: Option<Units>,
    /// Internals entries the project defines, by name (CFG-11)
    #[serde(default)]
    pub internals: BTreeMap<String, crate::internals::InternalsDef>,
    /// What the project states about parts, by reference: internals and pin roles (CFG-11)
    #[serde(default)]
    pub parts: BTreeMap<String, crate::internals::PartSettings>,
    /// Boards the project links to its parts, by entry name (NET-13)
    #[serde(default)]
    pub linked: BTreeMap<String, crate::link::LinkedDef>,
    /// Boards placed on a breakout's needles by position, by link name (NET-13)
    #[serde(default)]
    pub positions: BTreeMap<String, crate::needles::PositionDef>,
}

impl Config {
    /// Whether the project sets `key`: a section (`nets`, `connectors`, `intent`), an entry (`nets.+3V3`,
    /// `connectors.J1`), its fact (`nets.+3V3.voltage`, `intent.ambient`), or that fact of any entry
    /// (`nets.voltage`, `connectors.cable_length`)
    pub fn sets(&self, key: &str) -> bool {
        match key.split_once('.') {
            None => match key {
                "nets" => !self.nets.is_empty(),
                "links" => !self.positions.is_empty(),
                "connectors" => !self.connectors.is_empty(),
                "intent" => self.intent != Intent::default(),
                _ => false,
            },
            Some(("nets", rest)) => entry_sets(&self.nets, rest, NetFacts::KEYS, NetFacts::sets),
            Some(("connectors", rest)) => entry_sets(
                &self.connectors,
                rest,
                ConnectorFacts::KEYS,
                ConnectorFacts::sets,
            ),
            Some(("intent", fact)) => self.intent.sets(fact),
            Some(("parts", rest)) => {
                entry_sets(&self.parts, rest, PartSettings::KEYS, PartSettings::sets)
            }
            Some(_) => {
                self.params.contains_key(key)
                    || self.paths.contains_key(key)
                    || self.texts.contains_key(key)
            }
        }
    }

    /// `other` over this: its settings, path settings and their files, part files, severities, disabled checks, themes
    /// and set derating factors win; nets, connectors and the intent merge fact by fact
    pub fn overlay(&mut self, other: &Config) {
        if other.file.is_some() {
            self.file.clone_from(&other.file);
        }
        self.severity
            .extend(other.severity.iter().map(|(k, v)| (k.clone(), *v)));
        self.params
            .extend(other.params.iter().map(|(k, v)| (k.clone(), *v)));
        self.disabled.extend(other.disabled.iter().cloned());
        self.themes.extend(other.themes.iter().cloned());
        for (name, facts) in &other.nets {
            self.nets.entry(name.clone()).or_default().overlay(facts);
        }
        for (reference, facts) in &other.connectors {
            self.connectors
                .entry(reference.clone())
                .or_default()
                .overlay(facts);
        }
        self.intent.overlay(&other.intent);
        self.part_files
            .extend(other.part_files.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.derating.overlay(&other.derating);
        self.paths
            .extend(other.paths.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.files
            .extend(other.files.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.texts
            .extend(other.texts.iter().map(|(k, v)| (k.clone(), v.clone())));
        if other.units.is_some() {
            self.units = other.units;
        }
        self.internals
            .extend(other.internals.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.parts
            .extend(other.parts.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.linked
            .extend(other.linked.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.positions
            .extend(other.positions.iter().map(|(k, v)| (k.clone(), v.clone())));
    }

    /// Sets a threshold by its key: a setting of `CHECK-ID.param`, or a shared one by its own name. A key no
    /// registered check declares is refused.
    pub fn set(&mut self, key: &str, value: f64) -> Result<(), String> {
        let p = declared(key)?;
        if p.unit == PATHS {
            return Err(format!("{key} takes file paths, not {value}"));
        }
        if p.unit == TEXT {
            return Err(format!("{key} takes a text, not the number {value}"));
        }
        if p.unit == COLOUR {
            return Err(format!("{key} takes a colour, rgb(r, g, b), not {value}"));
        }
        let index = value as usize;
        if !p.choices.is_empty()
            && (value.fract() != 0.0 || value < 0.0 || index >= p.choices.len())
        {
            return Err(format!(
                "{key} takes {}, not {value}",
                p.choices.join(" or ")
            ));
        }
        self.params.insert(key.to_string(), value);
        Ok(())
    }

    /// Sets a setting from its text: a number, one of a word setting's words (`drawing.clearance.spacing=sparse`),
    /// file paths, a free text (`drawing.font=IBM Plex Sans`) or a colour (`drawing.note.colour.todo=rgb(0, 131, 143)`)
    pub fn set_text(&mut self, key: &str, value: &str) -> Result<(), String> {
        let p = declared(key)?;
        if p.unit == PATHS {
            let paths: Vec<String> = value
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .collect();
            if paths.is_empty() {
                return Err(format!("{key} takes file paths, separated by commas"));
            }
            self.paths.insert(key.to_string(), paths);
            return Ok(());
        }
        if p.unit == TEXT {
            self.texts.insert(key.to_owned(), value.trim().to_owned());
            return Ok(());
        }
        if p.unit == COLOUR {
            let colour = Colour::parse(value)
                .ok_or_else(|| format!("{key} takes a colour, rgb(r, g, b), not {value}"))?;
            self.texts.insert(key.to_owned(), colour.to_string());
            return Ok(());
        }
        if let Some(i) = p.choices.iter().position(|c| *c == value) {
            return self.set(key, i as f64);
        }
        match value.parse() {
            Ok(v) => self.set(key, v),
            Err(_) if !p.choices.is_empty() => Err(format!(
                "{key} takes {}, not {value}",
                p.choices.join(" or ")
            )),
            Err(_) => Err(format!("{key} takes a number, not {value}")),
        }
    }

    /// A text setting's text, when it is set
    pub fn text(&self, key: &str) -> Option<&str> {
        self.texts.get(key).map(String::as_str)
    }

    /// A colour setting's colour, when it is set
    pub fn colour(&self, key: &str) -> Option<Colour> {
        self.text(key).and_then(Colour::parse)
    }

    /// Reads the files the path settings name, relative to `dir`, into [`Config::files`], and the part files of its
    /// `parts/` directory into [`Config::part_files`]
    ///
    /// # Errors
    ///
    /// A file that cannot be read, is not UTF-8 or is larger than 4 MiB; too many part files.
    pub fn read_paths(&mut self, dir: &Path) -> Result<(), String> {
        for (key, paths) in &self.paths {
            for path in paths {
                let text = part_files::read_text(key, &dir.join(path))?;
                self.files.insert(path.clone(), text);
            }
        }
        self.read_part_files(dir)
    }

    /// Reads the part files of the `parts/` directory in `dir` into [`Config::part_files`]
    ///
    /// # Errors
    ///
    /// A file that cannot be read, is not UTF-8 or is larger than 4 MiB; too many part files.
    pub fn read_part_files(&mut self, dir: &Path) -> Result<(), String> {
        self.part_files.extend(part_files::read(dir)?);
        Ok(())
    }
}

/// Whether `rest` of a key names an entry (`J1`, quoted or not), a fact of one (`J1.hot_plug`) or a fact any entry
/// states (`hot_plug`)
fn entry_sets<T>(
    entries: &BTreeMap<String, T>,
    rest: &str,
    facts: &[&str],
    sets: impl Fn(&T, &str) -> bool,
) -> bool {
    let entry = |name: &str| entries.get(name.trim_matches('"'));
    if facts.contains(&rest) && entries.values().any(|e| sets(e, rest)) {
        return true;
    }
    match rest.rsplit_once('.') {
        Some((name, fact)) if facts.contains(&fact) => entry(name).is_some_and(|e| sets(e, fact)),
        _ => entry(rest).is_some(),
    }
}

/// The setting a registered check declares under `key`
pub(crate) fn declared(key: &str) -> Result<crate::meta::Param, String> {
    crate::meta::registered()
        .into_iter()
        .find_map(|c| {
            let m = c.meta();
            m.params
                .iter()
                .find(|p| param_key(m, p.name) == key)
                .copied()
        })
        .ok_or_else(|| format!("no check has the setting {key}"))
}

/// Whether a board has the data a [`Need`] asks for
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "availability")]
pub enum Availability {
    Available,
    /// Known for `have` of `of` items: checks run on what there is, and the report says how much that was
    Partial {
        have: usize,
        of: usize,
        what: String,
    },
    /// Not there, and why (what would provide it)
    Missing {
        why: String,
    },
}

impl Availability {
    /// What the context's board has of `need`, from the analyses the checks will use (built here when first
    /// asked, then shared)
    pub fn of(need: Need, cx: &Ctx) -> Availability {
        let design = cx.design;
        let board = cx.board();
        let components: Vec<PartId> = cx.components().collect();
        let missing = |why: &str| Availability::Missing { why: why.into() };
        let count = |have: usize, of: usize, what: &str| {
            if of == 0 || have == of {
                Availability::Available
            } else if have == 0 {
                Availability::Missing {
                    why: format!("no part has {what}"),
                }
            } else {
                Availability::Partial {
                    have,
                    of,
                    what: what.into(),
                }
            }
        };
        match need {
            // Following a signal needs parts to follow it through
            Need::Graph | Need::Conduction => {
                if components.is_empty() {
                    missing("the design has no parts")
                } else {
                    Availability::Available
                }
            }
            // Classes always resolve, by the designator prefix as an assumption at worst: partial, never missing
            Need::PartClasses => {
                let c = cx.classes().coverage(board);
                if c.known == c.components() {
                    Availability::Available
                } else {
                    Availability::Partial {
                        have: c.known,
                        of: c.components(),
                        what: format!(
                            "a class from the library symbol or its description ({} by designator prefix, assumed; {} unknown)",
                            c.assumed, c.unknown
                        ),
                    }
                }
            }
            Need::Values => count(
                components
                    .iter()
                    .filter(|p| erc_analysis::value::value_text(cx.view(), **p).is_some())
                    .count(),
                components.len(),
                "a value",
            ),
            Need::Layout => {
                if board.layout.is_some() {
                    Availability::Available
                } else if board.source.tool == "altium-pdf" {
                    missing(
                        "no layout: a schematic PDF carries none (its PCB prints are drawings only)",
                    )
                } else {
                    missing("no layout: import the project with its .kicad_pcb")
                }
            }
            Need::Drawing => {
                if Drawing::available(board) {
                    Availability::Available
                } else if board.source.tool == "altium-pdf" {
                    missing(
                        "no schematic drawing: a Smart PDF gives net labels and ports but no wires or no-connect flags",
                    )
                } else {
                    missing(
                        "no schematic drawing (labels, no-connect flags): import the .kicad_sch, not a netlist",
                    )
                }
            }
            Need::Geometry => {
                if board.geometry.is_some() {
                    Availability::Available
                } else {
                    missing(
                        "no drawing geometry: import the .kicad_sch, not a netlist or a PDF (NET-26)",
                    )
                }
            }
            Need::ColourTheme => {
                if cx.themes().is_empty() {
                    missing("no colour theme: pass KiCad's colors/*.json with --theme")
                } else {
                    Availability::Available
                }
            }
            Need::EcadProject => {
                let files = &board.source.files;
                if files.iter().any(|f| f.ends_with(".kicad_pro")) {
                    Availability::Available
                } else {
                    missing("no KiCad project file: import the schematic with its .kicad_pro")
                }
            }
            Need::Variant => {
                let stated = matches!(board.source.tool.as_str(), "kicad" | "kicad-netlist")
                    || !board.variants.is_empty()
                    || board.parts.iter().any(|p| !p.flags.dnp.is_empty());
                if stated {
                    Availability::Available
                } else {
                    missing(
                        "the design states no DNP flags or variants: every part counts as fitted",
                    )
                }
            }
            Need::MultiBoard => {
                if design.links.is_empty() {
                    missing(
                        "one board only: join boards through connectors in the project file (NET-13)",
                    )
                } else {
                    Availability::Available
                }
            }
            Need::Rails => {
                let p = cx.power();
                if p.rails.is_empty() && p.grounds.is_empty() {
                    missing(
                        "no net reads as a rail or ground: name rails `+3V3`, `VDD_1V8`, grounds `GND`, or use power symbols and power pins (NET-5)",
                    )
                } else {
                    Availability::Available
                }
            }
            Need::RailVoltages => {
                let (have, of) = cx.power().voltage_coverage();
                if of == 0 {
                    missing("no rails (NET-5)")
                } else if have == 0 {
                    missing(
                        "no rail name carries a voltage (`+3V3`, `VDD_1V8`, `-5V`); set them under `[nets]` in the project file (CFG-2)",
                    )
                } else if have == of {
                    Availability::Available
                } else {
                    Availability::Partial {
                        have,
                        of,
                        what: "rails with a voltage".into(),
                    }
                }
            }
            Need::PinRoles | Need::PinThresholds | Need::PinFunctions | Need::PartDb => {
                pin_and_part_data(need, cx, &components)
            }
            Need::PowerStates => {
                if cx.power_states().sources.is_empty() {
                    missing(
                        "no connector or battery brings a rail in, so no rail is followed back to a source (NET-8)",
                    )
                } else {
                    Availability::Available
                }
            }
            Need::PassiveRoles => match cx.passive_roles().coverage() {
                (0, _) => missing("the circuit shows no role of any passive (NET-23)"),
                (have, of) => count(have, of, "a passive role"),
            },
            Need::PassiveTech => match cx.passive_tech().coverage() {
                (0, _) => missing(
                    "nothing says what any passive is made of: add MPN fields, or `Dielectric` fields on the capacitors (NET-24)",
                ),
                (have, of) => count(have, of, "a passive technology"),
            },
            Need::PartsLock => {
                if cx.parts.is_some() {
                    Availability::Available
                } else {
                    missing(
                        "no parts snapshot beside the project: `berc parts refresh` writes parts.lock.toml (CFG-9)",
                    )
                }
            }
            Need::Libraries => {
                if board.source.tool != "kicad" {
                    missing("no KiCad design: its parts name no KiCad libraries")
                } else if cx.libraries.is_some() {
                    Availability::Available
                } else if crate::libraries::asked(cx.config) {
                    missing(
                        "the libraries of a linked board are not read: check that board by itself",
                    )
                } else {
                    missing(
                        "the KiCad libraries and 3D model files are read only when asked: --set libraries.read=yes, or `read = \"yes\"` under `[libraries]` in the project file",
                    )
                }
            }
            // Derating factors have defaults in code: never missing
            Need::Project(key) if key == "derating" || key.starts_with("derating.") => {
                Availability::Available
            }
            Need::Project(key) if declared(key).is_ok_and(|p| p.unit == PATHS) => {
                match cx.path_files(key) {
                    Some(Ok(_)) => Availability::Available,
                    Some(Err(path)) => {
                        missing(&format!("`{key}` names {path}, which was not read"))
                    }
                    None => missing(&format!(
                        "`{key}` is not set: --set {key}=FILE or the better_erc project file (CFG-2)"
                    )),
                }
            }
            // A setting given with --set, without a project file
            Need::Project(key) if declared(key).is_ok() && cx.config.sets(key) => {
                Availability::Available
            }
            Need::Project(key) => match &cx.config.file {
                None => Availability::Missing {
                    why: format!("no better_erc project file (CFG-2): it would set `{key}`"),
                },
                Some(file) if !cx.config.sets(key) => Availability::Missing {
                    why: format!("{file} does not set `{key}`"),
                },
                Some(_) => Availability::Available,
            },
        }
    }
}

/// Whether the pin model, the vendor's MCU pin data or the part database knows anything of the board
fn pin_and_part_data(need: Need, cx: &Ctx, components: &[PartId]) -> Availability {
    let (known, why) = match need {
        Need::PinFunctions => (
            !cx.mcu_pins().pins.is_empty(),
            "no MCU the vendor pin data covers: give the MCU's full part number in its value or MPN field (NET-12)",
        ),
        Need::PartDb => (
            !cx.part_data().entries.is_empty(),
            "no part data for a part of this board: describe the part in a TOML file in `parts/` beside the project file (CFG-5)",
        ),
        _ => {
            let (board, pins) = (cx.board(), cx.pins());
            let mut all = components.iter().flat_map(|p| &board.part(*p).pins);
            (
                all.any(|pin| pins.what(*pin).is_some()),
                "no pin of a fitted part says what it is for: name the symbols' pins as the datasheet does, or set roles under `[parts.REF.pins]` in the project file (NET-7)",
            )
        }
    };
    if known {
        Availability::Available
    } else {
        Availability::Missing { why: why.into() }
    }
}

/// The prefixes of the settings several checks share, each a table of the project file (`[drawing]`, `[grounds]`, `[i2c]`,
/// `[libraries]`)
const SHARED: &[&str] = &["drawing.", "grounds.", "i2c.", "libraries."];

/// The prefix of a setting shared by several checks (`drawing.`), `None` for one check's own setting
pub fn shared_prefix(name: &str) -> Option<&'static str> {
    SHARED.iter().copied().find(|p| name.starts_with(p))
}

/// Whether a setting is shared by several checks rather than one check's own
fn shared(name: &str) -> bool {
    shared_prefix(name).is_some()
}

/// The key of a threshold in [`Config::params`]
fn param_key(meta: &CheckMeta, name: &str) -> String {
    if shared(name) {
        name.to_string()
    } else {
        format!("{}.{name}", meta.id)
    }
}

/// What a run looks at: the design, one of its boards, a variant; analyses are built lazily and shared
pub struct Ctx<'a> {
    pub design: &'a Design,
    pub board_id: BoardId,
    /// The variant checked; `None` for the base design
    pub variant: Option<VariantId>,
    config: &'a Config,
    parts: Option<&'a PartsLock>,
    libraries: Option<&'a dyn Libraries>,
    footprint_models: OnceLock<Vec<FootprintModels>>,
    classes: OnceLock<PartClasses>,
    values: OnceLock<Values>,
    power: OnceLock<Power>,
    feeds: OnceLock<Feeds>,
    part_data: OnceLock<BoardParts>,
    mcu_pins: OnceLock<McuPins>,
    pins: OnceLock<Pins>,
    power_tree: OnceLock<PowerTree>,
    conduction: OnceLock<Conduction>,
    power_states: OnceLock<PowerStates>,
    passive_roles: OnceLock<PassiveRoles>,
    passive_tech: OnceLock<PassiveTech>,
    i2c: OnceLock<I2cBuses>,
    interfaces: OnceLock<Interfaces>,
    drawing: OnceLock<Drawing>,
    scenes: OnceLock<Vec<Scene<'a>>>,
    arranged: OnceLock<Vec<crate::draw::arrange::SheetPlan>>,
    /// What checks noted about the run, apart from findings; checks run in parallel, so behind a lock
    check_notes: Mutex<Vec<String>>,
}

impl<'a> Ctx<'a> {
    pub fn new(
        design: &'a Design,
        board_id: BoardId,
        variant: Option<VariantId>,
        config: &'a Config,
    ) -> Ctx<'a> {
        Ctx {
            design,
            board_id,
            variant,
            config,
            parts: None,
            libraries: None,
            footprint_models: OnceLock::new(),
            classes: OnceLock::new(),
            values: OnceLock::new(),
            power: OnceLock::new(),
            feeds: OnceLock::new(),
            part_data: OnceLock::new(),
            mcu_pins: OnceLock::new(),
            pins: OnceLock::new(),
            power_tree: OnceLock::new(),
            conduction: OnceLock::new(),
            power_states: OnceLock::new(),
            passive_roles: OnceLock::new(),
            passive_tech: OnceLock::new(),
            i2c: OnceLock::new(),
            interfaces: OnceLock::new(),
            drawing: OnceLock::new(),
            scenes: OnceLock::new(),
            arranged: OnceLock::new(),
            check_notes: Mutex::new(Vec::new()),
        }
    }

    /// The run's settings: the project file over the defaults
    pub fn config(&self) -> &'a Config {
        self.config
    }

    /// The units messages write positions and lengths in (CFG-10)
    pub fn units(&self) -> Units {
        self.config.units.unwrap_or_default()
    }

    /// The context with the project's parts snapshot (Need::PartsLock)
    pub fn with_parts(mut self, parts: Option<&'a PartsLock>) -> Ctx<'a> {
        self.parts = parts;
        self
    }

    /// The context with the libraries behind the board (Need::Libraries)
    pub fn with_libraries(mut self, libraries: Option<&'a dyn Libraries>) -> Ctx<'a> {
        self.libraries = libraries;
        self
    }

    /// The libraries behind the board (Need::Libraries)
    pub fn libraries(&self) -> Option<&'a dyn Libraries> {
        self.libraries
    }

    /// The 3D models of each footprint of the board: in the layout's order, empty without the libraries or a layout.
    /// The engine reads them before it runs a check that declares both needs (Need::Libraries, Need::Layout)
    pub fn footprint_models(&self) -> &[FootprintModels] {
        self.footprint_models
            .get_or_init(|| match (self.libraries, &self.board().layout) {
                (Some(libraries), Some(layout)) => libraries.models(layout),
                _ => Vec::new(),
            })
    }

    /// A context of another board of the design, with the same project settings and parts snapshot: what a check of
    /// the links between boards reads the far board through (CONN-13). The base design, no variant.
    pub(crate) fn on_board(&self, board_id: BoardId) -> Ctx<'a> {
        Ctx::new(self.design, board_id, None, self.config).with_parts(self.parts)
    }

    /// The parts snapshot beside the project (Need::PartsLock)
    pub fn parts(&self) -> Option<&'a PartsLock> {
        self.parts
    }

    pub fn board(&self) -> &'a Board {
        self.design.board(self.board_id)
    }

    /// The board as the variant checked mounts it (Need::Variant)
    pub fn view(&self) -> View<'a> {
        self.board().view(self.variant)
    }

    /// What the board has of `need`
    pub fn availability(&self, need: Need) -> Availability {
        Availability::of(need, self)
    }

    /// Part classes (Need::PartClasses)
    pub fn classes(&self) -> &PartClasses {
        self.classes.get_or_init(|| {
            let mut classes = PartClasses::with(self.board(), &[self.part_data()]);
            // Both ends of a link on this board: the boards of a system flattened into one (NET-13)
            for l in &self.design.links {
                if l.a.0 == self.board_id && l.b.0 == self.board_id {
                    for (_, part) in [l.a, l.b] {
                        classes.0[part.index()] = erc_model::Fact::new(
                            erc_model::PartClass::Mated,
                            Provenance::Derived {
                                rule: "a connector linked to another board's (NET-13)".into(),
                            },
                        );
                    }
                }
            }
            classes
        })
    }

    /// Every part's Value field read in its class's unit, in the variant checked (Need::Values)
    pub fn values(&self) -> &Values {
        self.values
            .get_or_init(|| Values::of(self.view(), self.classes()))
    }

    /// Rails, grounds, ground groups and switching nodes in the variant checked (Need::Rails,
    /// Need::RailVoltages)
    pub fn power(&self) -> &Power {
        self.power.get_or_init(|| {
            let project = ProjectNets {
                config: self.config,
            };
            Power::with(
                self.view(),
                self.classes(),
                self.values(),
                PowerOptions::default(),
                &[&project],
            )
        })
    }

    /// The source pins of each net and the parts that carry power between nets, in the variant checked
    /// (Need::Rails)
    pub fn feeds(&self) -> &Feeds {
        self.feeds
            .get_or_init(|| Feeds::of(self.view(), self.classes(), self.values(), self.power()))
    }

    /// The part database's entries for the parts of the board (CFG-5)
    pub fn part_data(&self) -> &BoardParts {
        self.part_data
            .get_or_init(|| BoardParts::of(self.view(), &self.config.part_files))
    }

    /// What the vendor's data says the pins of the board's MCUs can do (NET-12)
    pub fn mcu_pins(&self) -> &McuPins {
        self.mcu_pins
            .get_or_init(|| erc_parts::db::mcu_pins(self.view()))
    }

    /// What each pin of the fitted parts is for and what it stands (NET-7)
    pub fn pins(&self) -> &Pins {
        self.pins.get_or_init(|| {
            Pins::of(
                self.view(),
                self.classes(),
                self.power(),
                &self.part_data().entries,
                self.mcu_pins(),
            )
        })
    }

    /// Converters with their enables, rail voltages with their sources, and the parts each rail feeds (NET-5)
    pub fn power_tree(&self) -> &PowerTree {
        self.power_tree.get_or_init(|| {
            PowerTree::of(
                self.view(),
                self.classes(),
                self.values(),
                self.power(),
                self.feeds(),
                self.pins(),
                &self.part_data().entries,
            )
        })
    }

    /// Which nets conduct to which through which parts (NET-10)
    pub fn conduction(&self) -> &Conduction {
        self.conduction.get_or_init(|| {
            Conduction::of(
                self.view(),
                self.classes(),
                self.values(),
                self.power(),
                self.pins(),
            )
        })
    }

    /// Which rails can be off while others are on, and why (Need::PowerStates)
    pub fn power_states(&self) -> &PowerStates {
        self.power_states.get_or_init(|| {
            let mut states = PowerStates::of(
                self.view(),
                self.classes(),
                self.power(),
                self.feeds(),
                self.pins(),
                self.power_tree(),
                self.conduction(),
            );
            let board = self.board();
            let given = power_states::given(self.config(), board);
            states.give(given, self.power_tree(), board);
            states
        })
    }

    /// What each resistor, capacitor, inductor and ferrite bead is for (Need::PassiveRoles)
    pub fn passive_roles(&self) -> &PassiveRoles {
        self.passive_roles.get_or_init(|| {
            PassiveRoles::of(Circuit {
                view: self.view(),
                classes: self.classes(),
                values: self.values(),
                power: self.power(),
                feeds: self.feeds(),
                pins: self.pins(),
                tree: self.power_tree(),
                conduction: self.conduction(),
                data: &self.part_data().entries,
                mcu: self.mcu_pins(),
            })
        })
    }

    /// What each fitted resistor, capacitor, inductor and ferrite bead is made of, and its parameters with their
    /// sources (Need::PassiveTech)
    pub fn passive_tech(&self) -> &PassiveTech {
        self.passive_tech.get_or_init(|| {
            PassiveTech::of(Sources {
                view: self.view(),
                classes: self.classes(),
                values: self.values(),
                part_files: &self.config.part_files,
                lock: self.parts,
            })
        })
    }

    /// The I2C buses of the parts fitted in the variant checked (Need::Graph, Need::PartClasses)
    pub fn i2c(&self) -> &I2cBuses {
        self.i2c
            .get_or_init(|| I2cBuses::on(self.view(), self.classes()))
    }

    /// The interfaces besides I2C of the parts fitted in the variant checked (Need::Graph, Need::PartClasses)
    pub fn interfaces(&self) -> &Interfaces {
        self.interfaces.get_or_init(|| {
            Interfaces::of(InterfaceInputs {
                view: self.view(),
                classes: self.classes(),
                values: self.values(),
                power: self.power(),
                pins: self.pins(),
                mcu: self.mcu_pins(),
                conduction: self.conduction(),
            })
        })
    }

    /// Labels with their scopes, sheet pins, no-connect flags (Need::Drawing)
    pub fn drawing(&self) -> &Drawing {
        self.drawing.get_or_init(|| Drawing::of(self.board()))
    }

    /// Each sheet as drawn, with its item boxes and wire ties (Need::Geometry)
    pub fn scenes(&self) -> &[Scene<'a>] {
        self.scenes.get_or_init(|| Scene::all(self.board()))
    }

    /// Every sheet arranged into blocks, buses and a placement (`TOOL-22`), once per run; what `DRAW-39` and
    /// `DRAW-58` report from
    pub fn arranged(&self) -> &[crate::draw::arrange::SheetPlan] {
        self.arranged
            .get_or_init(|| crate::draw::arrange::checked(self))
    }

    /// The real components of the board, fitted or not
    pub fn components(&self) -> impl Iterator<Item = PartId> + 'a {
        self.view().components()
    }

    /// Whether a part is fitted in the variant checked
    pub fn fitted(&self, part: PartId) -> bool {
        self.view().fitted(part)
    }

    /// The files a path setting names with their text, in the order given: `None` when it is unset, the first path
    /// not read when one is missing
    pub fn path_files(&self, key: &str) -> Option<Result<Vec<(&str, &str)>, &str>> {
        let paths = self.config.paths.get(key)?;
        Some(
            paths
                .iter()
                .map(|p| match self.config.files.get(p) {
                    Some(text) => Ok((p.as_str(), text.as_str())),
                    None => Err(p.as_str()),
                })
                .collect(),
        )
    }

    /// The colour themes given to the run (Need::ColourTheme)
    pub fn themes(&self) -> &[Theme] {
        &self.config.themes
    }

    /// A threshold: the project's value, else the check's default
    pub fn param(&self, meta: &CheckMeta, name: &str) -> f64 {
        let default = meta
            .param(name)
            .unwrap_or_else(|| panic!("{} declares no param {name}", meta.id))
            .default;
        self.config
            .params
            .get(&param_key(meta, name))
            .copied()
            .unwrap_or(default)
    }

    /// A colour setting: the project's colour, `None` when it is unset
    ///
    /// # Panics
    ///
    /// When the check declares no colour setting `name`.
    pub fn colour(&self, meta: &CheckMeta, name: &str) -> Option<Colour> {
        let p = meta
            .param(name)
            .unwrap_or_else(|| panic!("{} declares no param {name}", meta.id));
        assert!(p.unit == COLOUR, "{} param {name} is no colour", meta.id);
        self.config.colour(&param_key(meta, name))
    }

    /// A word setting: the word it is set to, or its default
    ///
    /// # Panics
    ///
    /// When the check declares no word setting `name`.
    pub fn choice(&self, meta: &CheckMeta, name: &str) -> &'static str {
        let p = meta
            .param(name)
            .unwrap_or_else(|| panic!("{} declares no param {name}", meta.id));
        assert!(
            !p.choices.is_empty(),
            "{} param {name} is a number",
            meta.id
        );
        // `Config::set` holds a word setting to an index of its words; a default off the list is the declaration's bug
        let i = self.param(meta, name) as usize;
        p.choices
            .get(i)
            .copied()
            .unwrap_or_else(|| panic!("{} param {name}: index {i} past its words", meta.id))
    }

    /// Where a threshold came from, for a finding's facts
    pub fn param_source(&self, meta: &CheckMeta, name: &str) -> Provenance {
        if self.config.params.contains_key(&param_key(meta, name)) {
            Provenance::ProjectFile {
                file: self.config.file.clone().unwrap_or_default(),
                key: if shared(name) {
                    name.to_string()
                } else {
                    format!("checks.{}.{name}", meta.id)
                },
            }
        } else {
            Provenance::Derived {
                rule: format!("{} default", meta.id),
            }
        }
    }

    /// The severity of a check's findings: the project's override, else the catalogue's
    pub fn severity(&self, meta: &CheckMeta) -> Severity {
        self.config
            .severity
            .get(meta.id)
            .copied()
            .unwrap_or(meta.severity)
    }

    /// The severity of one finding: the project's override, else `chosen` (a finding the check rates differently),
    /// else the catalogue's
    pub fn severity_or(&self, meta: &CheckMeta, chosen: Option<Severity>) -> Severity {
        self.config
            .severity
            .get(meta.id)
            .copied()
            .or(chosen)
            .unwrap_or(meta.severity)
    }

    /// The derating factors of the project, defaults where it sets none
    pub fn derating(&self) -> &Derating {
        &self.config.derating
    }

    /// What the project states about a net of this board, by its name
    pub fn project_net(&self, net: erc_model::NetId) -> Option<&NetFacts> {
        let name = &self.board().net(net).name;
        self.config.nets.get(erc_model::system::primary_name(name))
    }

    /// Starts a finding of the check `meta` on this board
    pub fn finding(&self, meta: &'static CheckMeta) -> FindingBuilder<'_, 'a> {
        FindingBuilder::new(self, meta)
    }

    /// Notes of the analyses built during the run (what they could not place), then what checks noted
    pub fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if let Some(i2c) = self.i2c.get() {
            notes.extend(i2c.notes.iter().cloned());
        }
        let checks = self
            .check_notes
            .lock()
            .expect("no check panics while noting");
        notes.extend(checks.iter().cloned());
        notes
    }

    /// Notes something about the run that is no finding, such as where a check took its settings from; the same
    /// note twice is kept once
    pub fn note(&self, message: String) {
        let mut notes = self
            .check_notes
            .lock()
            .expect("no check panics while noting");
        if !notes.contains(&message) {
            notes.push(message);
        }
    }
}
