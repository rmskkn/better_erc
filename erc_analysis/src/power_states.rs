//! Power states (NET-8): which rails can be off while others are on, and why, from the schematic alone.
//!
//! The power tree becomes a graph of [`Feed`]s: a converter, load switch, transistor, diode or passive link that
//! brings a net up from another one, on a condition ([`Control`]). Power enters at the [`PowerSource`]s, the
//! connectors and batteries. A [`PowerState`] says for each net whether it is on when some sources are absent and
//! some switches are off.
//!
//! A feed goes the way the design means it to. What a part leaks backwards while a rail is off (the body diode of a
//! switch, the inductor and diode of a disabled boost) is no feed: that current is what the backfeed checks look for,
//! on a rail that counts as off.
//!
//! What no source states stays [`Level::Unknown`]: a rail without a known origin, an enable nothing is known to set, a
//! supply selected by an analog switch. An answer that rests on one is assumed.
//!
//! The project can add states the schematic does not tell, such as sleep ([`GivenState`]), with the voltages the rails
//! have in them.

mod control;
mod evaluate;
mod given;
mod network;
#[cfg(test)]
mod tests;

use crate::class::PartClasses;
use crate::conduction::Conduction;
use crate::feed::{Feeds, SourceKind};
use crate::pins::Pins;
use crate::power::Power;
use crate::power_tree::{PowerTree, Span};
use erc_model::{Board, Fact, NetId, PartId, PinId, Provenance, View};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub use given::GivenState;

/// The name of the state with every source present and every switch on
pub const EVERYTHING_ON: &str = "everything on";

/// Whether a net has its supply, the least certain in the middle
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    Off,
    Unknown,
    On,
}

/// A connector or battery that brings power onto the board: present or not by itself
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSource {
    pub part: PartId,
    /// [`SourceKind::Connector`] or [`SourceKind::Battery`]
    pub kind: SourceKind,
    /// The rails it brings, together
    pub nets: BTreeSet<NetId>,
}

/// When a feed passes power
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Always,
    /// Held off for good, such as an enable tied to ground
    Never,
    /// While all of these rails are on, or `inverted`: while not all are
    Rails {
        rails: BTreeSet<NetId>,
        inverted: bool,
    },
    /// While `driver` holds its line high, or low for `high: false`. Feeds with one driver switch together. The driver
    /// is a pin of an MCU, another IC, a connector or a switch.
    Driven {
        driver: PinId,
        high: bool,
        /// The other pins that drive the same line
        others: BTreeSet<PinId>,
        /// What the pulls on the line make of it while no driver has a supply; `None` when that is not known. Never
        /// `Driven` nor `Unknown`.
        idle: Option<Box<Control>>,
    },
    /// The rule of the fact says what is not known
    Unknown,
}

/// The supplies a part needs beside the one it passes on, such as the `VBIAS` of a load switch
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bias {
    pub rails: BTreeSet<NetId>,
    /// Without them the part passes nothing; else it is not known what it does
    pub is_required: bool,
}

/// A part that brings a net up from another one
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feed {
    pub part: PartId,
    pub from: NetId,
    pub to: NetId,
    /// The pin that switches it: an enable, a gate or a base
    pub enable: Option<PinId>,
    pub bias: Option<Bias>,
    pub control: Fact<Control>,
}

/// What sets a state apart from everything on
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cause {
    /// The feeds this pin drives are switched off
    SwitchedOff(PinId),
    /// This connector is unplugged, this battery empty or removed
    Absent(PartId),
    /// The feeds through this part may be off: what controls them is not known
    Unclear(PartId),
}

/// One combination of sources and switches
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PowerState {
    /// `everything on`, `+3V3_GPS off`, `J1 absent`, `only BT1`, or the project's own name for it
    pub name: String,
    /// Empty for everything on and for a state the project gives
    pub causes: BTreeSet<Cause>,
    /// Where the project gives the state; `None` for one read from the schematic
    pub source: Option<Provenance>,
    /// Of every net power reaches in some state, and of every rail
    levels: BTreeMap<NetId, Level>,
    /// The voltages the project gives for this state, and those of the rails they are passed on to
    volts: BTreeMap<NetId, Span>,
}

impl PowerState {
    /// Whether a net has its supply in this state; `None` for a net no power is known to reach that is no rail
    pub fn level(&self, net: NetId) -> Option<Level> {
        self.levels.get(&net).copied()
    }

