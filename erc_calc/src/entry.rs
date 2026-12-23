//! What a calculation returns, in a form that `berc calc` and the app draw without knowing the calculation.
//!
//! The parts and nets are [`Item`]s of the circuit's board while a calculation works. Whoever shows an entry turns
//! them into names with [`Entry::map`], hence the parameter `S`. Texts name parts and nets by their names
//! ([`Circuit::part_name`](crate::Circuit::part_name)).

use crate::reading::{Reading, Spread};
use crate::unit::Unit;
use erc_model::{NetId, PartId, Provenance};
use serde::{Deserialize, Serialize};

/// A part or a net of the circuit's board
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Item {
    Part(PartId),
    Net(NetId),
}

impl From<PartId> for Item {
    fn from(part: PartId) -> Item {
        Item::Part(part)
    }
}

impl From<NetId> for Item {
    fn from(net: NetId) -> Item {
        Item::Net(net)
    }
}

/// One circuit that a calculation found, with everything it worked out
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry<S = Item> {
    /// Tells the circuit from the others of its calculation: `/ADC from +12V`
    pub title: String,
    /// The parts and nets it is made of. `--part` and `--net` filter by them.
    pub subjects: Vec<S>,
    /// The most important first
    pub figures: Vec<Figure>,
    pub tables: Vec<Table<S>>,
    pub curves: Vec<Curve>,
    /// What a reader has to know to trust the figures, each a sentence
    pub notes: Vec<String>,
}

