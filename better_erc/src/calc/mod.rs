//! What the circuits of a design do, in figures with tolerances and sources: the calculations of [`erc_calc`] on an
//! opened design, the library side of `berc calc`, and what the workspace's query shares with it
//! ([`Selection::calculate`](crate::workspace::Selection::calculate)).
//!
//! Linked boards are one circuit, and a voltage is that of the power state asked for. No check runs.

mod markdown;
mod text;

pub use erc_calc::{
    Axis, Calculation, Cell, Choice, Column, Curve, Entry, Figure, Given, Input, InputError,
    InputKind, InputSpec, Item, Line, Mark, ProjectFacts, Scale, Spread, Table, Unit, Value,
    calculation, calculations,
};
pub use markdown::markdown_list;
pub use text::render_list;

use crate::workspace::{Circuit, circuits_of};
use erc_calc::{Answer, FindError, Gaps, Names};
use erc_checks::project_file::nets::toml_key;
use erc_checks::{CheckError, Config, Ctx, Project};
use erc_model::system::primary_name;
use erc_model::{Fact, NetId, Provenance};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

/// The version of the JSON shape; a reader tolerates fields it does not know
pub const SCHEMA_VERSION: u32 = 1;

const FILTERED: &str = "None of its circuits has the part or net asked for.";

/// What `berc calc` runs and what it leaves out
#[derive(Clone, Debug, Default)]
pub struct CalcOptions {
    /// The variant whose fitted parts count; `None`: the design without a variant
    pub variant: Option<String>,
    /// The calculations by name; empty: all of them
    pub only: Vec<String>,
    /// Only circuits with this part
    pub part: Option<String>,
    /// Only circuits with this net
    pub net: Option<String>,
    /// The power state by name; `None`: everything on
    pub state: Option<String>,
    /// The inputs of the one calculation in [`CalcOptions::only`]
    pub given: Given,
}

/// One calculation with what it found
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section<S> {
    /// The calculation's name: `divider`
    pub name: String,
    pub title: String,
    pub summary: String,
    /// Those with a known figure first
    pub entries: Vec<Placed<S>>,
    /// What the entries without a known figure lack most often, a line; `None` without such entries
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// What holds for all entries, or why there are none
    pub notes: Vec<String>,
    /// An input that a person gave and that does not read; there are no entries then
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl<S> Section<S> {
    /// The entries with a known figure, and those without one, which a list folds into one group
    pub fn split(&self) -> (&[Placed<S>], &[Placed<S>]) {
        let known = self.entries.partition_point(|placed| placed.has_known);
        self.entries.split_at(known)
    }
}

/// What a report does with the entries without a known figure
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unknowns {
    /// One group for each calculation, with their count and what they lack most often
    #[default]
    Folded,
    Shown,
}

/// The line for a group of entries without a known figure: `12 entries without a known figure`
pub fn unknowns_title(count: usize) -> String {
    match count {
        1 => "1 entry without a known figure".to_owned(),
        _ => format!("{count} entries without a known figure"),
    }
}

/// An entry and the board it is on
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed<S> {
    /// The board or project, when several are looked at
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    /// See [`Entry::has_known`]
    pub has_known: bool,
    #[serde(flatten)]
    pub entry: Entry<S>,
}

/// A part or net as the report names it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum ItemName {
    Part(String),
    Net(String),
}

impl fmt::Display for ItemName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ItemName::Part(name) | ItemName::Net(name) => f.write_str(name),
        }
    }
}

/// What `berc calc` shows
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalcReport {
    pub schema_version: u32,
    /// The design's main file
    pub design: String,
    /// The power state the figures hold in; `None` when no state is known
    pub state: Option<String>,
    pub sections: Vec<Section<ItemName>>,
}

/// Why the calculations did not run
#[derive(Debug)]
pub enum CalcError {
    /// The design did not open
    Check(CheckError),
    /// The design has no variant, power state or calculation of that name
    Unknown {
        what: &'static str,
        name: String,
        known: Vec<String>,
    },
    /// No part or net, or several, by the name to filter by
    Find(FindError),
    Input(InputError),
    /// Inputs were given without exactly one calculation to take them
    InputsNeedOne,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::Check(e) => write!(f, "{e}"),
            CalcError::Unknown { what, name, known } if known.is_empty() => {
                write!(f, "no {what} {name}: the design has none")
            }
            CalcError::Unknown { what, name, known } => {
                write!(f, "no {what} `{name}`; known: {}", known.join(", "))
            }
            CalcError::Find(e) => write!(f, "{e}"),
            CalcError::Input(e) => write!(f, "{e}"),
            CalcError::InputsNeedOne => {
                f.write_str("an input belongs to one calculation: name it, and only it")
            }
        }
    }
}

