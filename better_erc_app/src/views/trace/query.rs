//! What the view asks, as plain data with the names to show: the way of a signal from a net or a pin to its ends, and
//! the nets and pins a trace can start from.

use super::follow;
use crate::session::Query;
use better_erc::model::{BoardId, NetId, PinId, Subject, natural_cmp};
use better_erc::workspace::query::{Named, Selected, Supply};
use better_erc::workspace::{Circuit, ItemRef, Selection};

/// The most starts a search lists before the person asks for all
pub const FOUND_MAX: usize = 100;

/// Follows the signal of a net or a pin through the parts that pass it
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TraceQuery {
    /// The net or pin to start from; `None` before the person selected one
    pub start: Option<ItemRef>,
    /// The most parts on a way before it stops
    pub parts_max: usize,
    /// The nets to go on from where a limit stopped the trace, in the order they were asked for
    pub further: Vec<ItemRef>,
}

/// The answer to a [`TraceQuery`]
#[derive(Clone, Debug, PartialEq)]
pub enum Traced {
    /// Nothing is selected that a signal starts from
    NoStart,
    /// The start is not in the open designs, or is neither a net nor a pin
    Gone,
    /// The start, a pin on no net
    NotConnected(String),
    /// The start is this rail or ground: it feeds parts and carries no signal
    Power(String),
    Trace(Box<Trace>),
}

/// The nets a signal runs over and the parts between them; the first net is the start's
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    /// The pin it starts from, when it is one
    pub start: Option<End>,
    /// The boards it touches, by name, in the order it reaches them
    pub boards: Vec<String>,
    pub wires: Vec<Wire>,
    pub steps: Vec<Step>,
}

/// A net on one board
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub net: Named,
    /// The net with all its members on other boards, to select it
    pub members: Vec<ItemRef>,
    /// The place in [`Trace::boards`]
    pub board: usize,
    /// How many parts are between it and where the trace starts or was told to go on
    pub depth: usize,
    /// What hangs at the net and passes no signal on
    pub sides: Vec<Side>,
    pub ends: Vec<End>,
    /// How many parts it goes on through that a limit left out
    pub left: usize,
}

/// A part at a net that passes the signal nowhere: a pull, a capacitor, a clamp
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    /// The parts with their values: one, or the resistors of a divider
    pub parts: Vec<(Named, Option<String>)>,
    /// What it does to the net (`pull-up to`), before the name of what is at its other end
    pub does: String,
    /// The rail, ground or net at its other end
    pub to: Option<Rail>,
}

/// A net with its voltage and whether it is on
#[derive(Clone, Debug, PartialEq)]
pub struct Rail {
    pub name: String,
    /// `None` for a rail whose voltage no source states, and for a signal
    pub volts: Option<f64>,
    pub is_rail: bool,
    /// `None` for a ground and for a signal
    pub supply: Option<Supply>,
}

/// Where the signal goes from one wire to another
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Places in [`Trace::wires`]
    pub from: usize,
    pub to: usize,
    pub way: Way,
}

/// What joins two wires
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Part(Through),
    /// Two mated connectors, the one at [`Step::from`] first
    Mated(Contact, Contact),
}

/// A part the signal passes
#[derive(Clone, Debug, PartialEq)]
pub struct Through {
    pub part: Named,
    /// The numbers of its pins at [`Step::from`] and [`Step::to`]
    pub pins: (String, String),
    /// Whether it has other pins than these two
    pub has_more_pins: bool,
    /// Its class in words
    pub class: Option<String>,
    pub value: Option<String>,
    pub effect: Effect,
    /// The rails that supply it
    pub rails: Vec<Rail>,
}

/// What a part does to the signal
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// In series; its value says the rest
    Series,
    /// Joins both nets
    Joins,
    /// Passes changes, holds DC back
    AcOnly,
    /// Conducts one way: along the trace or against it
    OneWay { along: bool },
    /// Passes while the net of this name lets it
    SwitchedBy(String),
    /// Passes while the switch is in this position
    Switch,
    /// From the volts of one side to those of the other; `None` when not known
    Level(Option<f64>, Option<f64>),
    /// Passes the signal and no current
    Isolates,
}

