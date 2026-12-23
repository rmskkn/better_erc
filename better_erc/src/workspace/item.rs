//! [`ItemRef`]: one item of an open project by its names, with a text form that survives a reload, a saved layout
//! and a restart.
//!
//! | Item | Text form |
//! |---|---|
//! | board | `fixture:bluepill@A` |
//! | part | `fixture:bluepill@A/U501` |
//! | pin | `fixture:bluepill@A/U501.3` |
//! | net | `fixture:bluepill@A/net:/USB/CC1` |
//! | sheet | `fixture:bluepill@A/sheet:/MCU/` |
//! | label | `fixture:bluepill@A/label:/MCU/:SDA` (sheet, text) |
//! | pad | `fixture:bluepill@A/pad:J1.A5` |
//!
//! Items of one name are counted in the order of the design: `J1.MP~2` is the second pin `MP` of `J1`. A character
//! that would end a name early is written as `%` and two hex digits (`%2E` for a `.` in a designator).

use super::ProjectName;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// An item of an open project, by names
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct ItemRef {
    pub project: ProjectName,
    /// The board's name: the project's own, or a linked instance (`bluepill@A`)
    pub board: Nth,
    pub item: Item,
}

/// What an [`ItemRef`] names on its board: one kind for each [`Subject`](erc_model::Subject)
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Item {
    /// The board itself
    Board,
    /// A part by its designator
    Part(Nth),
    /// A pin by its part and number
    Pin { part: Nth, pin: Nth },
    /// A net by its full name on its own board
    Net(Nth),
    /// A sheet by its path (`/MCU/`)
    Sheet(Nth),
    /// A label by its text and the path of the sheet it is drawn on
    Label { sheet: Nth, label: Nth },
    /// A pad by its footprint's reference and its number, counted over all pads of that reference and number
    Pad { footprint: String, pad: Nth },
}

/// A name, and which of the items of that name
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Nth {
    pub name: String,
    /// Counted from 1 in the order of the design
    pub nth: u32,
}

impl Nth {
    /// The first item of a name
    pub fn first(name: impl Into<String>) -> Nth {
        Nth {
            name: name.into(),
            nth: 1,
        }
    }

    /// The item at `index`, counted from 0, among those of the name
    pub(super) fn at(name: &str, index: usize) -> Nth {
        Nth {
            name: name.to_owned(),
            nth: u32::try_from(index + 1).unwrap_or(u32::MAX),
        }
    }

    /// The index among the items of the name, counted from 0
    pub(super) fn index(&self) -> usize {
        self.nth.saturating_sub(1) as usize
    }

    /// The text form, with the characters of `ends` escaped in the name
    fn text(&self, ends: &[char]) -> String {
        let mut text = escaped(&self.name, ends);
        if self.nth > 1 {
            text.push_str(&format!("~{}", self.nth));
        } else if let Some((name, count)) = counted(&text) {
            // A name that ends like a count
            text = format!("{name}%7E{count}");
        }
        text
    }

    fn parse(text: &str) -> Result<Nth, ItemRefError> {
        match counted(text) {
            Some((name, count)) => Ok(Nth {
                name: unescaped(name)?,
                nth: count
                    .parse()
                    .ok()
                    .filter(|n| *n > 1)
                    .ok_or_else(|| ItemRefError::Count(text.to_owned()))?,
            }),
            None => Ok(Nth::first(unescaped(text)?)),
        }
    }
}

/// A text that ends in `~` and digits, split there
fn counted(text: &str) -> Option<(&str, &str)> {
    let (name, count) = text.rsplit_once('~')?;
    (!count.is_empty() && count.bytes().all(|b| b.is_ascii_digit())).then_some((name, count))
}

/// `name` with `%`, control characters and the characters of `ends` as `%` and two hex digits per byte
fn escaped(name: &str, ends: &[char]) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c == '%' || c.is_control() || ends.contains(&c) {
            let mut bytes = [0; 4];
            for b in c.encode_utf8(&mut bytes).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn unescaped(text: &str) -> Result<String, ItemRefError> {
    let wrong = || ItemRefError::Escape(text.to_owned());
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let mut digit = || {
            let d = bytes.next().and_then(|b| char::from(b).to_digit(16));
            d.and_then(|d| u8::try_from(d).ok()).ok_or_else(wrong)
        };
        let (high, low) = (digit()?, digit()?);
        out.push(high << 4 | low);
    }
    String::from_utf8(out).ok().ok_or_else(wrong)
}