    pub fn is_on(&self, net: NetId) -> bool {
        self.level(net) == Some(Level::On)
    }

    pub fn is_off(&self, net: NetId) -> bool {
        self.level(net) == Some(Level::Off)
    }

    /// The voltage of a net where this state gives one; `None` where nothing says that it differs from the one with
    /// everything on
    pub fn voltage(&self, net: NetId) -> Option<Span> {
        self.volts.get(&net).copied()
    }
}

/// Why one rail is off while another is on
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffWhile {
    /// The rail that is on
    pub on: NetId,
    /// The rail that is off
    pub off: NetId,
    /// The name of the state it happens in
    pub state: String,
    /// The fewest causes that do it
    pub causes: Vec<Cause>,
    /// The parts the causes switch off
    pub switches: Vec<Switched>,
}

/// A part that a driver switches off
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switched {
    pub part: PartId,
    /// Its enable, gate or base
    pub enable: Option<PinId>,
    /// The pin that drives it
    pub driver: PinId,
}

impl OffWhile {
    /// The reason as a phrase that follows "off when": `U1.12 (PA3) switches off U5.3 (EN)`, `J1 is absent`
    pub fn reason(&self, board: &Board) -> String {
        if self.causes.is_empty() && self.state != EVERYTHING_ON {
            return format!(
                "the product is in the state `{}` of the project file",
                self.state
            );
        }
        // On only while another supply is absent
        if self.causes.is_empty() {
            return "every supply is present".to_owned();
        }
        let name = |part: PartId| board.part(part).designator.as_str();
        let phrases: Vec<String> = self
            .causes
            .iter()
            .map(|cause| match cause {
                Cause::SwitchedOff(driver) => {
                    // A switch in the supply itself is its own driver
                    let own = board.pin(*driver).part;
                    let switched: Vec<String> = self
                        .switches
                        .iter()
                        .filter(|s| s.driver == *driver && s.part != own)
                        .map(|s| match s.enable {
                            Some(pin) => pin_label(board, pin),
                            None => name(s.part).to_owned(),
                        })
                        .collect();
                    if switched.is_empty() {
                        format!("{} is open", name(own))
                    } else {
                        let driver = pin_label(board, *driver);
                        format!("{driver} switches off {}", switched.join(", "))
                    }
                }
                Cause::Absent(part) => format!("{} is absent", name(*part)),
                Cause::Unclear(part) => format!("{} is off, if it can be", name(*part)),
            })
            .collect();
        phrases.join(" and ")
    }

    /// The parts [`OffWhile::reason`] names, for a finding's related parts
    pub fn parts(&self, board: &Board) -> BTreeSet<PartId> {
        self.causes
            .iter()
            .map(|cause| match cause {
                Cause::SwitchedOff(pin) => board.pin(*pin).part,
                Cause::Absent(part) | Cause::Unclear(part) => *part,
            })
            .chain(self.switches.iter().map(|s| s.part))
            .collect()
    }

    /// The pins [`OffWhile::reason`] names, for a finding's related pins
    pub fn pins(&self) -> BTreeSet<PinId> {
        self.causes
            .iter()
            .filter_map(|cause| match cause {
                Cause::SwitchedOff(pin) => Some(*pin),
                Cause::Absent(_) | Cause::Unclear(_) => None,
            })
            .chain(self.switches.iter().filter_map(|s| s.enable))
            .collect()
    }
}

/// The power states of a board as one variant mounts it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerStates {
    pub sources: Vec<PowerSource>,
    pub feeds: Vec<Feed>,
    /// Everything on first, then each switched supply off, each source absent, and each source alone. A state that
    /// takes no rail off is left out. The states the project gives come last.
    pub states: Vec<PowerState>,
    /// The states that change no rail, only nets behind a transistor or switch such as the supply of pull-ups
    minor: Vec<PowerState>,
    /// The states with each part of unknown control off and the others on: what may be
    possible: Vec<PowerState>,
    /// The nets that may take power no feed shows: rails without a known origin, a transformer's secondary
    unclear: BTreeSet<NetId>,
    /// The level each driver has with everything on
    usual: BTreeMap<PinId, bool>,
    /// The supplies of the part of each driver, where all of them are followed back to a source
    supplies: BTreeMap<PinId, BTreeSet<NetId>>,
}

/// The analyses the states are read from
#[derive(Clone, Copy)]
struct Sources<'a> {
    view: View<'a>,
    classes: &'a PartClasses,
    power: &'a Power,
    feeds: &'a Feeds,
    pins: &'a Pins,
    tree: &'a PowerTree,
    conduction: &'a Conduction,
}