impl Entry {
    /// An entry about nothing yet
    pub fn new(title: impl Into<String>) -> Entry {
        Entry {
            title: title.into(),
            subjects: Vec::new(),
            figures: Vec::new(),
            tables: Vec::new(),
            curves: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// Adds subjects, each once
    pub fn about<I: Into<Item>>(mut self, items: impl IntoIterator<Item = I>) -> Entry {
        for item in items.into_iter().map(Into::into) {
            if !self.subjects.contains(&item) {
                self.subjects.push(item);
            }
        }
        self
    }
}

impl<S> Entry<S> {
    /// The entry with its parts and nets given another form, such as names
    pub fn map<T>(self, mut to: impl FnMut(S) -> T) -> Entry<T> {
        Entry {
            subjects: self.subjects.into_iter().map(&mut to).collect(),
            tables: self.tables.into_iter().map(|t| t.map(&mut to)).collect(),
            title: self.title,
            figures: self.figures,
            curves: self.curves,
            notes: self.notes,
        }
    }

    /// Whether it says something: a figure is a number or a range, or no figure is unknown. The rest only says what
    /// data is missing, so whoever lists entries puts it last and folds it away.
    pub fn has_known(&self) -> bool {
        let is_known = |f: &Figure| matches!(f.value, Value::Number { .. } | Value::Range { .. });
        self.figures.iter().any(is_known) || self.figures.iter().all(|f| f.value.reason().is_none())
    }

    /// What data it lacks: the reasons of its tables, which are about one part each, else those of its figures. A
    /// figure over a table only sums up what the table lacks.
    pub fn reasons(&self) -> Vec<&str> {
        let cells = self.tables.iter().flat_map(|t| t.rows.iter().flatten());
        let cells = cells.filter_map(|cell| match cell {
            Cell::Item { .. } => None,
            Cell::Value { value } => value.reason(),
        });
        let cells: Vec<&str> = cells.collect();
        if !cells.is_empty() {
            return cells;
        }
        let figures = self.figures.iter();
        figures.filter_map(|f| f.value.reason()).collect()
    }

    /// The figure called `name`
    pub fn figure(&self, name: &str) -> Option<&Figure> {
        self.figures.iter().find(|f| f.name == name)
    }

    /// The table called `name`
    pub fn table(&self, name: &str) -> Option<&Table<S>> {
        self.tables.iter().find(|t| t.name == name)
    }
}

/// A value of a figure or a table
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Value {
    /// In the base unit. `low` and `high` are the ends by the tolerances, equal to `nominal` without any.
    Number {
        nominal: f64,
        low: f64,
        high: f64,
        unit: Unit,
    },
    /// From one value to another where no single one is meant: the range a shunt measures
    Range { low: f64, high: f64, unit: Unit },
    /// A word: the mode of an op-amp, a level of a truth table
    Text { text: String },
    /// Not known: a sentence with what is missing and what would give it
    Unknown { reason: String },
}

impl Value {
    /// A number with the ends of its tolerance; [`Value::Unknown`] when one of the three is not finite
    pub fn number(spread: Spread, unit: Unit) -> Value {
        let Spread { low, nominal, high } = spread;
        if ![low, nominal, high].iter().all(|v| v.is_finite()) {
            return Value::unknown("The result is no finite number.");
        }
        Value::Number {
            nominal,
            low,
            high,
            unit,
        }
    }

    /// From one value to another, in any order; [`Value::Unknown`] when one is not finite
    pub fn range(a: f64, b: f64, unit: Unit) -> Value {
        if !(a.is_finite() && b.is_finite()) {
            return Value::unknown("An end of the range is no finite number.");
        }
        Value::Range {
            low: a.min(b),
            high: a.max(b),
            unit,
        }
    }

    pub fn text(text: impl Into<String>) -> Value {
        Value::Text { text: text.into() }
    }

    /// Not known, with the reason as a sentence
    pub fn unknown(reason: impl Into<String>) -> Value {
        Value::Unknown {
            reason: reason.into(),
        }
    }

    /// Why it is not known
    pub fn reason(&self) -> Option<&str> {
        match self {
            Value::Unknown { reason } => Some(reason),
            _ => None,
        }
    }

    /// The value in words without its tolerance: `2.5 V`, `0 A to 3 A`, `unknown`
    pub fn show(&self) -> String {
        match self {
            Value::Number { nominal, unit, .. } => unit.show(*nominal),
            Value::Range { low, high, unit } => {
                format!("{} to {}", unit.show(*low), unit.show(*high))
            }
            Value::Text { text } => text.clone(),
            Value::Unknown { .. } => "unknown".to_owned(),
        }
    }

    /// The ends by the tolerances (`2.475 V to 2.525 V`); `None` when the value has none
    pub fn show_ends(&self) -> Option<String> {
        match self {
            Value::Number {
                low, high, unit, ..
            } if low != high => Some(format!("{} to {}", unit.show(*low), unit.show(*high))),
            _ => None,
        }
    }
}

impl From<Reading> for Value {
    fn from(reading: Reading) -> Value {
        match reading {
            Ok(known) => Value::number(known.spread, known.unit),
            Err(missing) => Value::unknown(missing.0),
        }
    }
}

/// A named value with where it comes from
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Figure {
    /// `Tap voltage`
    pub name: String,
    /// What it means, a sentence; the page shows it on hover
    pub help: String,
    pub value: Value,
    /// What it was computed from
    pub inputs: Vec<Input>,
}

impl Figure {
    /// A figure from a computed value with its inputs, or unknown with the reason
    pub fn new(name: impl Into<String>, help: impl Into<String>, reading: &Reading) -> Figure {
        Figure {
            name: name.into(),
            help: help.into(),
            inputs: reading
                .as_ref()
                .map_or_else(|_| Vec::new(), |known| known.inputs.clone()),
            value: reading.clone().into(),
        }
    }

    /// A figure that is no computed number: a word or a range, with what it was read from
    pub fn of(
        name: impl Into<String>,
        help: impl Into<String>,
        value: Value,
        inputs: Vec<Input>,
    ) -> Figure {
        Figure {
            name: name.into(),
            help: help.into(),
            value,
            inputs,
        }
    }
}

/// A value that a figure rests on, and who says so
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Input {
    /// `R1`, `+12V`, `R1 tolerance`
    pub name: String,
    pub value: Value,
    /// The schematic, the project file, the part data, a datasheet, or [`Provenance::Assumed`]
    pub source: Provenance,
}

impl Input {
    pub fn new(name: impl Into<String>, value: Value, source: Provenance) -> Input {
        Input {
            name: name.into(),
            value,
            source,
        }
    }
}

/// Rows of values: the parts of a circuit, or a truth table
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Table<S = Item> {
    pub name: String,
    pub columns: Vec<Column>,
    /// Each with one cell for each column
    pub rows: Vec<Vec<Cell<S>>>,
}

impl Table {
    /// A table without rows; each column with its title and what it means
    pub fn new(name: impl Into<String>, columns: &[(&str, &str)]) -> Table {
        let columns = columns.iter().map(|(title, help)| Column {
            title: (*title).to_owned(),
            help: (*help).to_owned(),
        });
        Table {
            name: name.into(),
            columns: columns.collect(),
            rows: Vec::new(),
        }
    }

    /// Adds a row
    ///
    /// # Panics
    ///
    /// The row has not one cell for each column.
    pub fn row(&mut self, cells: Vec<Cell>) {
        assert_eq!(cells.len(), self.columns.len(), "a cell for each column");
        self.rows.push(cells);
    }
}

impl<S> Table<S> {
    fn map<T>(self, mut to: impl FnMut(S) -> T) -> Table<T> {
        let mut row = |cells: Vec<Cell<S>>| {
            let cells = cells.into_iter().map(|cell| match cell {
                Cell::Item { item } => Cell::Item { item: to(item) },
                Cell::Value { value } => Cell::Value { value },
            });
            cells.collect()
        };
        Table {
            rows: self.rows.into_iter().map(&mut row).collect(),
            name: self.name,
            columns: self.columns,
        }
    }
}

/// The head of a table's column
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    pub title: String,
    /// What its values mean; the page shows it on hover
    pub help: String,
}

/// One field of a table
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cell", rename_all = "snake_case")]
pub enum Cell<S = Item> {
    /// A part or a net, which selects it where it is clicked
    Item {
        item: S,
    },
    Value {
        value: Value,
    },
}

impl Cell {
    pub fn item(item: impl Into<Item>) -> Cell {
        Cell::Item { item: item.into() }
    }