impl std::error::Error for CalcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CalcError::Check(e) => Some(e),
            CalcError::Find(e) => Some(e),
            CalcError::Input(e) => Some(e),
            CalcError::Unknown { .. } | CalcError::InputsNeedOne => None,
        }
    }
}

/// Whether an entry with these subjects shows
type Keep<'a> = Box<dyn Fn(&[Item]) -> bool + 'a>;

/// A circuit to calculate on, with what its caller makes of the entries
pub(crate) struct Place<'a, S> {
    pub(crate) cx: erc_calc::Circuit<'a>,
    /// See [`Placed::on`]
    pub(crate) on: Option<String>,
    /// Whether an entry with these subjects shows
    pub(crate) keep: Keep<'a>,
    /// The caller's form of a part or net
    pub(crate) name: Box<dyn Fn(Item) -> S + 'a>,
}

/// Runs one calculation on several circuits. An input that names a net of one circuit does not read on the others,
/// so it is an error only when it reads on none.
pub(crate) fn section<S>(
    calc: &Calculation,
    given: &Given,
    places: &[Place<S>],
) -> Result<Section<S>, InputError> {
    let mut out = Section {
        name: calc.name.to_owned(),
        title: calc.title.to_owned(),
        summary: calc.summary.to_owned(),
        entries: Vec::new(),
        missing: None,
        notes: Vec::new(),
        error: None,
    };
    let mut gaps = Gaps::default();
    let (mut has_run, mut is_filtered, mut failed) = (false, false, None);
    for place in places {
        let Answer { entries, notes } = match calc.run(&place.cx, given) {
            Ok(answer) => answer,
            Err(error) => {
                failed.get_or_insert(error);
                continue;
            }
        };
        has_run = true;
        let found = entries.len();
        let kept = entries.into_iter().filter(|e| (place.keep)(&e.subjects));
        let before = out.entries.len();
        let mut names = None;
        out.entries.extend(kept.map(|entry| {
            let has_known = entry.has_known();
            if !has_known {
                gaps.add(names.get_or_insert_with(|| Names::of(&place.cx)), &entry);
            }
            Placed {
                on: place.on.clone(),
                has_known,
                entry: entry.map(&place.name),
            }
        }));
        is_filtered |= out.entries.len() - before < found;
        for note in notes {
            if !out.notes.contains(&note) {
                out.notes.push(note);
            }
        }
    }
    match failed {
        Some(error) if !has_run => return Err(error),
        _ => {}
    }
    if out.entries.is_empty() && is_filtered {
        out.notes = vec![FILTERED.to_owned()];
    }
    out.entries.sort_by_key(|placed| !placed.has_known);
    out.missing = gaps.line();
    Ok(out)
}

/// What the project file states for the calculations, for the nets of the context's board
pub(crate) fn project_facts(cx: &Ctx) -> ProjectFacts {
    let config = cx.config();
    let source = |key: String| Provenance::ProjectFile {
        file: config.file.clone().unwrap_or_default(),
        key,
    };
    let intent = &config.intent;
    let nets = cx.board().nets.iter().enumerate();
    let currents = nets.filter_map(|(i, net)| {
        let name = primary_name(&net.name);
        let amps = config.nets.get(name)?.current?;
        let key = format!("nets.{}.current", toml_key(name));
        Some((NetId::from_index(i), Fact::new(amps, source(key))))
    });
    ProjectFacts {
        ambient: intent
            .ambient
            .map(|range| Fact::new(range, source("intent.ambient".to_owned()))),
        life_years: intent
            .life_years
            .map(|years| Fact::new(years, source("intent.life_years".to_owned()))),
        currents: currents.collect(),
    }
}

/// The calculations asked for, each once and in the order of the list
fn chosen(only: &[String]) -> Result<Vec<&'static Calculation>, CalcError> {
    if let Some(name) = only.iter().find(|n| calculation(n).is_none()) {
        return Err(CalcError::Unknown {
            what: "calculation",
            name: name.clone(),
            known: calculations().iter().map(|c| c.name.to_owned()).collect(),
        });
    }
    let all = calculations().iter().copied();
    let is_asked = |c: &&Calculation| only.is_empty() || only.iter().any(|n| n == c.name);
    Ok(all.filter(is_asked).collect())
}