impl PowerStates {
    pub fn of(
        view: View,
        classes: &PartClasses,
        power: &Power,
        feeds: &Feeds,
        pins: &Pins,
        tree: &PowerTree,
        conduction: &Conduction,
    ) -> PowerStates {
        let src = Sources {
            view,
            classes,
            power,
            feeds,
            pins,
            tree,
            conduction,
        };
        let mut out = network::build(src);
        out.derive_states(view.board, power);
        out
    }

    /// Whether the supply of a net is followed back to a source that can bring it up
    pub fn has_origin(&self, net: NetId) -> bool {
        let mut all = self.states.iter().chain(&self.minor).chain(&self.possible);
        !self.unclear.contains(&net) && all.any(|s| s.is_on(net))
    }

    /// The shortest reason for `off` to be off while `on` is on. `None` when that cannot happen, as far as the
    /// schematic says, and when the supply of either is not followed back to a source ([`PowerStates::has_origin`]).
    /// A state the project gives needs no such source, and answers where the schematic has no certain reason.
    ///
    /// The fact is assumed when the answer rests on a control nothing states: a check that needs certainty skips it by
    /// [`Provenance::is_estimate`], another one hands the fact's source to its finding.
    pub fn off_while(&self, off: NetId, on: NetId) -> Option<Fact<OffWhile>> {
        if off == on {
            return None;
        }
        let is_followed = self.has_origin(off) && self.has_origin(on);
        let holds = |s: &&PowerState| s.is_on(on) && s.is_off(off);
        let mut derived = self.states.iter().filter(|s| s.source.is_none());
        let derived = derived
            .find(holds)
            .or_else(|| self.minor.iter().find(holds));
        if let Some(state) = derived.filter(|_| is_followed) {
            return Some(self.explained(state, off, on, false));
        }
        for state in self.states.iter().filter(holds) {
            if let Some(source) = &state.source {
                let value = OffWhile {
                    on,
                    off,
                    state: state.name.clone(),
                    causes: Vec::new(),
                    switches: Vec::new(),
                };
                return Some(Fact::new(value, source.clone()));
            }
        }
        if !is_followed {
            return None;
        }
        let state = self.possible.iter().find(holds)?;
        Some(self.explained(state, off, on, true))
    }

    /// Whether `rail` is on only while `other` is: the order the board enforces between two supplies. `false` when the
    /// supply of either is not followed back to a source.
    pub fn needs(&self, rail: NetId, other: NetId) -> bool {
        self.has_origin(rail) && self.has_origin(other) && self.off_while(other, rail).is_none()
    }

    /// The feeds whose driver alone takes a net off, in feed order: how firmware or a user switches this supply
    pub fn switches(&self, net: NetId) -> Vec<&Feed> {
        let drivers: BTreeSet<PinId> = self
            .states
            .iter()
            .chain(&self.minor)
            .filter(|s| s.is_off(net))
            .filter_map(|s| {
                let mut causes = s.causes.iter();
                match (causes.next(), causes.next()) {
                    (Some(Cause::SwitchedOff(pin)), None) => Some(*pin),
                    _ => None,
                }
            })
            .collect();
        let behind = self.behind(net);
        self.feeds
            .iter()
            .enumerate()
            .filter(|(i, feed)| {
                matches!(&feed.control.value, Control::Driven { driver, .. }
                    if drivers.contains(driver) && behind.contains(i))
            })
            .map(|(_, feed)| feed)
            .collect()
    }

    /// The parts without any supply in a state: those with supply pins, all of them on nets that are off
    pub fn unpowered(
        &self,
        state: &PowerState,
        tree: &PowerTree,
        board: &Board,
    ) -> BTreeSet<PartId> {
        let mut powered: BTreeMap<PartId, bool> = BTreeMap::new();
        for (net, pins) in &tree.loads {
            for pin in pins {
                *powered.entry(board.pin(*pin).part).or_default() |= !state.is_off(*net);
            }
        }
        powered
            .into_iter()
            .filter(|(_, on)| !on)
            .map(|(part, _)| part)
            .collect()
    }

