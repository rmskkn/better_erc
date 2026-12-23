//! The changes as rows to draw: one for each net, part and BOM line that is not the same in both revisions, with the
//! item of the open design it is about.

use super::panel::CompareFilter;
use better_erc::diff::revision::{BomChange, DesignDiff, FieldChange, PartChange, PartChangeKind};
use better_erc::model::netcmp::{NetDiff, PinSet};
use better_erc::model::{Board, BoardId, NetId, PartId, Subject, natural_cmp};
use better_erc::workspace::query::{Named, NetRow};
use better_erc::workspace::{ItemRef, Selection, Snapshot};
use std::collections::{BTreeMap, HashMap};

/// What changed from an older revision to the open design
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// The nets, then the parts, then the BOM lines, each by name in natural order
    pub rows: Vec<Row>,
    /// The nets with the same pins and the same name in both
    pub same_nets: usize,
}

/// A net, part or BOM line that is not the same in both
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: CompareFilter,
    /// Its name in the open design; in the older revision when the open design does not have it
    pub name: String,
    /// `None`: the open design does not have it, has several of the name, or it is a BOM line
    pub found: Option<Found>,
    pub change: Change,
    /// What of it changed (`Value`, `1 pin gone`)
    pub what: Vec<String>,
    /// What only the older revision has: pins, parts of a BOM line, values
    pub before: Vec<String>,
    /// What only the open design has
    pub now: Vec<String>,
}

/// A row's item in the open design
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub named: Named,
    /// A net's members on every board, none for a part
    pub members: Vec<ItemRef>,
}

/// How it changed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Added,
    Removed,
    Renamed,
    Changed,
}

impl Change {
    pub(super) fn word(self) -> &'static str {
        match self {
            Change::Added => "added",
            Change::Removed => "removed",
            Change::Renamed => "renamed",
            Change::Changed => "changed",
        }
    }
}

impl Changes {
    pub(super) fn new(diff: &DesignDiff, on: &Selection) -> Changes {
        let open = on.projects.first().and_then(|p| Open::new(&p.snapshot, on));
        let mut rows = nets(&diff.nets, open.as_ref());
        rows.extend(diff.parts.iter().map(|part| part_row(part, open.as_ref())));
        rows.extend(diff.bom.iter().map(bom_row));
        rows.sort_by(|a, b| {
            let place = |row: &Row| CompareFilter::ALL.iter().position(|k| *k == row.kind);
            place(a)
                .cmp(&place(b))
                .then_with(|| natural_cmp(&a.name, &b.name))
        });
        Changes {
            rows,
            same_nets: diff.nets.same,
        }
    }

    /// How many rows are of this kind
    pub(super) fn count(&self, kind: CompareFilter) -> usize {
        self.rows.iter().filter(|row| row.kind == kind).count()
    }

    /// The rows on a page filtered by `kind` that have `text` in them, in order
    pub(super) fn shown(&self, text: &str, kind: Option<CompareFilter>) -> Vec<usize> {
        let text = text.trim().to_lowercase();
        (0..self.rows.len())
            .filter(|i| {
                let row = &self.rows[*i];
                kind.is_none_or(|k| k == row.kind) && row.has(&text)
            })
            .collect()
    }
}

impl Row {
    /// Whether a text of the row holds `text`, which is in lowercase
    fn has(&self, text: &str) -> bool {
        let lists = [&self.what, &self.before, &self.now];
        let texts = lists.into_iter().flatten().map(String::as_str);
        texts
            .chain([self.name.as_str(), self.change.word()])
            .any(|t| t.to_lowercase().contains(text))
    }

    /// Why the open design's item is not there to click; `None` when it is
    pub(super) fn why_not_found(&self) -> Option<&'static str> {
        match (&self.found, self.kind, self.change) {
            (Some(_), ..) => None,
            (None, CompareFilter::Bom, _) => Some("Parts that are ordered as one line of the BOM"),
            (None, _, Change::Removed) => {
                Some("Not to select: the open design does not have it any more")
            }
            (None, ..) => Some("Not to select: several items of the open design have this name"),
        }
    }
}

