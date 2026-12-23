//! Changes to a project file's text that keep its comments, order and formatting (CFG-12). [`apply`] works on text;
//! [`write`](super::write) does it to the file on disk.
//!
//! - A value that is there is replaced where it stands, with the comment after it. An edit that changes nothing gives
//!   the same text.
//! - A new table goes to the end of the file, below every comment: a comment never changes its owner.
//! - A table that is removed takes the comment right above it along. Comments with a blank line below them stay.
//!
//! A new kind of edit is a variant of [`Edit`] and one function here.

use super::nets::{NetVoltage, toml_key};
use super::power_states::{self, PowerStateDef};
use super::waiver::{Waiver, day};
use super::{ProjectFile, ProjectFileError};
use crate::link::LinkedKind;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

/// One change to a project file
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Accept a finding
    AddWaiver(Waiver),
    /// Take back every waiver of this fingerprint and board
    RemoveWaiver {
        fingerprint: String,
        board: Option<String>,
    },
    /// State a net's voltage; `None` takes the statement back, and what else the file says about the net stays
    NetVoltage {
        net: String,
        voltage: Option<NetVoltage>,
    },
    /// Add or change a power state; `None` removes it
    PowerState {
        name: String,
        state: Option<PowerStateDef>,
    },
    /// Link another design to connectors of this one, or change where a link goes
    Link(Link),
}

/// Another design linked to this one: `[internals.NAME]` and an `internals` key for each connector
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The name of the entry: letters, digits, `-`, `_` and `.`
    pub name: String,
    pub kind: LinkedKind,
    /// The other design relative to the project directory, with `/` between the parts
    pub path: String,
    /// This design's connectors with the one each meets on the other board; `None`: the only one there
    pub connectors: BTreeMap<String, Option<String>>,
}

/// The project file as a reader met it. An edit is refused when the file on disk is no longer this one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Seen {
    /// The design had no project file
    #[default]
    Absent,
    File {
        name: String,
        sha256: [u8; 32],
    },
}

impl Seen {
    /// The file `name` with this text
    pub fn file(name: &str, text: &str) -> Seen {
        Seen::File {
            name: name.to_owned(),
            sha256: Sha256::digest(text.as_bytes()).into(),
        }
    }
}

/// Why an edit was refused; the file is as it was
#[derive(Debug)]
pub enum EditError {
    /// The file on disk cannot be used as it is
    Unusable(ProjectFileError),
    /// The file is not the one the edit was made for
    Changed { file: String },
    /// What the edit removes is not in the file
    NotThere { file: String, what: String },
    /// The file writes this key in a form the edit cannot change
    Form { file: String, key: String },
    /// The file would be wrong with the edit
    Invalid(ProjectFileError),
    /// The text cannot be taken apart for editing
    Syntax {
        file: String,
        error: Box<toml_edit::TomlError>,
    },
    /// The file cannot be written
    Write {
        path: PathBuf,
        error: std::io::Error,
    },
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Unusable(e) => write!(f, "{e}"),
            EditError::Changed { file } => {
                write!(f, "{file} changed since it was read; it was left as it is")
            }
            EditError::NotThere { file, what } => write!(f, "{file} has no {what}"),
            EditError::Form { file, key } => {
                write!(
                    f,
                    "{file}: {key} is written in a form that cannot be edited"
                )
            }
            EditError::Invalid(e) => write!(f, "the edit is not valid: {e}"),
            EditError::Syntax { file, error } => {
                write!(f, "{file}: not TOML: {}", error.to_string().trim_end())
            }
            EditError::Write { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for EditError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            EditError::Unusable(e) | EditError::Invalid(e) => Some(e),
            EditError::Syntax { error, .. } => Some(error.as_ref()),
            EditError::Write { error, .. } => Some(error),
            EditError::Changed { .. } | EditError::NotThere { .. } | EditError::Form { .. } => None,
        }
    }
}

