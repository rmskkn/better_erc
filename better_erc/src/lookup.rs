//! Where a signal goes: one net or one part of a design as a person asks about it, the library side of `berc net`
//! and `berc part` (`TOOL-26`).
//!
//! A net is found by its full name, a label drawn on any sheet, the last part of its name, or `REF.PIN`; case and
//! then a part of the name are tried when nothing matches exactly, and several matches are an error that lists
//! them. Its report ([`NetReport`]) gives its names per sheet, every pin with its part's class, the
//! two-pin passives it reaches to a set depth as a tree, the pulls, series parts, capacitors and dividers as the
//! analyses see them, the rails of the ICs on it and behind its series parts, and, when asked, the findings of the
//! checks that name it. A part's report ([`PartReport`]) gives its fields and each pin with its net and the net's
//! other ends.
//!
//! Nothing here reads KiCad itself: the design is opened as `berc check` opens it, and every role comes from
//! [`erc_analysis`]. The checks run only for [`LookupOptions::findings`].

mod art;
mod net;
mod part;
mod resolve;
mod text;

pub use net::{Branch, BranchRole, Divider, FarNet, NetName, NetReport, OnSheet, PartRails, net};
pub use part::{PartPin, PartReport, part};
pub use resolve::Target;

use erc_checks::{CheckError, CheckOptions, Config, Ctx, Finding, Project, RunOptions};
use erc_model::{Board, BoardId, Design, PartClass, PartId, PinId, natural_cmp};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

/// The version of the JSON shape; a reader tolerates fields it does not know
pub const SCHEMA_VERSION: u32 = 1;

/// The tree depth of [`LookupOptions::default`]: the passives on the net and the nets just behind them
pub const DEPTH_DEFAULT: usize = 1;

/// What a lookup reads and how far it goes
#[derive(Clone, Debug)]
pub struct LookupOptions {
    /// The variant whose fitted parts count; `None`: the design without a variant
    pub variant: Option<String>,
    /// How many two-pin passives deep the tree of a net goes; 0: no tree
    pub depth: usize,
    /// Run the checks and add the findings that name the net or the part
    pub findings: bool,
}

impl Default for LookupOptions {
    fn default() -> LookupOptions {
        LookupOptions {
            variant: None,
            depth: DEPTH_DEFAULT,
            findings: false,
        }
    }
}

/// Why a lookup failed
#[derive(Debug)]
pub enum LookupError {
    /// The design did not open, or the checks did not run
    Check(CheckError),
    /// No variant of that name
    Variant { name: String, known: Vec<String> },
    /// Nothing matches the name
    NotFound { what: &'static str, query: String },
    /// Several nets or parts match; each candidate with what it is
    Ambiguous {
        query: String,
        candidates: Vec<String>,
    },
    /// The part has no pin of that number or name
    NoPin {
        part: String,
        pin: String,
        pins: Vec<String>,
    },
    /// The pin is on no net
    Unconnected { pin: String },
}

impl fmt::Display for LookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LookupError::Check(e) => write!(f, "{e}"),
            LookupError::Variant { name, known } if known.is_empty() => {
                write!(f, "no variant {name}: the design has none")
            }
            LookupError::Variant { name, known } => {
                write!(f, "no variant {name}; the variants: {}", known.join(", "))
            }
            LookupError::NotFound { what, query } => write!(f, "no {what} matches {query}"),
            LookupError::Ambiguous { query, candidates } => {
                write!(f, "{query} matches {} of them; name one:", candidates.len())?;
                for c in candidates {
                    write!(f, "\n  {c}")?;
                }
                Ok(())
            }
            LookupError::NoPin { part, pin, pins } => {
                write!(f, "{part} has no pin {pin}; its pins: {}", pins.join(", "))
            }
            LookupError::Unconnected { pin } => write!(f, "{pin} is on no net"),
        }
    }
}

impl std::error::Error for LookupError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LookupError::Check(e) => Some(e),
            _ => None,
        }
    }
}

/// Where a part sits among the pins of a net: the order the report groups them in
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// An integrated circuit of any class, or a part whose class is not known
    Ic,
    /// A transistor, switch, relay, crystal, battery and the like
    Other,
    Connector,
    /// A two-terminal passive: resistor, capacitor, inductor, ferrite, diode, fuse, net tie, jumper
    Passive,
    TestPoint,
}

impl Group {
    /// The group of a part class
    pub fn of(class: PartClass) -> Group {
        if class.is_connector() || class == PartClass::Mated {
            Group::Connector
        } else if class == PartClass::TestPoint {
            Group::TestPoint
        } else if is_passive(class) {
            Group::Passive
        } else if class.is_ic() || matches!(class, PartClass::Ic | PartClass::Unknown) {
            Group::Ic
        } else {
            Group::Other
        }
    }