/// A connector's pins on a wire
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub part: Named,
    pub value: Option<String>,
    pub pins: Vec<String>,
}

/// A pin the signal ends at
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    /// The pin, or the first of a part's equal pins
    pub pin: Named,
    /// The designator and the pin numbers
    pub title: String,
    pub class: Option<String>,
    pub value: Option<String>,
    /// The pin's name or function
    pub function: Option<String>,
    pub direction: Option<Direction>,
    pub supply: EndSupply,
}

/// The supply of the part at an end
#[derive(Clone, Debug, PartialEq)]
pub enum EndSupply {
    /// The part has none: a connector, a passive
    None,
    Rail(Rail),
    /// Not known, and why
    Unknown(String),
}

/// Which way a pin and its net carry a signal, seen from the part
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Input,
    Output,
    OpenDrain,
    OpenSource,
    ThreeState,
    Both,
}

impl Query for TraceQuery {
    type Answer = Traced;

    fn run(&self, on: &Selection) -> Traced {
        follow::trace(self, on)
    }
}

/// Finds the nets and pins that a text names, to start a trace from one
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FindQuery {
    /// Words that all have to be in a net's name (`scl`), or in a pin's part, number and name (`U3.14`, `u3 sda`)
    pub text: String,
    /// Lists more than [`FOUND_MAX`]
    pub all: bool,
}

/// The answer to a [`FindQuery`]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The signals first, then what no trace starts from; the best match first in each
    pub starts: Vec<Start>,
    /// How many more match
    pub left: usize,
}

/// A net or pin of a search
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub item: ItemRef,
    /// What to select with it: a net with its members on other boards
    pub items: Vec<ItemRef>,
    /// `/SCL`, `U3.14 SDA`
    pub title: String,
    /// The net of a pin
    pub net: Option<String>,
    /// The board, when several are open
    pub board: Option<String>,
    /// Why no trace starts there
    pub why_not: Option<&'static str>,
}

const SUPPLY: &str = "A supply feeds parts and carries no signal.";
const OPEN: &str = "The pin is on no net, so no signal leaves it.";
const NOT_ANALYSED: &str = "berc has no analysis of its board, so it cannot follow the signal.";

/// How well a name matches: the least is the best
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Whole,
    Begins,
    Has,
}

/// The worst match of the words, each by the name it matches best; `None` when a word is in no name
fn matched(words: &[String], names: &[&str]) -> Option<Match> {
    let names: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let mut worst = Match::Whole;
    for word in words {
        let best = names.iter().filter_map(|name| {
            if name == word {
                Some(Match::Whole)
            } else if name.starts_with(word.as_str()) {
                Some(Match::Begins)
            } else {
                name.contains(word.as_str()).then_some(Match::Has)
            }
        });
        worst = worst.max(best.min()?);
    }
    Some(worst)
}

impl Query for FindQuery {
    type Answer = Found;

    fn run(&self, on: &Selection) -> Found {
        let words = self.text.to_lowercase();
        let words: Vec<String> = words.split_whitespace().map(str::to_owned).collect();
        let boards = on.projects.iter().map(|s| s.boards.len()).sum::<usize>();
        let mut found: Vec<(Match, Start)> = Vec::new();
        for selected in &on.projects {
            for board in &selected.boards {
                let on = OnBoard::new(selected, *board, boards > 1);
                on.nets(&words, &mut found);
                on.pins(&words, &mut found);
            }
        }
        // Stable, so that the nets of a board stay before its pins where the names are equal
        found.sort_by(|(a, one), (b, other)| {
            let is_off = |s: &Start| s.why_not.is_some();
            (is_off(one), a, one.net.is_some())
                .cmp(&(is_off(other), b, other.net.is_some()))
                .then_with(|| natural_cmp(&one.title, &other.title))
        });
        let left = match self.all {
            true => 0,
            false => found.len().saturating_sub(FOUND_MAX),
        };
        found.truncate(found.len() - left);
        Found {
            starts: found.into_iter().map(|(_, start)| start).collect(),
            left,
        }
    }
}

/// A board searched
struct OnBoard<'a> {
    selected: &'a Selected,
    board: BoardId,
    circuit: Option<&'a Circuit>,
    /// Its name, when it has to be told from others
    name: Option<String>,
}