/// The text of the project file `file` after `edits`, all of them or none; `text` is empty for a new file
pub fn apply(file: &str, text: &str, edits: &[Edit]) -> Result<String, EditError> {
    let doc = text
        .parse::<DocumentMut>()
        .map_err(|error| EditError::Syntax {
            file: file.to_owned(),
            error: Box::new(error),
        })?;
    let mut editor = Editor { file, doc };
    for edit in edits {
        match edit {
            Edit::AddWaiver(waiver) => editor.add_waiver(waiver)?,
            Edit::RemoveWaiver { fingerprint, board } => {
                editor.remove_waiver(fingerprint, board.as_deref())?;
            }
            Edit::NetVoltage { net, voltage } => editor.net_voltage(net, *voltage)?,
            Edit::PowerState { name, state } => editor.power_state(name, state.as_ref())?,
            Edit::Link(link) => editor.link(link)?,
        }
    }
    let mut out = editor.doc.to_string();
    if text.contains("\r\n") {
        // The document gives new lines without the carriage return
        out = out.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    ProjectFile::parse(file, &out).map_err(EditError::Invalid)?;
    Ok(out)
}

struct Editor<'f> {
    file: &'f str,
    doc: DocumentMut,
}

impl Editor<'_> {
    fn add_waiver(&mut self, w: &Waiver) -> Result<(), EditError> {
        let mut entry = Table::new();
        let mut set = |key: &str, value: Value| {
            entry.insert(key, Item::Value(value));
        };
        set("fingerprint", w.fingerprint.as_str().into());
        if let Some(board) = &w.board {
            set("board", board.as_str().into());
        }
        if let Some(hash) = &w.input_hash {
            set("input_hash", hash.as_str().into());
        }
        set("who", w.who.as_str().into());
        set("date", date(w.date));
        set("reason", w.reason.as_str().into());
        if let Some(expires) = w.expires {
            set("expires", date(expires));
        }
        let form = self.form("waiver");
        // Entries written as `waiver = [{ .. }]` go on in that form
        if let Some(Item::Value(list)) = self.doc.get_mut("waiver") {
            let list = list.as_array_mut().ok_or(form)?;
            list.push(entry.into_inline_table());
            return Ok(());
        }
        self.at_the_end(&mut entry);
        self.doc
            .entry("waiver")
            .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()))
            .as_array_of_tables_mut()
            .ok_or(form)?
            .push(entry);
        Ok(())
    }

    fn remove_waiver(&mut self, fingerprint: &str, board: Option<&str>) -> Result<(), EditError> {
        let is_it = |entry: &dyn TableLike| {
            let text = |key| entry.get(key).and_then(Item::as_str);
            text("fingerprint") == Some(fingerprint) && text("board") == board
        };
        let mut removed = Vec::new();
        let mut is_found = false;
        let mut is_empty = false;
        match self.doc.get_mut("waiver") {
            Some(Item::ArrayOfTables(list)) => {
                removed = list.iter().filter(|t| is_it(*t)).cloned().collect();
                is_found = !removed.is_empty();
                list.retain(|t| !is_it(t));
                is_empty = list.is_empty();
            }
            Some(Item::Value(Value::Array(list))) => {
                let before = list.len();
                list.retain(|v| !v.as_inline_table().is_some_and(|t| is_it(t)));
                is_found = list.len() < before;
                is_empty = list.is_empty();
            }
            _ => {}
        }
        if !is_found {
            return Err(self.not_there(format!("waiver of {fingerprint}")));
        }
        if is_empty {
            self.doc.remove("waiver");
        }
        for table in &removed {
            self.keep_comments(table);
        }
        Ok(())
    }

    fn net_voltage(&mut self, net: &str, voltage: Option<NetVoltage>) -> Result<(), EditError> {
        match voltage {
            Some(v) => set_voltage(self.table(&["nets", net])?, "voltage", v),
            None => {
                let what = || format!("voltage of {net}");
                let Some(facts) = self.existing(&["nets", net]) else {
                    return Err(self.not_there(what()));
                };
                if facts.remove("voltage").is_none() {
                    return Err(self.not_there(what()));
                }
                if facts.is_empty() {
                    self.remove(&["nets"], net);
                }
            }
        }
        Ok(())
    }

    fn power_state(&mut self, name: &str, state: Option<&PowerStateDef>) -> Result<(), EditError> {
        let Some(state) = state else {
            return match self.remove(&[power_states::TABLE], name) {
                true => Ok(()),
                false => Err(self.not_there(format!("power state {name}"))),
            };
        };
        let path = [power_states::TABLE, name];
        let off = self.form(&format!("{}.off", key_path(&path)));
        let voltages = self.form(&format!("{}.voltages", key_path(&path)));
        let table = self.table(&path)?;
        table
            .entry("off")
            .or_insert_with(|| Item::Value(Array::new().into()));
        let list = table
            .get_mut("off")
            .and_then(Item::as_array_mut)
            .ok_or(off)?;
        list.retain(|v| v.as_str().is_some_and(|net| state.off.contains(net)));
        for net in &state.off {
            if !list.iter().any(|v| v.as_str() == Some(net)) {
                list.push(net.as_str());
            }
        }
        if state.voltages.is_empty() {
            table.remove("voltages");
            return Ok(());
        }
        table
            .entry("voltages")
            .or_insert_with(|| Item::Value(InlineTable::new().into()));
        let volts = table
            .get_mut("voltages")
            .and_then(Item::as_table_like_mut)
            .ok_or(voltages)?;
        let gone: Vec<String> = volts
            .iter()
            .map(|(net, _)| net.to_owned())
            .filter(|net| !state.voltages.contains_key(net))
            .collect();
        for net in gone {
            volts.remove(&net);
        }
        for (net, v) in &state.voltages {
            set_voltage(volts, net, *v);
        }
        Ok(())
    }

    fn link(&mut self, link: &Link) -> Result<(), EditError> {
        let entry = self.table(&["internals", &link.name])?;
        for kind in [LinkedKind::Project, LinkedKind::Schematic] {
            if kind != link.kind {
                entry.remove(kind.key());
            }
        }
        set(entry, link.kind.key(), link.path.as_str().into());
        for (connector, header) in &link.connectors {
            let spec = match header {
                Some(header) => format!("{}:{header}", link.name),
                None => link.name.clone(),
            };
            set(self.table(&["parts", connector])?, "internals", spec.into());
        }
        Ok(())
    }

    /// The table at `path`, made at the end of the file when it is not there
    fn table(&mut self, path: &[&str]) -> Result<&mut dyn TableLike, EditError> {
        let form = self.form(&key_path(path));
        let mut fresh = Table::new();
        if self.existing(path).is_none() {
            self.at_the_end(&mut fresh);
        }
        let mut at = self.doc.as_item_mut();
        for (depth, key) in path.iter().enumerate() {
            let is_inline = at.is_inline_table();
            let is_last = depth + 1 == path.len();
            let Some(parent) = at.as_table_like_mut() else {
                return Err(form);
            };
            at = parent.entry(key).or_insert_with(|| {
                if is_inline {
                    return Item::Value(InlineTable::new().into());
                }
                if is_last {
                    return Item::Table(std::mem::take(&mut fresh));
                }
                // No header of its own
                let mut table = Table::new();
                table.set_implicit(true);
                Item::Table(table)
            });
        }
        at.as_table_like_mut().ok_or(form)
    }

    fn existing(&mut self, path: &[&str]) -> Option<&mut dyn TableLike> {
        let mut at = self.doc.as_item_mut();
        for key in path {
            at = at.as_table_like_mut()?.get_mut(key)?;
        }
        at.as_table_like_mut()
    }

    /// Removes `key` of the table at `path`; `false` when it is not there
    fn remove(&mut self, path: &[&str], key: &str) -> bool {
        let removed = self.existing(path).and_then(|t| t.remove(key));
        if let Some(Item::Table(table)) = &removed {
            self.keep_comments(table);
        }
        removed.is_some()
    }

    /// Puts a new table below everything in the file, the comments at its end too
    fn at_the_end(&mut self, table: &mut Table) {
        let is_empty = self.doc.is_empty();
        let mut above = self.doc.trailing().as_str().unwrap_or_default().to_owned();
        self.doc.set_trailing("");
        if !above.is_empty() && !above.ends_with('\n') {
            above.push('\n');
        }
        let is_first = is_empty && above.trim().is_empty();
        if is_first {
            above.clear();
        } else if !above.ends_with("\n\n") {
            above.push('\n');
        }
        table.decor_mut().set_prefix(above);
        table.set_position(Some(last_position(self.doc.as_table()) + 1));
    }

    /// Hands the comments above a removed table that are not about it to the table after it
    fn keep_comments(&mut self, removed: &Table) {
        let above = removed.decor().prefix().and_then(|p| p.as_str());
        let above = above.unwrap_or_default();
        let kept = above.rfind("\n\n").map_or("", |at| &above[..=at]);
        if kept.trim().is_empty() {
            return;
        }
        let position = removed.position().unwrap_or_default();
        match next_position(self.doc.as_table(), position)
            .and_then(|next| at_position(self.doc.as_table_mut(), next))
        {
            Some(next) => {
                let own = next.decor().prefix().and_then(|p| p.as_str());
                let own = own.unwrap_or_default().to_owned();
                next.decor_mut().set_prefix(format!("{kept}{own}"));
            }
            None => {
                let own = self.doc.trailing().as_str().unwrap_or_default().to_owned();
                self.doc.set_trailing(format!("{kept}{own}"));
            }
        }
    }

    fn form(&self, key: &str) -> EditError {
        EditError::Form {
            file: self.file.to_owned(),
            key: key.to_owned(),
        }
    }

    fn not_there(&self, what: String) -> EditError {
        EditError::NotThere {
            file: self.file.to_owned(),
            what,
        }
    }
}