    /// `IC`, `other`, `connector`, `passive`, `test point`
    pub fn name(self) -> &'static str {
        match self {
            Group::Ic => "IC",
            Group::Other => "other",
            Group::Connector => "connector",
            Group::Passive => "passive",
            Group::TestPoint => "test point",
        }
    }
}

/// A class whose two pins a signal passes through: what the tree of a net follows
fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_fuse()
        || class.is_dc_tie()
        || class == PartClass::Inductor
}

/// What a net is to the power analysis
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NetPower {
    Signal,
    /// A rail, with its voltage when its name or the project gives one
    Rail {
        volts: Option<f64>,
    },
    Ground,
}

impl NetPower {
    /// What the net is: a ground, a rail, or a signal; a net the power analysis takes for a rail by its name alone
    /// (`USB_VBUS`) is a signal when the logic output of a part drives it, as a hub's port power enable does
    fn of(cx: &Ctx, net: erc_model::NetId) -> NetPower {
        let power = cx.power();
        if power.is_ground(net) {
            NetPower::Ground
        } else if power.is_rail(net) && !driven_by_logic(cx, net) {
            NetPower::Rail {
                volts: power.volts(net),
            }
        } else {
            NetPower::Signal
        }
    }

    /// A rail or a ground
    pub fn is_power(self) -> bool {
        !matches!(self, NetPower::Signal)
    }
}

impl fmt::Display for NetPower {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetPower::Signal => f.write_str("signal"),
            NetPower::Rail { volts: Some(v) } => write!(f, "rail {}", volts(*v)),
            NetPower::Rail { volts: None } => f.write_str("rail"),
            NetPower::Ground => f.write_str("ground"),
        }
    }
}

/// Whether the net is a rail only by its name (no power symbol, power pin or project entry makes it one) and a
/// logic output (output, bidirectional, tri-state, open collector or emitter) of a part other than a passive drives it
fn driven_by_logic(cx: &Ctx, net: erc_model::NetId) -> bool {
    use erc_analysis::power::PowerSignal;
    use erc_model::EcadPinType as T;
    let by_name = cx.power().rails.get(&net).is_some_and(|r| {
        r.signals
            .iter()
            .all(|s| matches!(s.value, PowerSignal::Name))
    });
    by_name
        && erc_analysis::graph::net_pins(cx.board(), net).any(|pin| {
            let p = cx.board().pin(pin);
            let logic = matches!(
                p.etype.get(),
                Some(
                    T::Output | T::Bidirectional | T::TriState | T::OpenCollector | T::OpenEmitter
                )
            );
            logic && Group::of(cx.classes().get(p.part)) != Group::Passive
        })
}

/// A voltage as the reports show it: `3.3 V`, `4.55 V`
fn volts(v: f64) -> String {
    erc_analysis::value::format_si(v, erc_model::Unit::Volt)
}

/// One pin of a part on a net
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinEnd {
    /// `U301`
    pub reference: String,
    /// The pin number, `55`
    pub pin: String,
    /// The pin's name, `PD2`; empty for an unnamed pin
    pub name: String,
    /// The alternate function chosen on the symbol, `ADC1_IN5`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    /// The electrical type, KiCad's name (`bidirectional`, `power_in`)
    pub etype: Option<String>,
    /// The unit of a part drawn in several units, as KiCad letters it (`A`, `B`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The sheet the pin's unit is drawn on, `/MCU/`
    pub sheet: String,
    /// The part's value as written, `10K`
    pub value: String,
    /// The part class with its kind, `MCU`, `N-channel MOSFET`
    pub class: String,
    pub group: Group,
    /// Not fitted in the variant looked at
    pub dnp: bool,
}

impl PinEnd {
    fn of(cx: &Ctx, pin: PinId) -> PinEnd {
        let b = cx.board();
        let view = cx.view();
        let p = b.pin(pin);
        let part = b.part(p.part);
        let class = cx.classes().get(p.part);
        PinEnd {
            reference: part.designator.clone(),
            pin: p.number.clone(),
            name: p.name.clone(),
            alt: p.alt.clone(),
            etype: p.etype.get().map(|t| t.name().to_owned()),
            unit: unit_letter(b, p.part, p.unit),
            sheet: b.sheet_path(pin_sheet(b, pin)),
            value: view.value_text(p.part).unwrap_or_default().to_owned(),
            class: class.describe(),
            group: Group::of(class),
            dnp: !view.fitted(p.part),
        }
    }

