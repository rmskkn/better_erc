//! States the project gives: what firmware or a person does that the schematic does not tell, such as sleep.
//!
//! Such a state says for some rails that they are off or at which voltage they are on, and nothing of the others. What
//! follows from it is worked out: a rail with no way to a supply but through rails that are off is off as well, and one
//! behind a link or a diode to a rail that is on is on. Everything else is unknown.

use super::evaluate::Levels;
use super::{Control, EVERYTHING_ON, Feed, Level, PowerState, PowerStates};
use crate::power_tree::{PowerTree, Span, VoltageBy};
use erc_model::{Board, NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// A power state as the project gives it
#[derive(Clone, Debug, PartialEq)]
pub struct GivenState {
    pub name: String,
    /// The nets without power
    pub off: BTreeSet<NetId>,
    /// The nets with power, at a voltage of their own. One at 0 V is off.
    pub volts: BTreeMap<NetId, Span>,
    /// Where the project gives it
    pub source: Provenance,
}

impl PowerStates {
    /// Adds the states the project gives. One with the name of a state read from the schematic takes its place; none
    /// takes that of [`EVERYTHING_ON`].
    pub fn give(&mut self, given: Vec<GivenState>, tree: &PowerTree, board: &Board) {
        let makers = makers(tree, board);
        for state in given.into_iter().filter(|s| s.name != EVERYTHING_ON) {
            let levels = self.given_levels(&state, &makers);
            let volts = passed_on(&state, &levels, tree);
            self.states.retain(|s| s.name != state.name);
            self.states.push(PowerState {
                name: state.name,
                causes: BTreeSet::new(),
                source: Some(state.source),
                levels,
                volts,
            });
        }
    }

    /// Power spread from what the state gives and from the sources, which may be present or not
    fn given_levels(&self, state: &GivenState, makers: &BTreeSet<PartId>) -> Levels {
        let known = self.states.iter().flat_map(|s| s.levels.keys());
        let mut levels: Levels = known.map(|net| (*net, Level::Off)).collect();
        let fed = self.sources.iter().flat_map(|s| &s.nets);
        levels.extend(fed.chain(&self.unclear).map(|net| (*net, Level::Unknown)));
        let mut stated: Levels = state.off.iter().map(|net| (*net, Level::Off)).collect();
        stated.extend(state.volts.iter().map(|(net, volts)| {
            let is_off = volts.min == 0.0 && volts.max == 0.0;
            (*net, if is_off { Level::Off } else { Level::On })
        }));
        levels.extend(&stated);
        // A level only rises, so this ends
        let mut is_changed = true;
        while is_changed {
            is_changed = false;
            for feed in self.feeds.iter().filter(|f| !stated.contains_key(&f.to)) {
                let level = given_level(feed, &levels, &stated, makers);
                if levels.get(&feed.to).is_none_or(|now| level > *now) {
                    levels.insert(feed.to, level);
                    is_changed = true;
                }
            }
        }
        levels
    }
}

/// The parts that make a supply or take one: whether they run is not known, though what feeds them is on
fn makers(tree: &PowerTree, board: &Board) -> BTreeSet<PartId> {
    let loads = tree
        .loads
        .values()
        .flatten()
        .map(|pin| board.pin(*pin).part);
    tree.converters
        .iter()
        .map(|c| c.part)
        .chain(loads)
        .collect()
}

/// What a feed brings its net in a state the project gives
fn given_level(feed: &Feed, levels: &Levels, stated: &Levels, makers: &BTreeSet<PartId>) -> Level {
    let level = |net: &NetId| levels.get(net).copied().unwrap_or(Level::Off);
    let is_off = match &feed.control.value {
        Control::Never => true,
        Control::Rails {
            rails,
            inverted: false,
        } => rails.iter().any(|net| level(net) == Level::Off),
        // Only what the state gives holds for good here: another level may still rise
        Control::Rails {
            rails,
            inverted: true,
        } => rails.iter().all(|net| stated.get(net) == Some(&Level::On)),
        Control::Always | Control::Driven { .. } | Control::Unknown => false,
    };
    let bias = feed.bias.as_ref().map_or(Level::On, |b| b.level(levels));
    if is_off || bias == Level::Off {
        return Level::Off;
    }
    let passes_on = feed.control.value == Control::Always && !makers.contains(&feed.part);
    level(&feed.from).min(if passes_on { Level::On } else { Level::Unknown })
}

/// The voltages the state gives, also of the rails that take theirs from one of them through a link or a load switch
fn passed_on(state: &GivenState, levels: &Levels, tree: &PowerTree) -> BTreeMap<NetId, Span> {
    let is_off = |net: &NetId| levels.get(net) == Some(&Level::Off);
    let mut volts = state.volts.clone();
    for net in tree.voltages.keys() {
        let mut seen = BTreeSet::new();
        let mut at = *net;
        while seen.insert(at) && !state.volts.contains_key(&at) {
            // A rail named `+3V3A` states 3.3 V itself, and still takes what the link in front of it brings
            let mut facts = tree.voltages.get(&at).into_iter().flat_map(|f| f.iter());
            let front = facts.find_map(|fact| match fact.value.1 {
                VoltageBy::Passed(from) => Some(from),
                _ => None,
            });
            match front {
                Some(from) => at = from,
                None => break,
            }
        }
        if let Some(span) = state.volts.get(&at) {
            volts.insert(*net, *span);
        }
    }
    volts.retain(|net, _| !is_off(net));
    volts
}
