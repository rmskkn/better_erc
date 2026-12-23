//! What the view asks: the way of a signal from a net or a pin to its ends, as plain data with the names to show.

use super::follow;
use crate::session::Query;
use better_erc::workspace::query::{Named, Supply};
use better_erc::workspace::{ItemRef, Selection};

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