/// The open design's own board, to find items by the names of a comparison
struct Open<'a> {
    snapshot: &'a Snapshot,
    /// `None` for a name that several items have
    nets: HashMap<&'a str, Option<usize>>,
    parts: HashMap<&'a str, Option<usize>>,
    /// The nets as the views show them, and where each member is in them
    rows: Vec<NetRow>,
    row_of: HashMap<ItemRef, usize>,
    /// The values the parts state
    values: HashMap<ItemRef, String>,
}

/// The place of each name, `None` when it is there more than once
fn places<'a>(names: impl Iterator<Item = &'a str>) -> HashMap<&'a str, Option<usize>> {
    let mut places = HashMap::new();
    for (i, name) in names.enumerate() {
        let place = places.entry(name).or_insert(Some(i));
        if *place != Some(i) {
            *place = None;
        }
    }
    places
}

impl<'a> Open<'a> {
    /// `None` when the design has no board. A comparison looks at the first one, which is the project's own.
    fn new(snapshot: &'a Snapshot, on: &Selection) -> Option<Open<'a>> {
        let board: &Board = snapshot.design.boards.first()?;
        let rows = on.nets();
        let members = rows.iter().enumerate();
        let row_of = members
            .flat_map(|(at, row)| row.members.iter().map(move |m| (m.clone(), at)))
            .collect();
        let parts = on.parts().into_iter();
        Some(Open {
            snapshot,
            nets: places(board.nets.iter().map(|n| n.name.as_str())),
            parts: places(board.parts.iter().map(|p| p.designator.as_str())),
            rows,
            row_of,
            values: parts
                .filter_map(|p| Some((p.part.item, p.value?)))
                .collect(),
        })
    }

    fn net(&self, name: &str) -> Option<Found> {
        let id = NetId::from_index((*self.nets.get(name)?)?);
        let subject = Subject::Net(BoardId::from_index(0), id);
        let item = self.snapshot.item(subject)?;
        let members = match self.row_of.get(&item) {
            Some(at) => self.rows[*at].members.clone(),
            None => vec![item.clone()],
        };
        let name = name.to_owned();
        Some(Found {
            named: Named { item, name },
            members,
        })
    }

    fn part(&self, designator: &str) -> Option<Found> {
        let id = PartId::from_index((*self.parts.get(designator)?)?);
        let subject = Subject::Part(BoardId::from_index(0), id);
        let item = self.snapshot.item(subject)?;
        let name = designator.to_owned();
        Some(Found {
            named: Named { item, name },
            members: Vec::new(),
        })
    }
}

/// `1 pin`, `3 pins`
fn counted(count: usize, noun: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{s}")
}

fn net_row(name: &str, change: Change, open: Option<&Open<'_>>) -> Row {
    Row {
        kind: CompareFilter::Nets,
        name: name.to_owned(),
        found: match change {
            Change::Removed => None,
            _ => open.and_then(|o| o.net(name)),
        },
        change,
        what: Vec::new(),
        before: Vec::new(),
        now: Vec::new(),
    }
}

/// The pins of `of` that `other` does not have, in natural order
fn pins_only(of: &PinSet, other: &PinSet) -> Vec<String> {
    let mut pins: Vec<String> = of.difference(other).cloned().collect();
    pins.sort_by(|a, b| natural_cmp(a, b));
    pins
}

/// One row for each net. The comparison pairs nets by their pins: a net with other pins and the same name is in both
/// of its lists, and a renamed one can have another class as well.
fn nets(diff: &NetDiff, open: Option<&Open<'_>>) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut new: BTreeMap<&str, Vec<&PinSet>> = BTreeMap::new();
    for (name, pins) in &diff.only_b {
        new.entry(name).or_default().push(pins);
    }
    for (name, was) in &diff.only_a {
        let Some(now) = new.get_mut(name.as_str()).and_then(Vec::pop) else {
            rows.push(Row {
                what: vec![counted(was.len(), "pin")],
                before: pins_only(was, &PinSet::new()),
                ..net_row(name, Change::Removed, open)
            });
            continue;
        };
        let (gone, added) = (pins_only(was, now), pins_only(now, was));
        let mut what = Vec::new();
        if !gone.is_empty() {
            what.push(format!("{} gone", counted(gone.len(), "pin")));
        }
        if !added.is_empty() {
            what.push(format!("{} new", counted(added.len(), "pin")));
        }
        rows.push(Row {
            what,
            before: gone,
            now: added,
            ..net_row(name, Change::Changed, open)
        });
    }
    for (name, sets) in new {
        rows.extend(sets.into_iter().map(|pins| Row {
            what: vec![counted(pins.len(), "pin")],
            now: pins_only(pins, &PinSet::new()),
            ..net_row(name, Change::Added, open)
        }));
    }
    let mut classes: HashMap<&str, (&str, &str)> = HashMap::new();
    for (name, was, now) in &diff.classes {
        classes.insert(name, (was, now));
    }
    for (was, now) in &diff.renamed {
        let mut row = Row {
            what: vec!["name".to_owned()],
            before: vec![was.clone()],
            now: vec![now.clone()],
            ..net_row(now, Change::Renamed, open)
        };
        if let Some(class) = classes.remove(was.as_str()) {
            add_class(&mut row, class);
        }
        rows.push(row);
    }
    // What is left kept its name
    for (name, ..) in &diff.classes {
        if let Some(class) = classes.remove(name.as_str()) {
            let mut row = net_row(name, Change::Changed, open);
            add_class(&mut row, class);
            rows.push(row);
        }
    }
    rows
}

fn add_class(row: &mut Row, (was, now): (&str, &str)) {
    row.what.push("net class".to_owned());
    row.before.push(format!("class {was}"));
    row.now.push(format!("class {now}"));
}

fn part_row(part: &PartChange, open: Option<&Open<'_>>) -> Row {
    let (change, fields): (Change, &[FieldChange]) = match &part.kind {
        PartChangeKind::Added => (Change::Added, &[]),
        PartChangeKind::Removed => (Change::Removed, &[]),
        PartChangeKind::Fields(fields) => (Change::Changed, fields.as_slice()),
    };
    let found = match change {
        Change::Removed => None,
        _ => open.and_then(|o| o.part(&part.designator)),
    };
    let mut now: Vec<String> = fields
        .iter()
        .map(|f| field(&f.field, f.now.as_deref()))
        .collect();
    if change == Change::Added
        && let (Some(open), Some(found)) = (open, &found)
    {
        let value = open.values.get(&found.named.item);
        now.extend(value.map(|v| format!("Value: {v}")));
    }
    Row {
        kind: CompareFilter::Parts,
        name: part.designator.clone(),
        found,
        change,
        what: fields.iter().map(|f| f.field.clone()).collect(),
        before: fields
            .iter()
            .map(|f| field(&f.field, f.was.as_deref()))
            .collect(),
        now,
    }
}

/// A field with its text in one of the revisions
fn field(name: &str, text: Option<&str>) -> String {
    match text {
        None => format!("no {name}"),
        Some("") => format!("{name}: empty"),
        Some(text) => format!("{name}: {text}"),
    }
}

fn bom_row(line: &BomChange) -> Row {
    let (was, now) = (line.was.len(), line.now.len());
    let (change, what) = match (was, now) {
        (0, _) => (Change::Added, counted(now, "part")),
        (_, 0) => (Change::Removed, counted(was, "part")),
        _ => (Change::Changed, format!("{was} → {}", counted(now, "part"))),
    };
    Row {
        kind: CompareFilter::Bom,
        name: line.line.clone(),
        found: None,
        change,
        what: vec![what],
        before: more_in(&line.was, &line.now),
        now: more_in(&line.now, &line.was),
    }
}

/// The designators `of` has more often than `other`: one can be there several times before annotation (`R?`)
fn more_in(of: &[String], other: &[String]) -> Vec<String> {
    let mut left: HashMap<&str, usize> = HashMap::new();
    for designator in other {
        *left.entry(designator).or_default() += 1;
    }
    let is_more = |designator: &&String| match left.get_mut(designator.as_str()) {
        Some(count) if *count > 0 => {
            *count -= 1;
            false
        }
        _ => true,
    };
    of.iter().filter(is_more).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins(names: &[&str]) -> PinSet {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    fn texts(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
        let mut named = rows.iter().filter(|r| r.name == name);
        let row = named.next().expect("a row of the name");
        assert!(named.next().is_none(), "{name} has one row");
        row
    }

    #[test]
    fn a_net_has_one_row() {
        let diff = NetDiff {
            only_a: vec![
                ("SDA".to_owned(), pins(&["R1.2", "U1.10", "U1.9"])),
                ("OLD".to_owned(), pins(&["R9.1"])),
            ],
            only_b: vec![
                ("NEW".to_owned(), pins(&["R1.2"])),
                ("SDA".to_owned(), pins(&["U1.9", "U2.1"])),
            ],
            renamed: vec![("A".to_owned(), "B".to_owned())],
            same: 4,
            classes: vec![
                ("A".to_owned(), "Default".to_owned(), "Power".to_owned()),
                ("C".to_owned(), "Power".to_owned(), "Default".to_owned()),
            ],
        };
        let rows = nets(&diff, None);
        assert_eq!(rows.len(), 5);

        let sda = row(&rows, "SDA");
        assert_eq!(sda.change, Change::Changed);
        assert_eq!(sda.what, ["2 pins gone", "1 pin new"]);
        assert_eq!(sda.before, ["R1.2", "U1.10"]);
        assert_eq!(sda.now, ["U2.1"]);

        assert_eq!(row(&rows, "OLD").change, Change::Removed);
        assert_eq!(row(&rows, "NEW").change, Change::Added);

        let renamed = row(&rows, "B");
        assert_eq!(renamed.change, Change::Renamed);
        assert_eq!(renamed.before, ["A", "class Default"]);
        assert_eq!(renamed.now, ["B", "class Power"]);

        let class = row(&rows, "C");
        assert_eq!(class.change, Change::Changed);
        assert_eq!(class.now, ["class Default"]);
    }

    #[test]
    fn a_field_that_is_not_there_is_not_an_empty_one() {
        let change = PartChange {
            designator: "R1".to_owned(),
            kind: PartChangeKind::Fields(vec![FieldChange {
                field: "MPN".to_owned(),
                was: None,
                now: Some(String::new()),
            }]),
        };
        let row = part_row(&change, None);
        assert_eq!(row.before, ["no MPN"]);
        assert_eq!(row.now, ["MPN: empty"]);
    }

    #[test]
    fn a_bom_line_lists_the_parts_that_differ() {
        let line = |was: &[&str], now: &[&str]| {
            bom_row(&BomChange {
                line: "10k".to_owned(),
                was: texts(was),
                now: texts(now),
            })
        };
        let fewer = line(&["R1", "R2", "R?", "R?"], &["R1", "R?", "R5"]);
        assert_eq!(fewer.change, Change::Changed);
        assert_eq!(fewer.what, ["4 → 3 parts"]);
        assert_eq!(fewer.before, ["R2", "R?"]);
        assert_eq!(fewer.now, ["R5"]);
        assert_eq!(line(&[], &["R1"]).change, Change::Added);
        assert_eq!(line(&["R1"], &[]).what, ["1 part"]);
    }

    #[test]
    fn a_name_that_is_there_twice_has_no_place() {
        let places = places(["R1", "R?", "R?", "R?"].into_iter());
        assert_eq!(places["R1"], Some(0));
        assert_eq!(places["R?"], None);
    }
}