    /// The order of a report: by group, then reference and pin in natural order
    fn order(x: &PinEnd, y: &PinEnd) -> std::cmp::Ordering {
        x.group
            .cmp(&y.group)
            .then_with(|| natural_cmp(&x.reference, &y.reference))
            .then_with(|| natural_cmp(&x.pin, &y.pin))
    }

    /// `U301.55`
    pub fn label(&self) -> String {
        format!("{}.{}", self.reference, self.pin)
    }

    /// The pin's name with the chosen alternate, `PD2` or `PD2 (ADC1_IN5)`
    pub fn function(&self) -> String {
        match &self.alt {
            Some(a) if *a != self.name => format!("{} ({a})", self.name),
            _ => self.name.clone(),
        }
    }

    /// `U2101.12 PRTPWR1/BC_EN1 bidirectional`, the short form of a far end
    pub fn short(&self) -> String {
        let mut s = self.label();
        let f = self.function();
        if !f.is_empty() && f != "~" {
            s = format!("{s} {f}");
        }
        if let Some(t) = &self.etype {
            s = format!("{s} {t}");
        }
        s
    }
}

/// The sheet a pin's unit is drawn on, else its part's sheet
fn pin_sheet(b: &Board, pin: PinId) -> erc_model::SheetId {
    let p = b.pin(pin);
    let part = b.part(p.part);
    part.units
        .iter()
        .find(|u| u.unit == p.unit)
        .map_or(part.sheet, |u| u.sheet)
}

/// The letter of a unit of a part whose symbol has several, `A` for unit 1; `None` for a one-unit symbol
fn unit_letter(b: &Board, part: PartId, unit: u32) -> Option<String> {
    let symbol = b.symbols.get(b.part(part).symbol?.index())?;
    if symbol.units <= 1 {
        return None;
    }
    let letter = u8::try_from(unit)
        .ok()
        .filter(|u| (1..=26).contains(u))
        .map(|u| char::from(b'A' + u - 1));
    Some(letter.map_or_else(|| unit.to_string(), String::from))
}

/// A finding of the checks that names the net or the part, as one line shows it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FindingLine {
    /// `IO-16`
    pub check: String,
    pub severity: String,
    /// The id the report gives it, `k3f` (`#k3f`)
    pub id: String,
    pub message: String,
    /// The waiver's reason, when a waiver of the project file applies
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waived: Option<String>,
}

impl FindingLine {
    fn of(f: &Finding) -> FindingLine {
        let waived = f
            .waiver
            .as_ref()
            .filter(|w| {
                matches!(
                    w.status,
                    erc_checks::project_file::waiver::WaiverStatus::Applied
                )
            })
            .map(|w| w.reason.clone());
        FindingLine {
            check: f.check.clone(),
            severity: f.severity.to_string(),
            id: f.short_id.clone(),
            message: f.message.clone(),
            waived,
        }
    }
}

/// An opened design and the board and variant a lookup reads
struct Opened {
    project: Project,
    config: Config,
}

impl Opened {
    fn open(path: &Path) -> Result<Opened, LookupError> {
        let project = Project::open(path).map_err(LookupError::Check)?;
        let config = project.config(&Config::default());
        Ok(Opened { project, config })
    }

    fn design(&self) -> &Design {
        &self.project.imported.design
    }

    /// The analyses of one board in the variant asked for
    fn ctx(&self, board: BoardId, opts: &LookupOptions) -> Result<Ctx<'_>, LookupError> {
        let b = &self.design().boards[board.index()];
        let variant = match &opts.variant {
            None => None,
            Some(name) => Some(
                b.variant_by_name(name)
                    .ok_or_else(|| LookupError::Variant {
                        name: name.clone(),
                        known: b.variants.iter().map(|v| v.name.clone()).collect(),
                    })?,
            ),
        };
        Ok(Ctx::new(self.design(), board, variant, &self.config))
    }

    /// The findings of a check run whose subjects or related subjects pass `names`; `None` without
    /// [`LookupOptions::findings`]
    fn findings(
        &self,
        opts: &LookupOptions,
        board: &str,
        names: &dyn Fn(&erc_checks::SubjectRef) -> bool,
    ) -> Result<Option<Vec<FindingLine>>, LookupError> {
        if !opts.findings {
            return Ok(None);
        }
        let run = self
            .project
            .check(&CheckOptions {
                run: RunOptions {
                    variant: opts.variant.clone(),
                    ..RunOptions::default()
                },
                ..CheckOptions::default()
            })
            .map_err(LookupError::Check)?;
        Ok(Some(
            run.report
                .findings
                .iter()
                .filter(|f| f.board == board)
                .filter(|f| f.subjects.iter().chain(&f.related).any(names))
                .map(FindingLine::of)
                .collect(),
        ))
    }
}