    /// The nets a feed needs: what it passes on, its bias, and what sets its control
    pub fn rests_on(&self, feed: &Feed) -> BTreeSet<NetId> {
        let mut nets = BTreeSet::from([feed.from]);
        nets.extend(feed.bias.iter().flat_map(|b| &b.rails));
        let mut control = Some(&feed.control.value);
        while let Some(now) = control.take() {
            match now {
                Control::Rails { rails, .. } => nets.extend(rails),
                Control::Driven { driver, idle, .. } => {
                    nets.extend(self.supplies.get(driver).into_iter().flatten());
                    control = idle.as_deref();
                }
                Control::Always | Control::Never | Control::Unknown => {}
            }
        }
        nets
    }

    /// The feeds a net's supply may come through, by index
    fn behind(&self, net: NetId) -> BTreeSet<usize> {
        let mut nets = BTreeSet::from([net]);
        let mut open = vec![net];
        let mut out = BTreeSet::new();
        while let Some(net) = open.pop() {
            for (i, feed) in self.feeds.iter().enumerate().filter(|(_, f)| f.to == net) {
                out.insert(i);
                for next in self.rests_on(feed) {
                    if nets.insert(next) {
                        open.push(next);
                    }
                }
            }
        }
        out
    }

    /// The answer of a state with the causes it can do without left out
    fn explained(&self, state: &PowerState, off: NetId, on: NetId, guess: bool) -> Fact<OffWhile> {
        let mut causes = state.causes.clone();
        for cause in &state.causes {
            let mut fewer = causes.clone();
            fewer.remove(cause);
            let levels = self.levels(&fewer, guess);
            let at = |net: NetId| levels.get(&net).copied();
            if at(off) == Some(Level::Off) && at(on) == Some(Level::On) {
                causes = fewer;
            }
        }
        let behind = self.behind(off);
        let levels = self.levels(&causes, guess);
        let mut estimate = guess;
        let mut switches: Vec<Switched> = Vec::new();
        // A state without a cause: the rail is on only while its driver is at the other level
        let resting = causes.is_empty();
        let mut named = causes.clone();
        for feed in behind.iter().map(|i| &self.feeds[*i]) {
            if self.condition(feed, &levels, &levels, &causes, guess) != Level::Off {
                continue;
            }
            estimate |= feed.control.source.is_estimate();
            let Control::Driven { driver, .. } = &feed.control.value else {
                continue;
            };
            let cause = Cause::SwitchedOff(*driver);
            if !resting && !causes.contains(&cause) {
                continue;
            }
            named.insert(cause);
            let switched = Switched {
                part: feed.part,
                enable: feed.enable,
                driver: *driver,
            };
            if !switches.contains(&switched) {
                switches.push(switched);
            }
        }
        // What both rails rest on is no doubt about the one being on without the other
        estimate |= self
            .way(on, state, guess)
            .into_iter()
            .any(|i| !behind.contains(&i) && self.feeds[i].control.source.is_estimate());
        let value = OffWhile {
            on,
            off,
            state: state.name.clone(),
            causes: named.into_iter().collect(),
            switches,
        };
        let rule = format!("power state `{}`", state.name);
        Fact::new(
            value,
            if estimate {
                Provenance::Assumed { rule }
            } else {
                Provenance::Derived { rule }
            },
        )
    }

    /// The feeds that are on, back from a net to a source, by the fewest parts
    fn way(&self, net: NetId, state: &PowerState, guess: bool) -> Vec<usize> {
        let present = |net: NetId| {
            self.sources
                .iter()
                .any(|s| s.nets.contains(&net) && !state.causes.contains(&Cause::Absent(s.part)))
        };
        let mut seen = BTreeSet::from([net]);
        let mut open = VecDeque::from([(net, Vec::new())]);
        while let Some((net, way)) = open.pop_front() {
            if present(net) {
                return way;
            }
            for (i, feed) in self.feeds.iter().enumerate() {
                if feed.to == net
                    && state.is_on(feed.from)
                    && self.condition(feed, &state.levels, &state.levels, &state.causes, guess)
                        == Level::On
                    && seen.insert(feed.from)
                {
                    let mut longer = way.clone();
                    longer.push(i);
                    open.push_back((feed.from, longer));
                }
            }
        }
        Vec::new()
    }
}

/// A pin with its name, when it has one: `U1.12 (PA3)`
fn pin_label(board: &Board, pin: PinId) -> String {
    let p = board.pin(pin);
    if p.name.is_empty() || p.name == "~" || p.name == p.number {
        board.pin_name(pin)
    } else {
        format!("{} ({})", board.pin_name(pin), p.name)
    }
}