/// Why a text is no [`ItemRef`]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemRefError {
    /// No `:` between a project and a board, or the project has no name
    NoProject(String),
    /// A `%` without two hex digits, or bytes that are not UTF-8
    Escape(String),
    /// A count after `~` that is not 2 or more
    Count(String),
    /// A kind other than `net`, `sheet`, `label` and `pad`
    Kind(String),
    /// A label without its sheet, or a pad without its footprint
    Incomplete(String),
}

impl fmt::Display for ItemRefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ItemRefError::NoProject(t) => {
                write!(f, "{t:?} names no project: write PROJECT:BOARD/ITEM")
            }
            ItemRefError::Escape(t) => write!(f, "{t:?} has a `%` without two hex digits of UTF-8"),
            ItemRefError::Count(t) => write!(f, "{t:?}: the count after `~` starts at 2"),
            ItemRefError::Kind(t) => {
                write!(f, "{t:?} is no kind of item: net, sheet, label or pad")
            }
            ItemRefError::Incomplete(t) => {
                write!(
                    f,
                    "{t:?}: a label is label:SHEET:TEXT, a pad is pad:FOOTPRINT.NUMBER"
                )
            }
        }
    }
}

impl std::error::Error for ItemRefError {}

impl fmt::Display for ItemRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let project = escaped(self.project.as_str(), &[':']);
        write!(f, "{project}:{}", self.without_project())
    }
}

/// The board and the item on it, as [`ItemRef`]'s text form has them after the project
struct OnBoard<'a>(&'a ItemRef);

impl fmt::Display for OnBoard<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.board.text(&['/']))?;
        // A `:` marks a kind, so a designator or a pin number has none
        match &self.0.item {
            Item::Board => Ok(()),
            Item::Part(part) => write!(f, "/{}", part.text(&['.', ':'])),
            Item::Pin { part, pin } => {
                write!(f, "/{}.{}", part.text(&['.', ':']), pin.text(&[':']))
            }
            Item::Net(net) => write!(f, "/net:{}", net.text(&[])),
            Item::Sheet(sheet) => write!(f, "/sheet:{}", sheet.text(&[])),
            Item::Label { sheet, label } => {
                write!(f, "/label:{}:{}", sheet.text(&[':']), label.text(&[]))
            }
            Item::Pad { footprint, pad } => {
                write!(f, "/pad:{}.{}", escaped(footprint, &['.']), pad.text(&[]))
            }
        }
    }
}

impl FromStr for ItemRef {
    type Err = ItemRefError;

    fn from_str(text: &str) -> Result<ItemRef, ItemRefError> {
        let no_project = || ItemRefError::NoProject(text.to_owned());
        let (project, rest) = text.split_once(':').ok_or_else(no_project)?;
        let project = ProjectName::new(&unescaped(project)?).ok_or_else(no_project)?;
        ItemRef::in_project(&project, rest)
    }
}

impl ItemRef {
    /// The text form without the project (`bluepill@A/U501`), for a file that belongs to the project
    pub fn without_project(&self) -> String {
        OnBoard(self).to_string()
    }

    /// The item of `project` that a text of [`ItemRef::without_project`] names
    ///
    /// # Errors
    ///
    /// The text names no item.
    pub fn in_project(project: &ProjectName, text: &str) -> Result<ItemRef, ItemRefError> {
        let (board, item) = match text.split_once('/') {
            Some((board, item)) => (board, Some(item)),
            None => (text, None),
        };
        Ok(ItemRef {
            project: project.clone(),
            board: Nth::parse(board)?,
            item: item.map_or(Ok(Item::Board), Item::parse)?,
        })
    }
}