fn key_path(path: &[&str]) -> String {
    let keys: Vec<String> = path.iter().map(|k| toml_key(k)).collect();
    keys.join(".")
}

/// The tables with a place in the file below `table`, itself included
fn tables(table: &Table) -> Vec<&Table> {
    let mut out = vec![table];
    for (_, item) in table {
        match item {
            Item::Table(t) => out.extend(tables(t)),
            Item::ArrayOfTables(list) => out.extend(list.iter().flat_map(tables)),
            _ => {}
        }
    }
    out
}

fn last_position(root: &Table) -> isize {
    let positions = tables(root).into_iter().filter_map(Table::position);
    positions.max().unwrap_or_default()
}

fn next_position(root: &Table, after: isize) -> Option<isize> {
    let positions = tables(root).into_iter().filter_map(Table::position);
    positions.filter(|p| *p > after).min()
}

fn at_position(table: &mut Table, position: isize) -> Option<&mut Table> {
    if table.position() == Some(position) {
        return Some(table);
    }
    table.iter_mut().find_map(|(_, item)| match item {
        Item::Table(t) => at_position(t, position),
        Item::ArrayOfTables(list) => list.iter_mut().find_map(|t| at_position(t, position)),
        _ => None,
    })
}

/// Sets a value, with the spaces and the comment around the one that is there
fn set(table: &mut dyn TableLike, key: &str, mut value: Value) {
    match table.get_mut(key) {
        Some(Item::Value(old)) => {
            *value.decor_mut() = old.decor().clone();
            *old = value;
        }
        Some(_) => {
            table.remove(key);
            table.insert(key, Item::Value(value));
        }
        None => {
            table.insert(key, Item::Value(value));
        }
    }
}

