//! The review of a design (VIEW-17): a verdict on each net or part, kept in `<name>.review.toml` beside the project
//! file, so that it can be committed with the design.
//!
//! ```toml
//! [[review]]
//! item = "board/net:/USB/CC1"
//! verdict = "rejected"
//! comment = "CC1 needs 5.1 kohm to ground"
//! audience = "schematic"
//! date = 2026-12-23
//! connections = "in1:5d8a1f0c2b7e9364"
//! ```
//!
//! | Need | Call |
//! |---|---|
//! | What holds of an item now | [`Snapshot::standing`](crate::workspace::Snapshot::standing) |
//! | To give or take back a verdict | [`Snapshot::review`](crate::workspace::Snapshot::review) |
//! | Every verdict of the file | [`Snapshot::reviews`](crate::workspace::Snapshot::reviews) |
//!
//! `item` is the text form of an [`ItemRef`] without its project. `connections` is the hash of what the verdict was
//! given on ([`connections`]): a net or part with another one now has lost its verdict.

use crate::workspace::{ItemRef, ItemRefError, ProjectName};
use erc_checks::finding::input_hash;
use erc_checks::project_file::{Staged, waiver};
use erc_model::{Design, Subject, Time};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use toml::value::Datetime;

/// The largest review file read or written
pub const FILE_SIZE_BYTES_MAX: u64 = 16 << 20;

/// How often a write starts over when the file changes under it
const TRIES_MAX: u32 = 3;

/// The first lines of the file
const HEADER: &str = "\
# The review of this design in better_erc: a verdict on each net or part.
# better_erc writes the whole file again with each verdict: put notes into `comment`.
";

/// What the reviewer said of an item
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approved,
    Rejected,
    /// A comment that judges nothing: the item is still to review
    Comment,
}

/// A verdict on a net or a part
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Review {
    pub item: ItemRef,
    pub verdict: Verdict,
    pub comment: Option<String>,
    /// Whom the comment is for (`layout`, `firmware`)
    pub audience: Option<String>,
    /// The day it was given
    pub date: Time,
    /// [`connections`] of the item when it was given
    pub connections: String,
}

/// A change of the review file
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewEdit {
    /// Gives a verdict, in place of the one the item has
    Give {
        item: ItemRef,
        verdict: Verdict,
        comment: Option<String>,
        audience: Option<String>,
    },
    /// Takes the verdict back; an item without one stays so
    TakeBack(ItemRef),
}

/// What is known of the review of an item now
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The review file cannot be used, and why
    Unknown(String),
    /// Nobody gave a verdict
    Open,
    /// The item was reviewed, then changed: it is to review again
    Changed(Review),
    /// The verdict holds
    Given(Review),
}

/// The verdicts of a design by item
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reviews {
    by_item: BTreeMap<ItemRef, Review>,
}

/// The file as it is on disk
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    review: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    item: String,
    verdict: Verdict,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    audience: Option<String>,
    date: Datetime,
    connections: String,
}

