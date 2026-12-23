//! Which nets are on in a state, and the states worth a look.

use super::{Bias, Cause, Control, EVERYTHING_ON, Feed, Level, PowerState, PowerStates};
use crate::power::Power;
use erc_model::{Board, NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// How often the rails are worked out again when a feed is on while a rail is off
const ROUNDS_MAX: usize = 8;

pub(super) type Levels = BTreeMap<NetId, Level>;

/// Whether a control that no pin drives lets power pass
fn passes(control: &Control, levels: &Levels, before: &Levels) -> Level {
    match control {
        Control::Always => Level::On,
        Control::Never => Level::Off,
        Control::Rails { rails, inverted } => {
            let from = if *inverted { before } else { levels };
            let level = |net: &NetId| from.get(net).copied().unwrap_or(Level::Off);
            let all = rails.iter().map(level).min().unwrap_or(Level::Unknown);
            match (all, inverted) {
                (level, false) => level,
                (Level::On, true) => Level::Off,
                (Level::Unknown, true) => Level::Unknown,
                (Level::Off, true) => Level::On,
            }
        }
        Control::Driven { .. } | Control::Unknown => Level::Unknown,
    }
}

/// A level with the unknown taken as on
fn known(level: Level) -> Level {
    match level {
        Level::Unknown => Level::On,
        level => level,
    }
}

impl Bias {
    /// What the bias rails let the part do
    pub(super) fn level(&self, levels: &Levels) -> Level {
        let level = |net: &NetId| levels.get(net).copied().unwrap_or(Level::Off);
        match self.rails.iter().map(level).min() {
            None | Some(Level::On) => Level::On,
            Some(Level::Off) if self.is_required => Level::Off,
            Some(Level::Off | Level::Unknown) => Level::Unknown,
        }
    }
}

impl PowerStates {
    /// The level of every net power may reach, with `causes` in effect. `guess` takes everything unknown as on, but
    /// for the parts the causes name.
    pub(super) fn levels(&self, causes: &BTreeSet<Cause>, guess: bool) -> Levels {
        let mut before = Levels::new();
        for _ in 0..ROUNDS_MAX {
            let now = self.settle(causes, guess, &before);
            if now == before {
                return now;
            }
            before = now;
        }
        // Rails that switch each other off: no state holds
        let after = self.settle(causes, guess, &before);
        after
            .into_iter()
            .map(|(net, level)| {
                let same = before.get(&net) == Some(&level);
                (net, if same { level } else { Level::Unknown })
            })
            .collect()
    }

    /// Power spread from the sources through the feeds until nothing changes. A feed that is on while a rail is off
    /// goes by that rail's level in `before`.
    fn settle(&self, causes: &BTreeSet<Cause>, guess: bool, before: &Levels) -> Levels {
        let mut levels: Levels = self
            .feeds
            .iter()
            .flat_map(|f| [f.from, f.to])
            .map(|net| (net, Level::Off))
            .collect();
        let unclear = if guess { Level::On } else { Level::Unknown };
        levels.extend(self.unclear.iter().map(|net| (*net, unclear)));
        for source in &self.sources {
            let present = !causes.contains(&Cause::Absent(source.part));
            for net in &source.nets {
                let level = levels.entry(*net).or_insert(Level::Off);
                if present {
                    *level = Level::On;
                }
            }
        }
        // The feeds to look at again when a net comes up
        let mut waiting: BTreeMap<NetId, Vec<&Feed>> = BTreeMap::new();
        for feed in &self.feeds {
            waiting.entry(feed.from).or_default().push(feed);
            let control = match &feed.control.value {
                Control::Driven { idle, .. } => idle.as_deref(),
                control => Some(control),
            };
            if let Some(Control::Rails {
                rails,
                inverted: false,
            }) = control
            {
                for rail in rails.iter().filter(|r| **r != feed.from) {
                    waiting.entry(*rail).or_default().push(feed);
                }
            }
            for rail in feed.bias.iter().flat_map(|b| &b.rails) {
                waiting.entry(*rail).or_default().push(feed);
            }
        }
        let live = levels.iter().filter(|(_, level)| **level > Level::Off);
        let mut open: Vec<NetId> = live.map(|(net, _)| *net).collect();
        while let Some(net) = open.pop() {
            for feed in waiting.get(&net).into_iter().flatten() {
                let from = levels.get(&feed.from).copied().unwrap_or(Level::Off);
                let to = levels.get(&feed.to).copied().unwrap_or(Level::Off);
                if from <= to {
                    continue;
                }
                let level = from.min(self.condition(feed, &levels, before, causes, guess));
                if level > to {
                    levels.insert(feed.to, level);
                    open.push(feed.to);
                }
            }
        }
        levels
    }

    /// Whether a feed passes what is in front of it: its control lets it, and it has its bias supply
    pub(super) fn condition(
        &self,
        feed: &Feed,
        levels: &Levels,
        before: &Levels,
        causes: &BTreeSet<Cause>,
        guess: bool,
    ) -> Level {
        let control = &feed.control.value;
        let control = match control {
            Control::Driven {
                driver,
                high,
                others,
                idle,
            } => {
                let changed = causes.contains(&Cause::SwitchedOff(*driver));
                let is_on = (self.usual.get(driver) == Some(high)) != changed;
                // What a state switches off stays off, also when the driver goes down with it
                let is_dead = is_on && self.is_dead(*driver, before);
                match idle.as_deref() {
                    _ if !is_on => Level::Off,
                    _ if !is_dead => Level::On,
                    Some(idle) if others.iter().all(|pin| self.is_dead(*pin, before)) => {
                        let level = passes(idle, levels, before);
                        if guess { known(level) } else { level }
                    }
                    _ if guess => Level::On,
                    _ => Level::Unknown,
                }
            }
            Control::Unknown if causes.contains(&Cause::Unclear(feed.part)) => Level::Off,
            Control::Unknown if guess => Level::On,
            _ => passes(control, levels, before),
        };
        let bias = feed.bias.as_ref().map_or(Level::On, |b| b.level(levels));
        control.min(if guess { known(bias) } else { bias })
    }

    /// Whether the part of a driving pin has none of its supplies. Nothing in `before` is known in the first round, and
    /// the part has them.
    fn is_dead(&self, driver: PinId, before: &Levels) -> bool {
        self.supplies.get(&driver).is_some_and(|nets| {
            nets.iter()
                .all(|net| before.get(net) == Some(&Level::Off))
        })
    }

    /// Fills in the states from the sources and feeds
    pub(super) fn derive_states(&mut self, board: &Board, power: &Power) {
        self.usual = self.usual_levels();
        let this: &PowerStates = self;
        let state = |name: String, causes: BTreeSet<Cause>, guess: bool| {
            let levels = this.levels(&causes, guess);
            PowerState {
                name,
                causes,
                source: None,
                levels,
                volts: BTreeMap::new(),
            }
        };
        // Whether some rail, or some net at all, differs from the state with everything on
        let differs = |a: &PowerState, b: &PowerState, rails: bool| {
            a.levels
                .iter()
                .any(|(net, l)| (!rails || power.is_rail(*net)) && b.level(*net) != Some(*l))
        };
        let all_on = state(EVERYTHING_ON.to_owned(), BTreeSet::new(), false);
        let mut found = Vec::new();
        for driver in this.usual.keys().copied() {
            let name = format!("{} off", this.switched_rails(board, power, driver));
            let causes = BTreeSet::from([Cause::SwitchedOff(driver)]);
            found.push(state(name, causes, false));
        }
        let parts: Vec<PartId> = this.sources.iter().map(|s| s.part).collect();
        let name = |part: PartId| board.part(part).designator.as_str();
        for part in &parts {
            let causes = BTreeSet::from([Cause::Absent(*part)]);
            found.push(state(format!("{} absent", name(*part)), causes, false));
        }
        // With two sources, one alone is the other one absent
        if parts.len() > 2 {
            for part in &parts {
                let others = parts.iter().filter(|p| *p != part);
                let causes = others.map(|p| Cause::Absent(*p)).collect();
                found.push(state(format!("only {}", name(*part)), causes, false));
            }
        }
        found.retain(|s| differs(&all_on, s, false));
        let (mut states, minor): (Vec<PowerState>, Vec<PowerState>) =
            found.into_iter().partition(|s| differs(&all_on, s, true));
        states.insert(0, all_on);

        let supposed = state(EVERYTHING_ON.to_owned(), BTreeSet::new(), true);
        let unclear: BTreeSet<PartId> = this
            .feeds
            .iter()
            .filter(|f| f.control.value == Control::Unknown)
            .map(|f| f.part)
            .collect();
        let mut possible: Vec<PowerState> = unclear
            .into_iter()
            .map(|part| {
                let causes = BTreeSet::from([Cause::Unclear(part)]);
                state(format!("{} off", name(part)), causes, true)
            })
            .chain(
                states
                    .iter()
                    .skip(1)
                    .chain(&minor)
                    .map(|s| state(s.name.clone(), s.causes.clone(), true)),
            )
            .filter(|s| differs(&supposed, s, false))
            .collect();
        possible.insert(0, supposed);
        self.states = states;
        self.minor = minor;
        self.possible = possible;
    }

    /// The level each driver has with everything on: the one that switches on the first feed it drives
    fn usual_levels(&self) -> BTreeMap<PinId, bool> {
        let mut out = BTreeMap::new();
        for feed in &self.feeds {
            if let Control::Driven { driver, high, .. } = &feed.control.value {
                out.entry(*driver).or_insert(*high);
            }
        }
        out
    }

    /// The rails right behind what a pin switches, else the parts it switches
    fn switched_rails(&self, board: &Board, power: &Power, driver: PinId) -> String {
        let driven: Vec<&Feed> = self
            .feeds
            .iter()
            .filter(|f| matches!(f.control.value, Control::Driven { driver: d, .. } if d == driver))
            .collect();
        let rails: BTreeSet<&str> = driven
            .iter()
            .filter(|f| power.is_rail(f.to))
            .map(|f| board.net(f.to).name.as_str())
            .collect();
        let names = if rails.is_empty() {
            driven
                .iter()
                .map(|f| board.part(f.part).designator.as_str())
                .collect()
        } else {
            rails
        };
        names.into_iter().collect::<Vec<_>>().join(", ")
    }
}
