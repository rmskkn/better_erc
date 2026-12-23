//! What the views ask of a workspace: a [`Selection`] of boards and its queries, each with plain data for an answer.
//!
//! | View | Query |
//! |---|---|
//! | Findings | [`Selection::findings`] |
//! | Nets | [`Selection::nets`], one with its pins: [`Selection::net`] |
//! | Parts | [`Selection::parts`], one with its fields and pins: [`Selection::part`] |
//! | Links | [`Selection::links`] |
//! | Power | [`Selection::power`] |
//! | I2C | [`Selection::i2c`] |
//!
//! Linked boards are asked as one circuit: a net that runs over a connector is one row with its members, and a level
//! is that of the project's chosen power state. Every item comes as a [`Named`] or an [`ItemRef`] of its own board.
//!
//! What berc cannot tell is `None` or [`Supply::Unknown`], never a zero, an empty text or off.

mod findings;
mod i2c;
mod links;
mod nets;
mod parts;
mod power;

pub use findings::{FindingFilter, FindingGroup, FindingRow, GroupBy, Waived};
pub use i2c::{I2cBusRow, I2cDeviceRow, I2cNode, I2cNodeKind, I2cPullUp};
pub use links::{LinkEnd, LinkOrientation, LinkPin, LinkRow, LinkTable};
pub use nets::{NetDetail, NetPin, NetRow};
pub use parts::{FindingCounts, PartDetail, PartPin, PartRow};
pub use power::{
    ConverterRow, FeedControl, FeedRow, PowerGraph, PowerSourceRow, PowerStateRow, RailRow,
};

use super::{Circuit, ItemRef, ProjectName, Snapshot};
use erc_analysis::power_states::{Control, Level};
use erc_checks::CheckError;
use erc_model::{BoardId, NetId, PartClass, PartId, PinId, Subject};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Which boards a view is about
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Every project with the boards linked to it
    #[default]
    Workspace,
    /// A project's own boards
    Project(ProjectName),
    /// A project's boards and those linked to them
    System(ProjectName),
    /// The board an item is on
    Board(ItemRef),
}

impl Scope {
    /// The one project it is about
    pub fn project(&self) -> Option<&ProjectName> {
        match self {
            Scope::Workspace => None,
            Scope::Project(p) | Scope::System(p) => Some(p),
            Scope::Board(item) => Some(&item.project),
        }
    }
}

/// The boards of a [`Scope`] as they were when it was asked for: its queries all answer from the same snapshots
#[derive(Clone, Debug, Default)]
pub struct Selection {
    pub projects: Vec<Selected>,
}

/// The boards selected of one project
#[derive(Clone, Debug)]
pub struct Selected {
    pub snapshot: Arc<Snapshot>,
    pub boards: Vec<BoardId>,
    /// The power state chosen; `None`: everything on
    pub power_state: Option<String>,
}

/// An item with the name to show for it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub item: ItemRef,
    /// `U1`, `U1.3`, or a net's name with all its members (`+3V3 = sensor/+3V3`)
    pub name: String,
}

/// Whether a net has its supply in the chosen power state
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "is")]
pub enum Supply {
    On,
    Off,
    Unknown {
        /// Why berc cannot tell (`what switches U3 is not known: ...`)
        reason: String,
    },
}

impl Selection {
    pub(super) fn new(scope: &Scope, loaded: Vec<(Arc<Snapshot>, Option<String>)>) -> Selection {
        let projects = loaded.into_iter().filter_map(|(snapshot, power_state)| {
            let count = match scope {
                Scope::Project(_) => snapshot.own_boards,
                _ => snapshot.design.boards.len(),
            };
            let boards = match scope {
                Scope::Board(item) => vec![snapshot.board_of(item)?],
                _ => (0..count).map(BoardId::from_index).collect(),
            };
            Some(Selected {
                snapshot,
                boards,
                power_state,
            })
        });
        Selection {
            projects: projects.collect(),
        }
    }

    /// The selected projects whose checks could not run, and why: their findings are not known
    pub fn not_checked(&self) -> Vec<(ProjectName, Arc<CheckError>)> {
        let failed = self.projects.iter().filter_map(|s| {
            let error = s.snapshot.run.as_ref().err()?;
            Some((s.snapshot.project.clone(), error.clone()))
        });
        failed.collect()
    }

    /// The selected project of an item, with the item's ids there
    fn find(&self, item: &ItemRef) -> Option<(&Selected, Subject)> {
        self.projects
            .iter()
            .find_map(|s| Some((s, s.snapshot.resolve(item)?)))
            .filter(|(s, subject)| s.boards.contains(&subject.board()))
    }
}