    pub fn text(text: impl Into<String>) -> Cell {
        Value::text(text).into()
    }
}

impl From<Value> for Cell {
    fn from(value: Value) -> Cell {
        Cell::Value { value }
    }
}

impl From<Reading> for Cell {
    fn from(reading: Reading) -> Cell {
        Value::from(reading).into()
    }
}

/// How an axis is divided
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    #[default]
    Linear,
    /// By decades: every value on it is above 0
    Logarithmic,
}

/// An axis of a curve
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Axis {
    /// `Frequency`
    pub name: String,
    pub unit: Unit,
    pub scale: Scale,
}

impl Axis {
    pub fn linear(name: impl Into<String>, unit: Unit) -> Axis {
        Axis {
            name: name.into(),
            unit,
            scale: Scale::Linear,
        }
    }

    pub fn logarithmic(name: impl Into<String>, unit: Unit) -> Axis {
        Axis {
            name: name.into(),
            unit,
            scale: Scale::Logarithmic,
        }
    }

    /// Whether the axis can show a value
    fn takes(&self, value: f64) -> bool {
        value.is_finite() && (self.scale == Scale::Linear || value > 0.0)
    }
}

/// A picture of how one value follows another. Gain and phase are two curves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    pub name: String,
    pub x: Axis,
    pub y: Axis,
    pub lines: Vec<Line>,
    /// Points worth a name: the corner frequency, where the circuit works
    pub marks: Vec<Mark>,
}

/// One line of a curve
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub name: String,
    /// In base units, by rising x
    pub points: Vec<[f64; 2]>,
}

/// A named point of a curve
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub name: String,
    pub at: [f64; 2],
}

impl Curve {
    pub fn new(name: impl Into<String>, x: Axis, y: Axis) -> Curve {
        Curve {
            name: name.into(),
            x,
            y,
            lines: Vec::new(),
            marks: Vec::new(),
        }
    }

    /// Adds the line of `formula` over `from` to `to` in `count` points, spaced evenly on the x axis as it is
    /// divided. A point that the axes cannot show is left out.
    pub fn line(
        mut self,
        name: impl Into<String>,
        (from, to, count): (f64, f64, usize),
        formula: impl Fn(f64) -> f64,
    ) -> Curve {
        let last = count.saturating_sub(1).max(1) as f64;
        let points = (0..count).map(|i| {
            let share = i as f64 / last;
            let x = match self.x.scale {
                Scale::Linear => from + (to - from) * share,
                Scale::Logarithmic => from * (to / from).powf(share),
            };
            [x, formula(x)]
        });
        let points = points.filter(|[x, y]| self.x.takes(*x) && self.y.takes(*y));
        let line = Line {
            name: name.into(),
            points: points.collect(),
        };
        self.lines.push(line);
        self
    }

    /// Adds a named point, unless the axes cannot show it
    pub fn mark(mut self, name: impl Into<String>, x: f64, y: f64) -> Curve {
        if self.x.takes(x) && self.y.takes(y) {
            self.marks.push(Mark {
                name: name.into(),
                at: [x, y],
            });
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_in_words() {
        let v = Value::number(Spread::tolerance(2.5, 1.0), Unit::Volt);
        assert_eq!(v.show(), "2.5 V");
        assert_eq!(v.show_ends().as_deref(), Some("2.475 V to 2.525 V"));
        let exact = Value::number(Spread::exact(2.5), Unit::Volt);
        assert_eq!(exact.show_ends(), None);
        assert_eq!(Value::range(3.0, -3.0, Unit::Ampere).show(), "-3 A to 3 A");
        let none = Value::number(Spread::exact(f64::NAN), Unit::Volt);
        assert!(none.reason().is_some());
    }

    #[test]
    fn a_logarithmic_line_is_even_by_decades() {
        let x = Axis::logarithmic("Frequency", Unit::Hertz);
        let curve = Curve::new("Gain", x, Axis::linear("Gain", Unit::Decibel))
            .line("gain", (1.0, 1000.0, 4), |f| -f)
            .mark("no such point", 0.0, 1.0);
        let xs: Vec<f64> = curve.lines[0].points.iter().map(|p| p[0].round()).collect();
        assert_eq!(xs, [1.0, 10.0, 100.0, 1000.0]);
        assert!(curve.marks.is_empty());
    }

    #[test]
    fn an_entry_keeps_its_shape_as_names() {
        let mut table = Table::new("Parts", &[("Part", ""), ("Value", "")]);
        table.row(vec![Cell::item(PartId(3)), Cell::text("10k")]);
        let mut entry = Entry::new("x").about([PartId(3), PartId(3)]);
        entry.tables.push(table);
        let named = entry.map(|item| format!("{item:?}"));
        assert_eq!(named.subjects, ["Part(PartId(3))"]);
        assert!(matches!(&named.tables[0].rows[0][0], Cell::Item { item } if item.contains('3')));
    }
}