impl Item {
    fn parse(text: &str) -> Result<Item, ItemRefError> {
        let incomplete = || ItemRefError::Incomplete(text.to_owned());
        let Some((kind, name)) = text.split_once(':') else {
            return Ok(match text.split_once('.') {
                Some((part, pin)) => Item::Pin {
                    part: Nth::parse(part)?,
                    pin: Nth::parse(pin)?,
                },
                None => Item::Part(Nth::parse(text)?),
            });
        };
        match kind {
            "net" => Ok(Item::Net(Nth::parse(name)?)),
            "sheet" => Ok(Item::Sheet(Nth::parse(name)?)),
            "label" => {
                let (sheet, label) = name.split_once(':').ok_or_else(incomplete)?;
                Ok(Item::Label {
                    sheet: Nth::parse(sheet)?,
                    label: Nth::parse(label)?,
                })
            }
            "pad" => {
                let (footprint, pad) = name.split_once('.').ok_or_else(incomplete)?;
                Ok(Item::Pad {
                    footprint: unescaped(footprint)?,
                    pad: Nth::parse(pad)?,
                })
            }
            _ => Err(ItemRefError::Kind(kind.to_owned())),
        }
    }
}

impl From<ItemRef> for String {
    fn from(item: ItemRef) -> String {
        item.to_string()
    }
}

impl TryFrom<String> for ItemRef {
    type Error = ItemRefError;

    fn try_from(text: String) -> Result<ItemRef, ItemRefError> {
        text.parse()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(board: &str, item: Item) -> ItemRef {
        ItemRef {
            project: ProjectName::new("fixture").unwrap(),
            board: Nth::first(board),
            item,
        }
    }

    fn nth(name: &str, nth: u32) -> Nth {
        Nth {
            name: name.into(),
            nth,
        }
    }

    #[test]
    fn text_forms() {
        let pin = |part: &str, pin: Nth| Item::Pin {
            part: Nth::first(part),
            pin,
        };
        let cases = [
            (Item::Board, "fixture:b"),
            (Item::Part(Nth::first("U501")), "fixture:b/U501"),
            (pin("U501", Nth::first("3")), "fixture:b/U501.3"),
            (pin("J1", nth("MP", 2)), "fixture:b/J1.MP~2"),
            (Item::Net(Nth::first("/USB/CC1")), "fixture:b/net:/USB/CC1"),
            (Item::Sheet(Nth::first("/MCU/")), "fixture:b/sheet:/MCU/"),
            (
                Item::Label {
                    sheet: Nth::first("/MCU/"),
                    label: nth("SDA", 3),
                },
                "fixture:b/label:/MCU/:SDA~3",
            ),
            (
                Item::Pad {
                    footprint: "J1".into(),
                    pad: Nth::first("A5"),
                },
                "fixture:b/pad:J1.A5",
            ),
        ];
        for (named, text) in cases {
            let named = item("b", named);
            assert_eq!(named.to_string(), text);
            assert_eq!(text.parse(), Ok(named));
        }
    }

    #[test]
    fn every_name_comes_back() {
        let names = [
            "", "a.b:c/d", "100%", "%2E", "net:x", "R~2", "R~", "~{RESET}", "R~2~3", "R%7E2",
            "a\nb", "µ Ω", "/a/b~12",
        ];
        for name in names {
            for count in [1, 2, 30] {
                let n = || nth(name, count);
                let items = [
                    Item::Board,
                    Item::Part(n()),
                    Item::Pin {
                        part: n(),
                        pin: n(),
                    },
                    Item::Net(n()),
                    Item::Sheet(n()),
                    Item::Label {
                        sheet: n(),
                        label: n(),
                    },
                    Item::Pad {
                        footprint: name.into(),
                        pad: n(),
                    },
                ];
                for named in items {
                    let named = ItemRef {
                        board: n(),
                        ..item("", named)
                    };
                    let text = named.to_string();
                    assert_eq!(text.parse(), Ok(named), "{text}");
                }
            }
        }
    }

    #[test]
    fn wrong_texts() {
        let wrong = |text: &str| text.parse::<ItemRef>().unwrap_err();
        assert!(matches!(wrong("U1"), ItemRefError::NoProject(_)));
        assert!(matches!(wrong(":b/U1"), ItemRefError::NoProject(_)));
        assert!(matches!(wrong("p:b/U%2"), ItemRefError::Escape(_)));
        assert!(matches!(wrong("p:b/U%FF"), ItemRefError::Escape(_)));
        assert!(matches!(wrong("p:b/U1~1"), ItemRefError::Count(_)));
        assert!(matches!(wrong("p:b/part:U1"), ItemRefError::Kind(_)));
        assert!(matches!(
            wrong("p:b/label:SDA"),
            ItemRefError::Incomplete(_)
        ));
    }
}