/// Why the review file cannot be read or written
#[derive(Debug)]
pub enum ReviewError {
    Read {
        path: PathBuf,
        error: std::io::Error,
    },
    /// Larger than [`FILE_SIZE_BYTES_MAX`]
    TooLarge { path: PathBuf, size_bytes: u64 },
    /// Not TOML of the form above
    Form {
        path: PathBuf,
        error: Box<toml::de::Error>,
    },
    /// An `item` that is none
    Item { path: PathBuf, error: ItemRefError },
    /// Two verdicts on one item
    Twice { path: PathBuf, item: String },
    /// A `date` that is no day
    Date { path: PathBuf, item: String },
    /// Only the nets and parts of the project's own boards have a verdict, and this is none of them now
    NoSuchItem(Box<ItemRef>),
    /// The verdicts have no TOML form
    Unwritable(toml::ser::Error),
    /// The file changed each time it was about to be written
    Changing(PathBuf),
    Write {
        path: PathBuf,
        error: std::io::Error,
    },
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReviewError::Read { path, error } => {
                write!(f, "{} cannot be read: {error}", path.display())
            }
            ReviewError::TooLarge { path, size_bytes } => write!(
                f,
                "{}: {size_bytes} bytes, a review file is at most {FILE_SIZE_BYTES_MAX}",
                path.display()
            ),
            ReviewError::Form { path, error } => {
                write!(f, "{}: not a review file: {error}", path.display())
            }
            ReviewError::Item { path, error } => write!(f, "{}: {error}", path.display()),
            ReviewError::Twice { path, item } => {
                write!(f, "{}: two reviews of {item}", path.display())
            }
            ReviewError::Date { path, item } => write!(
                f,
                "{}: the date of {item} is not a day like 2026-12-23",
                path.display()
            ),
            ReviewError::NoSuchItem(item) => {
                write!(f, "{item} is no net or part of the project's own boards")
            }
            ReviewError::Unwritable(error) => write!(f, "the review cannot be written: {error}"),
            ReviewError::Changing(path) => write!(
                f,
                "{} changed while it was written: the verdict is not saved",
                path.display()
            ),
            ReviewError::Write { path, error } => {
                write!(f, "{} cannot be written: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for ReviewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ReviewError::Read { error, .. } | ReviewError::Write { error, .. } => Some(error),
            ReviewError::Form { error, .. } => Some(error.as_ref()),
            ReviewError::Item { error, .. } => Some(error),
            ReviewError::Unwritable(error) => Some(error),
            ReviewError::TooLarge { .. }
            | ReviewError::Twice { .. }
            | ReviewError::Date { .. }
            | ReviewError::NoSuchItem(_)
            | ReviewError::Changing(_) => None,
        }
    }
}

/// The name of the review file of a design whose main file is `main`
pub fn file_name(main: &str) -> String {
    let stem = main.rsplit_once('.').map_or(main, |(stem, _)| stem);
    format!("{stem}.review.toml")
}

/// The hash of what a verdict on a net or a part rests on; `None` for any other item.
///
/// - A net: the component pins on it, on its own board. Its name is no part of it: a net renamed is another item.
/// - A part: its value and the net of each pin.
pub fn connections(design: &Design, subject: Subject) -> Option<String> {
    let inputs: Vec<(String, String)> = match subject {
        Subject::Net(board, net) => {
            let b = design.board(board);
            let pins = b.net(net).pins.iter();
            pins.filter(|p| b.is_component(b.pin(**p).part))
                .map(|p| ("pin".to_owned(), b.pin_name(*p)))
                .collect()
        }
        Subject::Part(board, part) => {
            let b = design.board(board);
            let pins = b.pins.iter().filter(|p| p.part == part);
            let nets = pins.map(|p| {
                let net = p.net.map_or("", |n| b.net(n).name.as_str());
                (format!("pin {}", p.number), net.to_owned())
            });
            let value = b.part(part).field("Value").unwrap_or_default();
            nets.chain([("value".to_owned(), value.to_owned())])
                .collect()
        }
        _ => return None,
    };
    Some(input_hash(&inputs))
}

impl Reviews {
    /// The verdict on an item as the file has it, whether or not the item changed since
    pub fn get(&self, item: &ItemRef) -> Option<&Review> {
        self.by_item.get(item)
    }

    /// Every verdict, by item; some may be of items that are gone
    pub fn iter(&self) -> impl Iterator<Item = &Review> {
        self.by_item.values()
    }

    /// Reads the review file `path` of `project`; no verdicts when there is no file
    pub(crate) fn load(path: &Path, project: &ProjectName) -> Result<Reviews, ReviewError> {
        match text(path)? {
            Some(text) => Reviews::parse(path, &text, project),
            None => Ok(Reviews::default()),
        }
    }