/// The item a filter names on each circuit; an error when it is on none, or stands for several on one
fn filter<'c, I: Into<Item>>(
    circuits: &'c [Circuit],
    text: Option<&str>,
    find: impl Fn(&erc_calc::Circuit<'c>, &str) -> Result<I, FindError>,
) -> Result<Vec<Option<Item>>, CalcError> {
    let Some(text) = text else {
        return Ok(vec![None; circuits.len()]);
    };
    let (mut found, mut missing) = (Vec::new(), None);
    for circuit in circuits {
        match find(&circuit.calc(None), text) {
            Ok(item) => found.push(Some(item.into())),
            Err(error @ FindError::Several { .. }) => return Err(CalcError::Find(error)),
            Err(error) => {
                missing.get_or_insert(error);
                found.push(None);
            }
        }
    }
    match missing {
        Some(error) if found.iter().all(Option::is_none) => Err(CalcError::Find(error)),
        _ => Ok(found),
    }
}

/// Opens the design at `path` and runs the calculations on it
///
/// # Errors
///
/// The design does not open, or a name or an input of the options does not fit it.
pub fn run(path: &Path, opts: &CalcOptions) -> Result<CalcReport, CalcError> {
    let calcs = chosen(&opts.only)?;
    if !opts.given.is_empty() && calcs.len() != 1 {
        return Err(CalcError::InputsNeedOne);
    }
    let project = Project::open(path).map_err(CalcError::Check)?;
    let config = settings(&project)?;
    if let Some(name) = &opts.variant
        && !project.variants().contains(name)
    {
        return Err(CalcError::Unknown {
            what: "variant",
            name: name.clone(),
            known: project.variants(),
        });
    }
    let circuits = circuits_of(&project, opts.variant.as_deref(), &config);
    let state = opts.state.as_deref();
    let known = state_names(&circuits);
    if let Some(name) = state
        && !known.iter().any(|k| k == name)
    {
        return Err(CalcError::Unknown {
            what: "power state",
            name: name.to_owned(),
            known,
        });
    }
    let parts = filter(&circuits, opts.part.as_deref(), |cx, text| {
        cx.find_part(text)
    })?;
    let nets = filter(&circuits, opts.net.as_deref(), |cx, text| cx.find_net(text))?;
    let (by_part, by_net) = (opts.part.is_some(), opts.net.is_some());
    let places: Vec<Place<ItemName>> = circuits
        .iter()
        .zip(parts.into_iter().zip(nets))
        .map(|(circuit, (part, net))| {
            let cx = circuit.calc(state);
            let has = |items: &[Item], item: Option<Item>| item.is_some_and(|i| items.contains(&i));
            Place {
                cx,
                on: (circuits.len() > 1).then(|| circuit.on().name.clone()),
                keep: Box::new(move |items| {
                    (!by_part || has(items, part)) && (!by_net || has(items, net))
                }),
                name: Box::new(move |item| match item {
                    Item::Part(part) => ItemName::Part(cx.part_name(part).to_owned()),
                    Item::Net(net) => ItemName::Net(cx.net_name(net).to_owned()),
                }),
            }
        })
        .collect();
    let sections = calcs.iter().map(|c| section(c, &opts.given, &places));
    Ok(CalcReport {
        schema_version: SCHEMA_VERSION,
        design: project.main.clone(),
        state: opts.state.clone().or_else(|| known.first().cloned()),
        sections: sections
            .collect::<Result<_, _>>()
            .map_err(CalcError::Input)?,
    })
}

/// The settings of the project file with the files they name
fn settings(project: &Project) -> Result<Config, CalcError> {
    let mut config = project.config(&Config::default());
    config
        .read_paths(&project.dir)
        .map_err(|message| CalcError::Check(CheckError::Setting(message)))?;
    Ok(config)
}

/// The names of the power states of an opened design, everything on first
///
/// # Errors
///
/// A file that the project file names does not read.
pub fn power_states(project: &Project) -> Result<Vec<String>, CalcError> {
    let config = settings(project)?;
    Ok(state_names(&circuits_of(project, None, &config)))
}

fn state_names(circuits: &[Circuit]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for state in circuits.iter().flat_map(Circuit::states) {
        if !names.contains(&state.name) {
            names.push(state.name.clone());
        }
    }
    names
}