impl Selected {
    /// The circuits with a selected board, each with what a row needs of it
    fn circuits(&self) -> impl Iterator<Item = On<'_>> {
        self.snapshot
            .circuits
            .iter()
            .filter(|c| self.boards.iter().any(|b| c.has(*b)))
            .map(|c| self.on(c))
    }

    fn on<'s>(&'s self, circuit: &'s Circuit) -> On<'s> {
        On {
            selected: self,
            circuit,
        }
    }
}

/// A circuit of a selected project
#[derive(Clone, Copy)]
struct On<'s> {
    selected: &'s Selected,
    circuit: &'s Circuit,
}

impl On<'_> {
    /// The item behind an item of the circuit
    fn item(&self, subject: Subject) -> ItemRef {
        self.selected
            .snapshot
            .item(self.circuit.origin(subject))
            .expect("a circuit's items are those of the snapshot's design")
    }

    /// Whether the item behind an item of the circuit is on a selected board
    fn selects(&self, subject: Subject) -> bool {
        let board = self.circuit.origin(subject).board();
        self.selected.boards.contains(&board)
    }

    /// Whether a net is, in whole or in part, on a selected board
    fn selects_net(&self, net: NetId) -> bool {
        let mut members = self.circuit.members(net).iter();
        members.any(|(b, _)| self.selected.boards.contains(b))
    }

    fn part(&self, part: PartId) -> Named {
        let item = self.item(Subject::Part(self.circuit.board, part));
        let name = self.designator(part).to_owned();
        Named { item, name }
    }

    /// The designator on the part's own board
    fn designator(&self, part: PartId) -> &str {
        match self.circuit.origin(Subject::Part(self.circuit.board, part)) {
            Subject::Part(b, p) => {
                let board = self.selected.snapshot.design.board(b);
                &board.part(p).designator
            }
            _ => unreachable!("a part comes from a part"),
        }
    }

    fn pin(&self, pin: PinId) -> Named {
        let p = self.circuit.on().pin(pin);
        Named {
            item: self.item(Subject::Pin(self.circuit.board, pin)),
            name: format!("{}.{}", self.designator(p.part), p.number),
        }
    }

    fn net(&self, net: NetId) -> Named {
        Named {
            item: self.item(Subject::Net(self.circuit.board, net)),
            name: self.circuit.on().net(net).name.clone(),
        }
    }

    /// The level of a net in the chosen state; `None` for a net that is no rail and no power is known to reach
    fn level(&self, net: NetId) -> Option<Level> {
        let rail = self.circuit.analyses.power.is_rail(net);
        self.circuit
            .state(self.selected.power_state.as_deref())
            .and_then(|state| state.level(net))
            .or_else(|| rail.then_some(Level::Unknown))
    }

    /// [`On::level`] with the reason for an unknown one
    fn supply(&self, net: NetId) -> Option<Supply> {
        Some(match self.level(net)? {
            Level::On => Supply::On,
            Level::Off => Supply::Off,
            Level::Unknown => Supply::Unknown {
                reason: self.why_unknown(net),
            },
        })
    }

    /// Why it is not known whether a net is on: the first feed to it that may be on and is not known to be
    fn why_unknown(&self, net: NetId) -> String {
        let name = |net: NetId| &self.circuit.on().net(net).name;
        let unknown = |net: &NetId| self.level(*net) == Some(Level::Unknown);
        let feeds = self.circuit.analyses.power_states.feeds.iter();
        let live = feeds.filter(|f| f.to == net && self.level(f.from) != Some(Level::Off));
        for feed in live {
            let part = self.designator(feed.part);
            if unknown(&feed.from) {
                return format!("{part} feeds it from {}, itself unknown", name(feed.from));
            }
            match &feed.control.value {
                Control::Unknown => {
                    return format!("what switches {part} is not known: {}", feed.control.source);
                }
                Control::Rails { rails, .. } => {
                    if let Some(rail) = rails.iter().find(|r| unknown(r)) {
                        return format!("{} switches {part}, itself unknown", name(*rail));
                    }
                }
                Control::Always | Control::Never | Control::Driven { .. } => {}
            }
        }
        "no source is known to feed it".to_owned()
    }

    /// The class of a part in words; `None` when nothing tells it
    fn class(&self, part: PartId) -> Option<String> {
        let class = self.circuit.analyses.classes.get(part);
        (class != PartClass::Unknown).then(|| class.describe())
    }
}

/// A text of the schematic; `None` for an empty one and for KiCad's `~`
fn stated(text: &str) -> Option<String> {
    (!matches!(text.trim(), "" | "~")).then(|| text.to_owned())
}