    fn parse(path: &Path, text: &str, project: &ProjectName) -> Result<Reviews, ReviewError> {
        let file: File = toml::from_str(text).map_err(|error| ReviewError::Form {
            path: path.to_path_buf(),
            error: Box::new(error),
        })?;
        let mut by_item = BTreeMap::new();
        for entry in file.review {
            let item =
                ItemRef::in_project(project, &entry.item).map_err(|error| ReviewError::Item {
                    path: path.to_path_buf(),
                    error,
                })?;
            let date = day(&entry.date).ok_or_else(|| ReviewError::Date {
                path: path.to_path_buf(),
                item: entry.item.clone(),
            })?;
            let review = Review {
                item: item.clone(),
                verdict: entry.verdict,
                comment: entry.comment,
                audience: entry.audience,
                date,
                connections: entry.connections,
            };
            if by_item.insert(item, review).is_some() {
                return Err(ReviewError::Twice {
                    path: path.to_path_buf(),
                    item: entry.item,
                });
            }
        }
        Ok(Reviews { by_item })
    }

    /// The text of the file, the verdicts in the order of the items
    fn to_text(&self, path: &Path) -> Result<String, ReviewError> {
        let mut file = File::default();
        for r in self.iter() {
            let item = r.item.without_project();
            let Ok(date) = waiver::day(r.date).parse() else {
                return Err(ReviewError::Date {
                    path: path.to_path_buf(),
                    item,
                });
            };
            file.review.push(Entry {
                item,
                verdict: r.verdict,
                comment: r.comment.clone(),
                audience: r.audience.clone(),
                date,
                connections: r.connections.clone(),
            });
        }
        let body = toml::to_string(&file).map_err(ReviewError::Unwritable)?;
        Ok(format!("{HEADER}\n{body}"))
    }
}

/// Makes `changes` to the review file as it is on disk now: each a review to set, or `None` to take one back. The
/// verdicts on other items stay, also those written since the file was read last.
pub(crate) fn write(
    path: &Path,
    project: &ProjectName,
    changes: &[(ItemRef, Option<Review>)],
) -> Result<(), ReviewError> {
    let write_err = |error| ReviewError::Write {
        path: path.to_path_buf(),
        error,
    };
    for _ in 0..TRIES_MAX {
        let before = text(path)?;
        let was = match &before {
            Some(text) => Reviews::parse(path, text, project)?,
            None => Reviews::default(),
        };
        let mut reviews = was.clone();
        for (item, review) in changes {
            match review {
                Some(review) => reviews.by_item.insert(item.clone(), review.clone()),
                None => reviews.by_item.remove(item),
            };
        }
        if reviews == was {
            return Ok(());
        }
        let after = reviews.to_text(path)?;
        if after.len() as u64 > FILE_SIZE_BYTES_MAX {
            return Err(ReviewError::TooLarge {
                path: path.to_path_buf(),
                size_bytes: after.len() as u64,
            });
        }
        let staged = Staged::new(path, &after).map_err(write_err)?;
        // The new text took a while to reach the disk
        if text(path)? == before {
            return staged.commit().map_err(write_err);
        }
    }
    Err(ReviewError::Changing(path.to_path_buf()))
}

/// The text of the file; `None` when there is none
fn text(path: &Path) -> Result<Option<String>, ReviewError> {
    let read_err = |error| ReviewError::Read {
        path: path.to_path_buf(),
        error,
    };
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(read_err(e)),
    };
    let mut text = String::new();
    file.take(FILE_SIZE_BYTES_MAX + 1)
        .read_to_string(&mut text)
        .map_err(read_err)?;
    if text.len() as u64 > FILE_SIZE_BYTES_MAX {
        return Err(ReviewError::TooLarge {
            path: path.to_path_buf(),
            size_bytes: text.len() as u64,
        });
    }
    Ok(Some(text))
}

fn day(date: &Datetime) -> Option<Time> {
    match (date.date, date.time) {
        (Some(d), None) => Some(Time::from_utc(
            i64::from(d.year),
            u32::from(d.month),
            u32::from(d.day),
            0,
            0,
            0,
        )),
        _ => None,
    }
}
