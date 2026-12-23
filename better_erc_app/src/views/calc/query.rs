//! What the view asks, and which lines the list has: a head for each calculation, and its entries.

use crate::session::Query;
use better_erc::calc::{Given, Placed, Section};
use better_erc::workspace::query::CalcItem;
use better_erc::workspace::{ItemRef, Selection};
use std::collections::BTreeSet;

/// Asks for every calculation with the inputs a person gave
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct CalcQuery {
    /// By the name of the calculation
    pub given: std::collections::BTreeMap<String, Given>,
}

pub(super) type Sections = Vec<Section<CalcItem>>;
pub(super) type Entry = Placed<CalcItem>;

impl Query for CalcQuery {
    type Answer = Sections;

    fn run(&self, on: &Selection) -> Sections {
        on.calculate(&self.given)
    }
}

/// What the right side shows; found again in the next answer
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Open {
    /// A calculation, by its name
    Calculation(String),
    Entry {
        calculation: String,
        title: String,
        /// Tells entries of one title apart
        about: Vec<ItemRef>,
    },
}

impl Open {
    pub(super) fn entry(section: &Section<CalcItem>, entry: &Entry) -> Open {
        Open::Entry {
            calculation: section.name.clone(),
            title: entry.entry.title.clone(),
            about: members(entry),
        }
    }

    /// Where it is in an answer: the section, and the entry when it is one. An entry that is gone leaves its
    /// calculation.
    pub(super) fn find(&self, sections: &Sections) -> Option<(usize, Option<usize>)> {
        let (Open::Calculation(name)
        | Open::Entry {
            calculation: name, ..
        }) = self;
        let at = sections.iter().position(|s| s.name == *name)?;
        let section = &sections[at];
        let is_open = |e: &Entry| Open::entry(section, e) == *self;
        Some((at, section.entries.iter().position(is_open)))
    }
}

/// Every item an entry is about: what a click on it selects
pub(super) fn members(entry: &Entry) -> Vec<ItemRef> {
    let subjects = entry.entry.subjects.iter();
    subjects.flat_map(|s| s.members.iter().cloned()).collect()
}

/// A line of the list
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    Calculation(usize),
    /// Why a calculation has no entry
    Note(usize),
    Entry(usize, usize),
    /// The group of the entries without a known figure
    Unknowns(usize),
    /// What they lack most often
    Missing(usize),
}

/// What decides which lines show
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Choice {
    pub filter: String,
    /// The calculations whose entries are folded away, by name
    pub folded: BTreeSet<String>,
    /// The calculations that show their entries without a known figure, by name
    pub unknowns: BTreeSet<String>,
}

/// The lines of an answer; under a filter only the entries that have it in their title or an item, folded or not.
/// Those without a known figure are a closed group under the others.
pub(super) fn lines(sections: &Sections, choice: &Choice) -> Vec<Line> {
    let filter = choice.filter.trim().to_lowercase();
    let mut out = Vec::new();
    for (at, section) in sections.iter().enumerate() {
        let has = |text: &str| text.to_lowercase().contains(&filter);
        let entries = section.entries.iter().enumerate();
        let entries = entries.filter(|(_, e)| {
            has(&e.entry.title) || e.entry.subjects.iter().any(|s| has(&s.named.name))
        });
        let entries: Vec<Line> = entries.map(|(i, _)| Line::Entry(at, i)).collect();
        if !filter.is_empty() {
            if !entries.is_empty() {
                out.push(Line::Calculation(at));
                out.extend(entries);
            }
            continue;
        }
        out.push(Line::Calculation(at));
        if section.entries.is_empty() {
            out.push(Line::Note(at));
        } else if !choice.folded.contains(&section.name) {
            let (known, unknown) = entries.split_at(section.split().0.len());
            out.extend(known);
            if unknown.is_empty() {
                continue;
            }
            out.push(Line::Unknowns(at));
            if section.missing.is_some() {
                out.push(Line::Missing(at));
            }
            if choice.unknowns.contains(&section.name) {
                out.extend(unknown);
            }
        }
    }
    out
}