impl<'a> OnBoard<'a> {
    fn new(selected: &'a Selected, board: BoardId, is_named: bool) -> OnBoard<'a> {
        let snapshot = &selected.snapshot;
        let project = snapshot.project.to_string();
        let name = &snapshot.design.board(board).name;
        let name = match *name == project {
            true => project,
            false => format!("{project}/{name}"),
        };
        OnBoard {
            selected,
            board,
            circuit: snapshot.circuit(board),
            name: is_named.then_some(name),
        }
    }

    fn nets(&self, words: &[String], found: &mut Vec<(Match, Start)>) {
        let snapshot = &self.selected.snapshot;
        for (at, net) in snapshot.design.board(self.board).nets.iter().enumerate() {
            let last = net.name.rsplit('/').next().unwrap_or(&net.name);
            let Some(rank) = matched(words, &[&net.name, last]) else {
                continue;
            };
            let id = NetId::from_index(at);
            let Some(item) = snapshot.item(Subject::Net(self.board, id)) else {
                continue;
            };
            let joined = self.circuit.and_then(|c| Some((c, c.net(self.board, id)?)));
            let members = joined.iter().flat_map(|(c, net)| c.members(*net));
            let members = members.filter_map(|(b, n)| snapshot.item(Subject::Net(*b, *n)));
            let mut items: Vec<ItemRef> = members.collect();
            if items.is_empty() {
                items.push(item.clone());
            }
            let start = Start {
                item,
                items,
                title: net.name.clone(),
                net: None,
                board: self.name.clone(),
                why_not: self.why_not(id),
            };
            found.push((rank, start));
        }
    }

    fn pins(&self, words: &[String], found: &mut Vec<(Match, Start)>) {
        let snapshot = &self.selected.snapshot;
        let board = snapshot.design.board(self.board);
        for (at, pin) in board.pins.iter().enumerate() {
            let part = &board.part(pin.part).designator;
            let name = format!("{part}.{}", pin.number);
            // KiCad writes `~` for a pin without a name
            let function = Some(pin.name.trim()).filter(|n| !matches!(*n, "" | "~"));
            let Some(rank) = matched(words, &[&name, part, function.unwrap_or_default()]) else {
                continue;
            };
            let id = PinId::from_index(at);
            let Some(item) = snapshot.item(Subject::Pin(self.board, id)) else {
                continue;
            };
            let start = Start {
                items: vec![item.clone()],
                item,
                title: match function {
                    Some(function) => format!("{name} {function}"),
                    None => name,
                },
                net: pin.net.map(|n| board.net(n).name.clone()),
                board: self.name.clone(),
                why_not: pin.net.map_or(Some(OPEN), |n| self.why_not(n)),
            };
            found.push((rank, start));
        }
    }

    /// Why no trace starts at the net
    fn why_not(&self, net: NetId) -> Option<&'static str> {
        let joined = self
            .circuit
            .and_then(|c| Some((c, c.net(self.board, net)?)));
        match joined {
            None => Some(NOT_ANALYSED),
            Some((circuit, net)) => circuit.analyses.power.is_power_net(net).then_some(SUPPLY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(text: &str, names: &[&str]) -> Option<Match> {
        let words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        matched(&words, names)
    }

    #[test]
    fn a_part_matches_all_its_pins_whole_and_others_less() {
        let pin = |part, number| {
            let name = format!("{part}.{number}");
            rank("u3", &[&name, part, "SDA"])
        };
        assert_eq!(pin("U3", "14"), Some(Match::Whole));
        assert_eq!(pin("U30", "1"), Some(Match::Begins));
        assert_eq!(pin("U1", "3"), None);
        assert_eq!(rank("u3", &["/CPU_3U3", "CPU_3U3"]), Some(Match::Has));
    }

    #[test]
    fn every_word_has_to_match() {
        let names = ["U3.14", "U3", "SDA"];
        assert_eq!(rank("u3 sda", &names), Some(Match::Whole));
        assert_eq!(rank("u3 sd", &names), Some(Match::Begins));
        assert_eq!(rank("u3 scl", &names), None);
        assert_eq!(rank("", &names), Some(Match::Whole));
    }
}
