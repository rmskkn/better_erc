//! Why a net has its supply or not in a power state, and which states take it away.

use super::{Named, On};
use erc_analysis::power_states::{Cause, Control, Feed, Level, OffWhile, PowerState, Switched};
use erc_model::NetId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Whether a net has its supply in the chosen power state
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "is")]
pub enum Supply {
    On,
    Off {
        /// Why, in words (`J1 is absent`, `U1.12 (PA3) switches off U5.3 (EN)`)
        reason: String,
        /// What the reason comes from: a pin that switches, a part that is absent, a rail
        causes: Vec<Named>,
    },
    Unknown {
        /// Why berc cannot tell (`what switches U3 is not known: ...`)
        reason: String,
        /// The part or rail in doubt; empty when no source is known
        causes: Vec<Named>,
    },
}

/// How a rail that is on with everything on can be switched off
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "is")]
pub enum SwitchOff {
    /// In these power states, by name, the one that changes the fewest other rails first; never empty
    Possible { states: Vec<String> },
    /// In none, and why
    Impossible { reason: String },
}

/// A reason in words with the items it comes from
type Why = (String, Vec<Named>);

impl On<'_> {
    /// The chosen state
    fn state(&self) -> Option<&PowerState> {
        self.circuit.state(self.selected.power_state.as_deref())
    }

    /// The level of a net in a state; `None` for a net that is no rail and that power reaches in no state
    fn level_in(&self, state: &PowerState, net: NetId) -> Option<Level> {
        if self.circuit.analyses.power.is_rail(net) {
            return Some(state.level(net).unwrap_or(Level::Unknown));
        }
        // The analysis follows signals through series parts too, and has them off
        let live = |s: &PowerState| s.level(net).is_some_and(|level| level != Level::Off);
        let mut states = self.circuit.states().iter();
        states.any(live).then(|| state.level(net)).flatten()
    }

    /// The level of a net in the chosen state
    pub(super) fn level(&self, net: NetId) -> Option<Level> {
        self.level_in(self.state()?, net)
    }

    /// [`On::level`] with the reason for one that is not on
    pub(super) fn supply(&self, net: NetId) -> Option<Supply> {
        let state = self.state()?;
        Some(match self.level_in(state, net)? {
            Level::On => Supply::On,
            Level::Off => {
                let (reason, causes) = self.why_off(state, net);
                Supply::Off { reason, causes }
            }
            Level::Unknown => {
                let (reason, causes) = self.why_unknown(state, net);
                Supply::Unknown { reason, causes }
            }
        })
    }

    /// The states that switch a rail off
    pub(super) fn switch_off(&self, net: NetId) -> SwitchOff {
        let impossible = |reason| SwitchOff::Impossible { reason };
        let Some((all_on, others)) = self.circuit.states().split_first() else {
            return impossible("no power state is known".to_owned());
        };
        match self.level_in(all_on, net) {
            Some(Level::On) => {}
            Some(Level::Off) => {
                let why = self.why_off(all_on, net).0;
                return impossible(format!("it is off with everything on: {why}"));
            }
            Some(Level::Unknown) | None => return impossible(self.why_unknown(all_on, net).0),
        }
        let rails = &self.circuit.analyses.power.rails;
        let mut states: Vec<(usize, &str)> = others
            .iter()
            .filter(|s| s.is_off(net))
            .map(|s| {
                let changed = rails.keys().filter(|r| s.level(**r) != all_on.level(**r));
                (changed.count(), s.name.as_str())
            })
            .collect();
        if states.is_empty() {
            return impossible(if self.circuit.analyses.power.is_rail(net) {
                self.why_always(net)
            } else {
                "it is no rail, and the power states are those of rails".to_owned()
            });
        }
        states.sort_by_key(|(changed, _)| *changed);
        SwitchOff::Possible {
            states: states.into_iter().map(|(_, s)| s.to_owned()).collect(),
        }
    }

    fn feeds(&self) -> &[Feed] {
        &self.circuit.analyses.power_states.feeds
    }

    /// The nets a net's supply rests on, itself among them
    fn behind(&self, net: NetId) -> BTreeSet<NetId> {
        let mut behind = BTreeSet::from([net]);
        let mut open = vec![net];
        while let Some(net) = open.pop() {
            for feed in self.feeds().iter().filter(|f| f.to == net) {
                let before = self.circuit.analyses.power_states.rests_on(feed);
                open.extend(before.into_iter().filter(|n| behind.insert(*n)));
            }
        }
        behind
    }

    /// Why a net that is on stays on in every state
    fn why_always(&self, net: NetId) -> String {
        let behind = self.behind(net);
        let sources = self.circuit.analyses.power_states.sources.iter();
        let names: Vec<&str> = sources
            .filter(|s| !s.nets.is_disjoint(&behind))
            .map(|s| self.designator(s.part))
            .collect();
        match names.as_slice() {
            [] => "it is always fed".to_owned(),
            [one] => format!("it is always fed from {one}"),
            many => format!("no state takes away all of {}", many.join(", ")),
        }
    }

    /// Why a net is off in a state: what sets the state apart, else what holds it off with everything on
    fn why_off(&self, state: &PowerState, net: NetId) -> Why {
        if state.source.is_some() {
            let why = format!("the project file has it off in the state `{}`", state.name);
            return (why, Vec::new());
        }
        let resting = self.circuit.states().first();
        if !resting.is_some_and(|s| s.is_off(net)) {
            let behind = self.behind(net);
            let causes = state.causes.iter().copied();
            let causes: Vec<Cause> = causes.filter(|c| self.reaches(*c, &behind)).collect();
            if !causes.is_empty() {
                return self.explain(state, net, &behind, causes);
            }
        }
        self.held_off(state, net)
            .unwrap_or_else(|| ("no source feeds it".to_owned(), Vec::new()))
    }

    /// Whether a cause acts on one of the nets
    fn reaches(&self, cause: Cause, nets: &BTreeSet<NetId>) -> bool {
        let mut feeds = self.feeds().iter().filter(|f| nets.contains(&f.to));
        match cause {
            Cause::SwitchedOff(pin) => feeds.any(
                |f| matches!(&f.control.value, Control::Driven { driver, .. } if *driver == pin),
            ),
            Cause::Unclear(part) => feeds.any(|f| f.part == part),
            Cause::Absent(part) => {
                let mut sources = self.circuit.analyses.power_states.sources.iter();
                sources.any(|s| s.part == part && !s.nets.is_disjoint(nets))
            }
        }
    }

    /// The analysis's own words for causes that take `net` off
    fn explain(
        &self,
        state: &PowerState,
        net: NetId,
        behind: &BTreeSet<NetId>,
        causes: Vec<Cause>,
    ) -> Why {
        let mut switches = Vec::new();
        for feed in self.feeds().iter().filter(|f| behind.contains(&f.to)) {
            if let Control::Driven { driver, .. } = &feed.control.value {
                let switched = Switched {
                    part: feed.part,
                    enable: feed.enable,
                    driver: *driver,
                };
                if !switches.contains(&switched) {
                    switches.push(switched);
                }
            }
        }
        let items = causes.iter().map(|cause| match cause {
            Cause::SwitchedOff(pin) => self.pin(*pin),
            Cause::Absent(part) | Cause::Unclear(part) => self.part(*part),
        });
        let items = items.collect();
        let off = OffWhile {
            on: net,
            off: net,
            state: state.name.clone(),
            causes,
            switches,
        };
        (off.reason(self.circuit.on()), items)
    }

    /// The nearest feed that holds a net off whatever the state's causes
    fn held_off(&self, state: &PowerState, net: NetId) -> Option<Why> {
        let is_off = |net: NetId| state.level(net).unwrap_or(Level::Off) == Level::Off;
        let mut waits = None;
        let mut seen = BTreeSet::from([net]);
        let mut open = std::collections::VecDeque::from([net]);
        while let Some(net) = open.pop_front() {
            for feed in self.feeds().iter().filter(|f| f.to == net) {
                let part = self.designator(feed.part);
                let bias = feed.bias.as_ref().filter(|b| b.is_required);
                let lost = bias.and_then(|b| b.rails.iter().find(|r| is_off(**r)));
                if let Some(rail) = lost.filter(|_| !is_off(feed.from)) {
                    let rail = self.net(*rail);
                    let why = format!("{part} has no bias supply: {} is off", rail.name);
                    return Some((why, vec![rail]));
                }
                match &feed.control.value {
                    Control::Never => {
                        let item = feed
                            .enable
                            .map_or_else(|| self.part(feed.part), |p| self.pin(p));
                        let why = format!("{part} is held off: {}", rule(feed));
                        return Some((why, vec![item]));
                    }
                    Control::Rails {
                        rails,
                        inverted: true,
                    } if !rails.iter().any(|r| is_off(*r)) => {
                        let rails = self.nets(rails);
                        let names: Vec<&str> = rails.iter().map(|r| r.name.as_str()).collect();
                        let why = format!("{part} is off while {} is on", names.join(", "));
                        return Some((why, rails));
                    }
                    Control::Rails {
                        rails,
                        inverted: false,
                    } => {
                        let off: Vec<NetId> =
                            rails.iter().copied().filter(|r| is_off(*r)).collect();
                        if let (None, Some(rail)) = (&waits, off.first()) {
                            let rail = self.net(*rail);
                            let why = format!("{part} waits for {}, which is off", rail.name);
                            waits = Some((why, vec![rail]));
                        }
                        open.extend(off.into_iter().filter(|r| seen.insert(*r)));
                    }
                    Control::Driven { driver, .. } if !is_off(feed.from) => {
                        let causes = vec![Cause::SwitchedOff(*driver)];
                        return Some(self.explain(state, net, &BTreeSet::from([net]), causes));
                    }
                    _ => {}
                }
                if is_off(feed.from) && seen.insert(feed.from) {
                    open.push_back(feed.from);
                }
            }
        }
        // Nothing further back holds it off: the enables wait for each other, or no power gets there
        waits
    }

    /// Why it is not known whether a net is on: the first feed to it that may be on and is not known to be
    fn why_unknown(&self, state: &PowerState, net: NetId) -> Why {
        if state.source.is_some() {
            let why = format!(
                "the state `{}` of the project file does not say, and nothing in it decides",
                state.name
            );
            return (why, Vec::new());
        }
        let unknown = |net: NetId| state.level(net) == Some(Level::Unknown);
        let feeds = self.feeds().iter().filter(|f| f.to == net);
        for feed in feeds.filter(|f| state.level(f.from).is_some_and(|l| l != Level::Off)) {
            let part = self.designator(feed.part);
            if unknown(feed.from) {
                let from = self.net(feed.from);
                let why = format!("{part} feeds it from {}, itself unknown", from.name);
                return (why, vec![from]);
            }
            let mut bias = feed.bias.iter().flat_map(|b| &b.rails);
            if let Some(rail) = bias.find(|r| !state.is_on(**r)) {
                let rail = self.net(*rail);
                let why = format!(
                    "{part} also needs {}, which is not known to be on",
                    rail.name
                );
                return (why, vec![rail]);
            }
            match &feed.control.value {
                Control::Unknown => {
                    let why = format!("what switches {part} is not known: {}", rule(feed));
                    return (why, vec![self.part(feed.part)]);
                }
                Control::Rails { rails, .. } => {
                    if let Some(rail) = rails.iter().find(|r| unknown(**r)) {
                        let rail = self.net(*rail);
                        let why = format!("{} switches {part}, itself unknown", rail.name);
                        return (why, vec![rail]);
                    }
                }
                // A driver switches one way or the other, unless its part is off
                Control::Driven { driver, .. } => {
                    let driver = self.pin(*driver);
                    let why = format!("{} switches {part} and has no supply", driver.name);
                    return (why, vec![driver]);
                }
                Control::Always | Control::Never => {}
            }
        }
        ("no source is known to feed it".to_owned(), Vec::new())
    }
}

/// What the control of a feed rests on, in words
fn rule(feed: &Feed) -> String {
    feed.control.source.args().join(" ")
}