/// Sets a voltage; one that is there already is left as it is written
fn set_voltage(table: &mut dyn TableLike, key: &str, v: NetVoltage) {
    if table.get(key).is_some_and(|item| is_voltage(item, v)) {
        return;
    }
    let value = match v.nominal {
        Some(nominal) if !v.is_range() => Value::from(nominal),
        nominal => {
            let mut range = InlineTable::new();
            range.insert("min", v.min.into());
            range.insert("max", v.max.into());
            if let Some(nominal) = nominal {
                range.insert("nominal", nominal.into());
            }
            range.into()
        }
    };
    set(table, key, value);
}

fn is_voltage(item: &Item, v: NetVoltage) -> bool {
    let number = |item: &Item| {
        let whole = item.as_integer().map(|i| i as f64);
        item.as_float().or(whole)
    };
    if let Some(one) = number(item) {
        return NetVoltage::fixed(one) == v;
    }
    let part = |key| item.as_table_like()?.get(key).and_then(number);
    part("min") == Some(v.min) && part("max") == Some(v.max) && part("nominal") == v.nominal
}

fn date(t: erc_model::Time) -> Value {
    let day = day(t);
    match day.parse::<toml_edit::Datetime>() {
        Ok(date) => date.into(),
        // A year TOML cannot write; the reader takes a string too
        Err(_) => day.into(),
    }
}
