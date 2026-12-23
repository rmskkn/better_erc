//! Rail sensitivity (RPT-5): what stops, and at which voltage, while a supply falls, such as a battery that runs
//! empty.
//!
//! [`Supplies`] groups the nets of a board into supplies: the nets that have one voltage, and what follows them through
//! load switches, transistors and diodes. From a supply the calculation walks through its converters to the rails
//! behind them. Each lowest voltage there is carried back to the supply by [`Follows`].

use crate::circuit::Circuit;
use crate::divider::Chain;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Input, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::divider::Divider;
use erc_analysis::feed::SourceKind;
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::{Control, Feed, Level, PowerSource};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::part_data::{Figure as PartFigure, Level as PinLevel};
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// The points of a line of the curve
const CURVE_POINTS: usize = 151;
/// How far the curve goes below the lowest voltage of interest
const CURVE_BELOW: f64 = 0.8;
/// How far the curve goes above the first limit when the supply's own voltage is not known
const CURVE_ABOVE: f64 = 1.25;

/// The parts that stop as a supply falls, and the rails behind it
pub static CALC: Calculation = Calculation {
    name: "sag",
    title: "Rail sensitivity",
    summary: "What happens on a rail as its voltage falls, such as with a battery that runs empty.",
    features: &["RPT-5"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "rail",
        title: "Rail",
        help: "Only the supply that this net belongs to. Without it, every supply of the board counts.",
        kind: InputKind::Net,
    },
    InputSpec {
        key: "low",
        title: "Falls to",
        help: "The voltage that the supply falls to. Without it, the lowest voltage of the rail counts.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 0.0,
            max: 100e3,
        },
    },
];

/// How the output of a converter follows its input once the input is too low for the set voltage. `loss` is the
/// dropout or the highest duty cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follows {
    /// A linear regulator or a diode: the input less the dropout, the definition of the dropout in datasheets
    Drop,
    /// A buck converter in continuous conduction, its losses left out: the input times the highest duty cycle
    /// (TI SLVA477C, basic calculation of a buck converter's power stage)
    Duty,
    /// A boost, buck-boost or isolated converter: the set voltage until it turns off
    Holds,
}

impl Follows {
    /// The output at an input voltage, volts
    pub fn output(self, input: f64, set: f64, loss: f64) -> f64 {
        match self {
            Self::Drop => set.min(input - loss).max(0.0),
            Self::Duty => set.min(input * loss),
            Self::Holds => set,
        }
    }

    /// The lowest input that gives an output up to the set voltage, volts; no number for one that holds
    pub fn input_for(self, output: f64, loss: f64) -> f64 {
        match self {
            Self::Drop => output + loss,
            Self::Duty => output / loss,
            Self::Holds => f64::NAN,
        }
    }
}

/// The dropout at a load, in proportion to the load from the dropout at the rated current, volts
pub fn dropout_at(full: f64, load: f64, rated: f64) -> f64 {
    full * (load / rated).min(1.0)
}

/// A part that brings a group of nets up from another group
#[derive(Clone, Copy, Debug)]
struct Up {
    group: usize,
    part: PartId,
    is_diode: bool,
}

/// Nets that follow a supply, with what is between
#[derive(Clone, Debug)]
pub(crate) struct Stretch {
    /// The net to name it by
    pub net: NetId,
    pub nets: BTreeSet<NetId>,
    /// The stretch in front of it, by its place in the list; `None` for the supply itself
    pub from: Option<usize>,
    /// The switches, transistors and diodes from the supply
    pub via: Vec<PartId>,
    /// The voltage lost on the way
    pub drop: Reading,
}

/// What brings power into a group of nets
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Feeder {
    pub part: PartId,
    /// The group it takes the power from; `None` for a connector or battery
    pub from: Option<usize>,
    /// `None` for a diode, transistor or switch, and for a connector or battery
    pub kind: Option<ConverterKind>,
}

/// The nets of a board by the supply they belong to, in the power state looked at
pub(crate) struct Supplies<'a> {
    cx: Circuit<'a>,
    /// Nets joined by ferrites, fuses, filter inductors, links and small resistors
    groups: Vec<BTreeSet<NetId>>,
    of: BTreeMap<NetId, usize>,
    ups: Vec<Option<Up>>,
}

impl<'a> Supplies<'a> {
    pub(crate) fn of(cx: &Circuit<'a>) -> Self {
        let feeds = &cx.states.feeds;
        let ends: BTreeSet<(PartId, NetId, NetId)> =
            feeds.iter().map(|f| (f.part, f.from, f.to)).collect();
        let mut wires: BTreeMap<NetId, Vec<NetId>> = BTreeMap::new();
        for feed in feeds {
            if ends.contains(&(feed.part, feed.to, feed.from)) && is_wire(cx, feed) {
                wires.entry(feed.from).or_default().push(feed.to);
            }
        }
        let converters = cx.tree.converters.iter();
        let nets: BTreeSet<NetId> = converters
            .flat_map(|c| c.inputs.iter().copied().chain(c.output))
            .chain(cx.tree.loads.keys().copied())
            .chain(cx.power.rails.keys().copied())
            .chain(feeds.iter().flat_map(|f| [f.from, f.to]))
            .collect();
        let mut out = Self {
            cx: *cx,
            groups: Vec::new(),
            of: BTreeMap::new(),
            ups: Vec::new(),
        };
        for net in nets {
            if out.of.contains_key(&net) {
                continue;
            }
            let mut group = BTreeSet::from([net]);
            let mut open = vec![net];
            while let Some(at) = open.pop() {
                let next = wires.get(&at).into_iter().flatten();
                open.extend(next.copied().filter(|n| group.insert(*n)));
            }
            out.of.extend(group.iter().map(|n| (*n, out.groups.len())));
            out.groups.push(group);
        }
        out.ups = (0..out.groups.len()).map(|g| out.up(g)).collect();
        out.break_loops();
        out
    }

    /// What brings a group up, when that is one other group through switches or diodes. `None` for a supply of its
    /// own: a source or converter is on it, or several groups feed it.
    fn up(&self, group: usize) -> Option<Up> {
        let cx = &self.cx;
        let nets = &self.groups[group];
        let is_made = cx
            .tree
            .converters
            .iter()
            .filter(|c| c.kind != ConverterKind::LoadSwitch)
            .any(|c| c.output.is_some_and(|n| nets.contains(&n)));
        let brings = |s: &PowerSource| !s.nets.is_disjoint(nets);
        if is_made || cx.states.sources.iter().any(brings) {
            return None;
        }
        let mut found: Option<Up> = None;
        for feed in self.feeds_into(group) {
            let class = cx.classes.get(feed.part);
            let from = self.of[&feed.from];
            if !self.passes(feed) || found.is_some_and(|up| up.group != from) {
                return None;
            }
            // A transistor beside a diode carries the current without the diode's drop
            if found.is_none_or(|up| up.is_diode) {
                found = Some(Up {
                    group: from,
                    part: feed.part,
                    is_diode: class.is_diode(),
                });
            }
        }
        found
    }

    /// The feeds that may bring power into a group from another one
    fn feeds_into(&self, group: usize) -> impl Iterator<Item = &'a Feed> {
        let cx = self.cx;
        let nets = &self.groups[group];
        cx.states.feeds.iter().filter(move |feed| {
            let is_live = cx.power.is_rail(feed.from) || cx.states.has_origin(feed.from);
            let is_off = cx.level(feed.from) == Some(Level::Off);
            let is_into = nets.contains(&feed.to) && !nets.contains(&feed.from);
            is_into && is_live && !is_off && feed.control.value != Control::Never
        })
    }

    /// Whether a feed is a diode, a transistor or a switch, which pass their load on
    fn passes(&self, feed: &Feed) -> bool {
        let class = self.cx.classes.get(feed.part);
        let mut converters = self.cx.tree.of_part(feed.part);
        converters.any(|c| c.kind == ConverterKind::LoadSwitch)
            || class.is_transistor()
            || class.is_diode()
            || class.is_switch()
    }

    /// Everything that brings power into a group. With more than one feeder, nothing says how they share the load,
    /// unless they are converters of one kind on one input.
    pub(crate) fn feeders(&self, group: usize) -> Vec<Feeder> {
        let cx = &self.cx;
        let nets = &self.groups[group];
        let mut out: Vec<Feeder> = Vec::new();
        let made = cx.tree.converters.iter().filter(|c| {
            !matches!(c.kind, ConverterKind::LoadSwitch | ConverterKind::Charger)
                && c.output.is_some_and(|n| nets.contains(&n))
        });
        for c in made {
            let from = c.power_input.and_then(|n| self.group(n));
            if from.is_none_or(|g| !self.is_off(g)) {
                out.push(Feeder {
                    part: c.part,
                    from,
                    kind: Some(c.kind),
                });
            }
        }
        for feed in self.feeds_into(group) {
            let from = self.of[&feed.from];
            if self.passes(feed) && !self.is_backwards(feed) && !self.is_behind(from, group) {
                out.push(Feeder {
                    part: feed.part,
                    from: Some(from),
                    kind: None,
                });
            }
        }
        let sources = cx.states.sources.iter();
        let here = sources.filter(|s| !s.nets.is_disjoint(nets));
        let is_present = !self.is_off(group);
        out.extend(here.filter(|_| is_present).map(|s| Feeder {
            part: s.part,
            from: None,
            kind: None,
        }));
        let mut seen = BTreeSet::new();
        out.retain(|f| seen.insert((f.part, f.from)));
        out
    }

    /// Whether a feed is part of a converter, or a diode with no more voltage at its anode than at its cathode
    fn is_backwards(&self, feed: &Feed) -> bool {
        let cx = &self.cx;
        let volts = |net| cx.volts(net).ok().map(|k| k.spread.nominal);
        let is_blocked = cx.classes.get(feed.part).is_diode()
            && volts(feed.from)
                .zip(volts(feed.to))
                .is_some_and(|(from, to)| from <= to);
        is_blocked || cx.power.switching_nodes.contains(&feed.from)
    }

    /// Whether a group takes its power from another one, over any number of parts
    fn is_behind(&self, group: usize, of: usize) -> bool {
        let mut seen = BTreeSet::from([group]);
        let mut open = vec![group];
        while let Some(at) = open.pop() {
            if at == of {
                return true;
            }
            let makes = |c: &&Converter| c.output.is_some_and(|n| self.groups[at].contains(&n));
            let made = self.cx.tree.converters.iter().filter(makes);
            let from = made.filter_map(|c| self.group(c.power_input?));
            let up = self.ups[at].map(|up| up.group);
            open.extend(from.chain(up).filter(|g| seen.insert(*g)));
        }
        false
    }

    /// The groups that a diode, transistor or switch from a group feeds beside another feeder, with that part
    pub(crate) fn shared(&self, group: usize) -> Vec<(PartId, usize)> {
        let mut out = Vec::new();
        for (next, up) in self.ups.iter().enumerate() {
            if up.is_none() && next != group && !self.is_off(next) {
                let mut feeders = self.feeders(next).into_iter();
                let own = feeders.find(|f| f.from == Some(group) && f.kind.is_none());
                out.extend(own.map(|f| (f.part, next)));
            }
        }
        out
    }

    /// The supplies to look at: those that are on, that something feeds, and that an IC or module takes its supply
    /// from. The second list names those that nothing on the board feeds.
    pub(crate) fn rails(&self) -> (Vec<usize>, Vec<usize>) {
        let takes = |stretch: Stretch| {
            let mut nets = stretch.nets.into_iter();
            nets.any(|n| self.cx.tree.loads.contains_key(&n))
        };
        let roots = self.roots().into_iter();
        roots
            .filter(|root| self.stretches(*root).into_iter().any(takes))
            .partition(|root| self.is_fed(*root))
    }

    /// Whether a converter, a connector, a battery or a power output is in front of a group
    fn is_fed(&self, group: usize) -> bool {
        let cx = &self.cx;
        self.groups[group].iter().any(|net| {
            cx.states.has_origin(*net) || cx.tree.made_by(*net).is_some() || self.has_output(*net)
        })
    }

    /// Whether a part gives power out on a net. A connector pin does not tell: it may carry a signal.
    fn has_output(&self, net: NetId) -> bool {
        let mut sources = self.cx.feeds.sources_on(net).iter();
        sources.any(|s| s.kind != SourceKind::Connector)
    }

    /// The names of supplies by their nets
    pub(crate) fn names(&self, groups: &[usize]) -> String {
        let names: Vec<&str> = groups
            .iter()
            .map(|g| self.cx.net_name(self.name(*g)))
            .collect();
        names.join(", ")
    }

    /// Makes one group of each loop a supply of its own
    fn break_loops(&mut self) {
        for start in 0..self.ups.len() {
            let mut at = start;
            for _ in 0..self.ups.len() {
                let Some(up) = self.ups[at] else { break };
                at = up.group;
                if at == start {
                    self.ups[start] = None;
                    break;
                }
            }
        }
    }

    /// The supplies that are on: groups that follow no other
    pub(crate) fn roots(&self) -> Vec<usize> {
        let groups = 0..self.groups.len();
        groups
            .filter(|g| self.ups[*g].is_none() && !self.is_off(*g))
            .collect()
    }

    pub(crate) fn group(&self, net: NetId) -> Option<usize> {
        self.of.get(&net).copied()
    }

    /// Whether a part takes its supply from a group, or something makes or passes on a supply there. A net that only a
    /// small resistor joins to a rail, such as that of an LED, is none, nor is a signal at a connector.
    pub(crate) fn is_supply(&self, group: usize) -> bool {
        let cx = &self.cx;
        let is_fed = |net: &NetId| {
            cx.power.is_rail(*net)
                || cx.tree.loads.contains_key(net)
                || cx.tree.made_by(*net).is_some()
                || self.has_output(*net)
        };
        let mut ups = self.ups.iter().flatten();
        self.ups[group].is_some()
            || ups.any(|up| up.group == group)
            || self.groups[group].iter().any(is_fed)
    }

    pub(crate) fn is_off(&self, group: usize) -> bool {
        let mut nets = self.groups[group].iter();
        nets.any(|n| self.cx.level(*n) == Some(Level::Off))
    }

    /// The net that a group is named by: one with a voltage, a rail, one that a part feeds
    pub(crate) fn name(&self, group: usize) -> NetId {
        let cx = &self.cx;
        let rank = |net: &NetId| {
            let is_fed = cx.tree.made_by(*net).is_some() || !cx.feeds.sources_on(*net).is_empty();
            (cx.volts(*net).is_err(), !cx.power.is_rail(*net), !is_fed)
        };
        let nets = self.groups[group].iter().copied();
        nets.min_by_key(rank).expect("a group has a net")
    }

    /// A supply and everything that follows it, the supply first
    pub(crate) fn stretches(&self, root: usize) -> Vec<Stretch> {
        let nothing = Known {
            spread: Spread::exact(0.0),
            unit: Unit::Volt,
            inputs: Vec::new(),
        };
        let mut out = vec![Stretch {
            net: self.name(root),
            nets: self.groups[root].clone(),
            from: None,
            via: Vec::new(),
            drop: Ok(nothing),
        }];
        let mut open = vec![(root, 0)];
        while let Some((group, at)) = open.pop() {
            for (next, up) in self.ups.iter().enumerate() {
                let Some(up) = up.filter(|up| up.group == group && !self.is_off(next)) else {
                    continue;
                };
                let mut via = out[at].via.clone();
                via.push(up.part);
                let mut drop = out[at].drop.clone();
                if up.is_diode {
                    let forward = stated(&self.cx, up.part, "forward_voltage", Unit::Volt);
                    drop = compute(Unit::Volt, &[&drop, &forward], |v| v[0] + v[1]);
                }
                open.push((next, out.len()));
                out.push(Stretch {
                    net: self.name(next),
                    nets: self.groups[next].clone(),
                    from: Some(at),
                    via,
                    drop,
                });
            }
        }
        out
    }
}

/// Whether a feed that passes power both ways leaves the voltage as it is. A resistor in front of a load is a filter;
/// one in front of anything else, such as an LED, is a load by itself.
fn is_wire(cx: &Circuit, feed: &Feed) -> bool {
    let is_supply = |net: NetId| cx.power.is_rail(net) || cx.tree.loads.contains_key(&net);
    let is_passed = match cx.classes.get(feed.part) {
        PartClass::Resistor => {
            cx.values.get(feed.part).value == Some(0.0)
                || (is_supply(feed.from) && is_supply(feed.to))
        }
        _ => cx.tree.of_part(feed.part).next().is_none(),
    };
    is_passed && feed.control.value == Control::Always
}

/// A figure of the part data with its ends; the typical value is the nominal one, else the highest
pub(crate) fn stated(cx: &Circuit, part: PartId, key: &str, unit: Unit) -> Reading {
    let name = cx.part_name(part);
    let what = key.replace('_', " ");
    let figures = cx.data.entries.get(&part).map(|e| &e.data.figures);
    let figure = figures.and_then(|f| f.get(key));
    let known = figure.and_then(|f| from_figure(format!("{name} {what}"), f, unit));
    known.ok_or_else(|| {
        Missing::new(format!(
            "No source states the {what} of {name}: a part file for its MPN can state it as `{key}`."
        ))
    })
}

/// A datasheet figure as an input; `None` for one without a number
pub(crate) fn from_figure(name: String, figure: &PartFigure, unit: Unit) -> Option<Known> {
    let nominal = figure.typ.or(figure.max).or(figure.min)?;
    let ends = (figure.min.unwrap_or(nominal), figure.max.unwrap_or(nominal));
    let source = Provenance::Datasheet {
        doc: figure.doc.clone(),
    };
    let spread = Spread::new(ends.0, nominal, ends.1);
    Some(Known::input(name, spread, unit, source))
}

/// The lowest supply voltage that the datasheet recommends for a part
fn lowest_supply(cx: &Circuit, part: PartId) -> Reading {
    let name = cx.part_name(part);
    let figures = cx.data.entries.get(&part).map(|e| &e.data.figures);
    let figure = figures.and_then(|f| f.get("vin"));
    let Some((low, doc)) = figure.and_then(|f| Some((f.min?, f.doc.clone()))) else {
        return Err(Missing::new(format!(
            "No source states the lowest supply voltage of {name}: a part file for its MPN can state it as `vin`."
        )));
    };
    let source = Provenance::Datasheet { doc };
    let name = format!("{name} lowest supply");
    Ok(Known::input(name, Spread::exact(low), Unit::Volt, source))
}

/// One converter or diode between the supply and a rail
#[derive(Clone, Debug)]
struct Step {
    part: PartId,
    follows: Follows,
    /// The voltage it regulates to; `None` for a diode or a switch
    set: Option<Reading>,
    loss: Reading,
    /// The input voltages at which it turns off: by its lockout, by a divider on its enable
    offs: Vec<Known>,
    /// The lowest input that its datasheet covers
    floor: Option<f64>,
}

impl Step {
    /// The highest nominal voltage that turns it off
    fn off(&self) -> Option<f64> {
        let offs = self.offs.iter().map(|k| k.spread.nominal);
        offs.reduce(f64::max)
    }

    /// Whether nothing states what it does below an input voltage
    fn is_unclear_at(&self, input: f64) -> bool {
        let floor = match self.follows {
            Follows::Holds => self.floor.unwrap_or(f64::INFINITY),
            _ => self.floor.unwrap_or(0.0),
        };
        self.offs.is_empty() && self.set.is_some() && input < floor
    }

    /// The nominal output at an input voltage; no number where it is not known
    fn output(&self, input: f64) -> f64 {
        let nominal = |r: &Reading| r.as_ref().map_or(f64::NAN, |k| k.spread.nominal);
        if self.off().is_some_and(|off| input < off) {
            return 0.0;
        }
        let set = self.set.as_ref().map_or(f64::INFINITY, nominal);
        let loss = nominal(&self.loss);
        // `min` and `max` would drop an unknown value
        if input.is_nan() || set.is_nan() || loss.is_nan() || self.is_unclear_at(input) {
            return f64::NAN;
        }
        self.follows.output(input, set, loss)
    }
}

/// A rail with the converters between it and the supply, the supply's first
#[derive(Clone, Debug)]
struct Rail {
    net: NetId,
    steps: Vec<Step>,
}

/// Something that happens at a voltage of a rail
struct Limit {
    part: PartId,
    rail: NetId,
    what: String,
    /// The voltage of its own rail
    local: Reading,
    /// The voltage of the supply
    at: Reading,
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let supplies = Supplies::of(cx);
    let wanted = inputs.net("rail");
    let is_wanted = |root: &usize| {
        let stretches = supplies.stretches(*root);
        wanted.is_none_or(|net| stretches.iter().any(|s| s.nets.contains(&net)))
    };
    let (mut fed, mut unfed) = supplies.rails();
    fed.retain(is_wanted);
    unfed.retain(is_wanted);
    let mut entries = Vec::new();
    let mut unknown = Vec::new();
    for root in fed {
        let fall = Fall::of(cx, &supplies, root, inputs).filter(|f| !f.limits.is_empty());
        let Some(fall) = fall else { continue };
        if fall.limits.iter().any(|l| l.local.is_ok()) {
            entries.push(fall.entry());
        } else {
            unknown.push(root);
        }
    }
    let none = match wanted {
        Some(net) => format!(
            "{} has no figures: it is no positive supply that is on, or nothing is known of the parts on it.",
            cx.net_name(net)
        ),
        None => {
            "The board has no positive supply that is on with a part of known lowest voltage on it."
                .to_owned()
        }
    };
    let mut answer = Answer::of(entries, none);
    if !unknown.is_empty() {
        answer.notes.push(format!(
            "No source states a lowest voltage for any part on these supplies: {}.",
            supplies.names(&unknown)
        ));
    }
    answer.notes.extend(unfed_note(&supplies, &unfed));
    answer
}

/// Names the nets that a part takes a supply from and that nothing feeds, such as the output of a regulator inside it
pub(crate) fn unfed_note(supplies: &Supplies, unfed: &[usize]) -> Option<String> {
    (!unfed.is_empty()).then(|| {
        format!(
            "Nothing on the board and no connector is seen to feed these nets, so they have no entry: {}.",
            supplies.names(unfed)
        )
    })
}

/// A supply that falls, with everything behind it
struct Fall<'a> {
    cx: &'a Circuit<'a>,
    supplies: &'a Supplies<'a>,
    net: NetId,
    volts: Reading,
    /// The voltage it falls to
    level: Reading,
    rails: Vec<Rail>,
    limits: Vec<Limit>,
    notes: Vec<String>,
    items: BTreeSet<NetId>,
    parts: BTreeSet<PartId>,
    seen: BTreeSet<usize>,
}

impl<'a> Fall<'a> {
    /// `None` for a negative supply
    fn of(
        cx: &'a Circuit<'a>,
        supplies: &'a Supplies<'a>,
        root: usize,
        inputs: &Inputs,
    ) -> Option<Self> {
        let net = supplies.name(root);
        let volts = cx.volts(net);
        if volts.as_ref().is_ok_and(|v| v.spread.nominal <= 0.0) {
            return None;
        }
        let lowest = volts.clone().map(|known| Known {
            spread: Spread::exact(known.spread.low),
            ..known
        });
        let mut fall = Self {
            cx,
            supplies,
            net,
            volts,
            level: inputs.known("low", "Falls to").map_or(lowest, Ok),
            rails: Vec::new(),
            limits: Vec::new(),
            notes: Vec::new(),
            items: BTreeSet::new(),
            parts: BTreeSet::new(),
            seen: BTreeSet::new(),
        };
        fall.walk(root, &[]);
        Some(fall)
    }

    /// Takes in a supply group, what follows it and the rails that its converters make
    fn walk(&mut self, root: usize, steps: &[Step]) {
        if !self.seen.insert(root) {
            return;
        }
        for stretch in self.supplies.stretches(root) {
            let mut steps = steps.to_vec();
            if let Some(part) = stretch.via.last() {
                steps.push(Step {
                    part: *part,
                    follows: Follows::Drop,
                    set: None,
                    loss: stretch.drop.clone(),
                    offs: Vec::new(),
                    floor: None,
                });
            }
            self.items.extend(&stretch.nets);
            self.parts.extend(&stretch.via);
            self.rails.push(Rail {
                net: stretch.net,
                steps: steps.clone(),
            });
            self.loads(&stretch, &steps);
            self.converters(&stretch, &steps);
        }
    }

    /// Adds a limit on a rail, carried back to the supply. Behind a converter that holds its output nothing happens
    /// before the converter itself stops.
    fn limit(&mut self, part: PartId, rail: NetId, steps: &[Step], what: String, local: Reading) {
        if steps.iter().any(|s| s.follows == Follows::Holds) {
            return;
        }
        let at = self.at_supply(rail, steps, local.clone());
        self.parts.insert(part);
        self.limits.push(Limit {
            part,
            rail,
            what,
            local,
            at,
        });
    }

    /// The supply voltage that leaves a rail at `local`
    fn at_supply(&self, rail: NetId, steps: &[Step], local: Reading) -> Reading {
        let mut at = local?;
        for step in steps.iter().rev() {
            if let Some(Ok(set)) = &step.set
                && at.spread.nominal > set.spread.nominal
            {
                return Err(Missing::new(format!(
                    "{} does not reach this voltage even at full supply: {} makes {}.",
                    self.cx.net_name(rail),
                    self.cx.part_name(step.part),
                    Unit::Volt.show(set.spread.nominal),
                )));
            }
            at = compute(Unit::Volt, &[&Ok(at), &step.loss], |v| {
                step.follows.input_for(v[0], v[1])
            })?;
        }
        Ok(at)
    }

    /// The parts that a stretch supplies, converters left out
    fn loads(&mut self, stretch: &Stretch, steps: &[Step]) {
        let cx = self.cx;
        let mut pins: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
        for pin in stretch
            .nets
            .iter()
            .filter_map(|n| cx.tree.loads.get(n))
            .flatten()
        {
            pins.entry(cx.board().pin(*pin).part)
                .or_default()
                .push(*pin);
        }
        for (part, pins) in pins {
            let mut converters = cx.tree.of_part(part);
            let is_input = |c: &Converter| c.inputs.iter().any(|n| stretch.nets.contains(n));
            if converters.any(is_input) {
                continue;
            }
            let is_backup = pins.iter().all(|p| is_backup(cx, *p));
            let local = match is_backup {
                true => Err(Missing::new(format!(
                    "The supply range of {} is not that of its backup pin {}.",
                    cx.part_name(part),
                    cx.pin_name(pins[0]),
                ))),
                false => lowest_supply(cx, part),
            };
            let what = "Below its lowest supply voltage".to_owned();
            self.limit(part, stretch.net, steps, what, local);
        }
    }

    /// The converters on a stretch: when they stop, and the rails they make
    fn converters(&mut self, stretch: &Stretch, steps: &[Step]) {
        let cx = self.cx;
        let is_on = |c: &&Converter| c.inputs.iter().any(|n| stretch.nets.contains(n));
        let mut stops = BTreeSet::new();
        for c in cx.tree.converters.iter().filter(is_on) {
            let name = cx.part_name(c.part);
            if !c.power_input.is_some_and(|n| stretch.nets.contains(&n)) {
                if stops.insert(c.part) {
                    let what = "Loses one of its supplies".to_owned();
                    let local = Err(Missing::new(format!(
                        "{name} has several supply inputs, and no source states how low this one may go."
                    )));
                    self.limit(c.part, stretch.net, steps, what, local);
                }
                continue;
            }
            let lockout = stated(cx, c.part, "uvlo", Unit::Volt);
            let enable = self.enable_off(c, stretch);
            if stops.insert(c.part) {
                let floor = lowest_supply(cx, c.part);
                if lockout.is_ok() {
                    let what = "Turns off by its undervoltage lockout".to_owned();
                    self.limit(c.part, stretch.net, steps, what, lockout.clone());
                }
                if floor.is_ok() || lockout.is_err() {
                    let what = "Below its lowest supply voltage".to_owned();
                    self.limit(c.part, stretch.net, steps, what, floor);
                }
            }
            if let Some(enable) = &enable {
                let what = "Turns off by the divider on its enable".to_owned();
                self.limit(c.part, stretch.net, steps, what, enable.clone());
            }
            let offs = [Some(lockout), enable].into_iter().flatten();
            self.behind(c, stretch, steps, offs.filter_map(Result::ok).collect());
        }
    }

    /// The rail that a converter makes from a stretch
    fn behind(&mut self, c: &Converter, stretch: &Stretch, steps: &[Step], offs: Vec<Known>) {
        let cx = self.cx;
        let Some(output) = c.output else { return };
        let Some(group) = self
            .supplies
            .group(output)
            .filter(|g| !self.supplies.is_off(*g))
        else {
            return;
        };
        let set = cx.volts(output);
        let is_negative = set.as_ref().is_ok_and(|v| v.spread.nominal <= 0.0);
        // A load switch is part of the stretch, and a charger's outputs have the battery behind them
        if is_negative || matches!(c.kind, ConverterKind::LoadSwitch | ConverterKind::Charger) {
            return;
        }
        let (follows, loss) = match c.kind {
            ConverterKind::Linear => (Follows::Drop, self.dropout(c.part, group)),
            ConverterKind::Buck => (Follows::Duty, Ok(duty(cx, c.part))),
            _ => (Follows::Holds, Ok(duty(cx, c.part))),
        };
        let name = cx.net_name(output);
        if follows == Follows::Holds {
            self.notes.push(format!(
                "{} holds {name} until it stops itself, so the parts on {name} have no limit of their own.",
                cx.part_name(c.part),
            ));
        } else {
            let local = compute(Unit::Volt, &[&set, &loss], |v| {
                follows.input_for(v[0], v[1])
            });
            let what = format!("No longer holds {name} at its voltage");
            self.limit(c.part, stretch.net, steps, what, local);
        }
        let mut steps = steps.to_vec();
        steps.push(Step {
            part: c.part,
            follows,
            set: Some(set),
            loss,
            offs,
            floor: lowest_supply(cx, c.part).ok().map(|k| k.spread.nominal),
        });
        self.parts.insert(c.part);
        self.walk(group, &steps);
    }

    /// The dropout of a linear regulator at the current stated for its output, else at its full load
    fn dropout(&self, part: PartId, output: usize) -> Reading {
        let cx = self.cx;
        let full = stated(cx, part, "dropout", Unit::Volt);
        let rated = stated(cx, part, "iout_max", Unit::Ampere);
        match (stated_current(cx, &self.supplies.groups[output]), rated) {
            (Some(load), Ok(rated)) => {
                // Named as an assumption: the dropout of a pass transistor is close to a resistance
                let rule = Known::assumed(
                    format!("{} dropout over the load", cx.part_name(part)),
                    Spread::exact(1.0),
                    Unit::One,
                    "in proportion to the load current",
                );
                compute(
                    Unit::Volt,
                    &[&full, &Ok(load), &Ok(rated), &Ok(rule)],
                    |v| dropout_at(v[0], v[1], v[2]) * v[3],
                )
            }
            _ => full,
        }
    }

    /// The input voltage at which a divider from this stretch takes the enable below its threshold
    fn enable_off(&self, c: &Converter, stretch: &Stretch) -> Option<Reading> {
        let cx = self.cx;
        let pin = c.enable?;
        if cx.pins.what(pin).and_then(PinUse::runs_high) != Some(true) {
            return None;
        }
        let tap = cx.board().pin(pin).net?;
        let divider = Divider::at(cx.view, cx.classes, cx.values, cx.power, tap)?;
        if !stretch.nets.contains(&divider.top.end) {
            return None;
        }
        let chain = Chain::of(&divider);
        let threshold = enable_threshold(cx, pin);
        let ohms: Vec<Reading> = divider.parts().iter().map(|p| cx.main_value(*p)).collect();
        let from: Vec<&Reading> = std::iter::once(&threshold).chain(&ohms).collect();
        Some(compute(Unit::Volt, &from, |v| v[0] / chain.ratio(&v[1..])))
    }

    fn entry(mut self) -> Entry {
        // The first to stop first, what is not known last
        let volts = |l: &Limit| {
            l.at.as_ref()
                .map_or(f64::NEG_INFINITY, |k| k.spread.nominal)
        };
        self.limits.sort_by(|a, b| volts(b).total_cmp(&volts(a)));
        let known: Vec<&Reading> = self
            .limits
            .iter()
            .map(|l| &l.at)
            .filter(|r| r.is_ok())
            .collect();
        let first = match known.is_empty() {
            true => Err(Missing::new(
                "No part on this supply has a known lowest voltage: the table has the reason for each.",
            )),
            false => compute(Unit::Volt, &known, |v| {
                v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            }),
        };
        let mut entry = Entry::new(format!("{} as it falls", self.cx.net_name(self.net)))
            .about([self.net])
            .about(self.items.iter().copied())
            .about(self.parts.iter().copied());
        entry.figures = self.figures(&first);
        entry.tables.push(self.limit_table());
        if self.rails.len() > 1 {
            entry.tables.push(self.rail_table());
            entry.curves.extend(self.curve(&first));
        }
        entry.notes = self.all_notes(&first);
        entry
    }

    fn figures(&self, first: &Reading) -> Vec<Figure> {
        let cx = self.cx;
        let headroom = compute(Unit::Volt, &[&self.level, first], |v| v[0] - v[1]);
        let who = match first {
            Ok(_) => {
                let limit = &self.limits[0];
                let what = &limit.what;
                Value::text(format!(
                    "{}: {}",
                    cx.part_name(limit.part),
                    lower_first(what)
                ))
            }
            Err(missing) => Value::unknown(missing.0.clone()),
        };
        let inputs = first
            .as_ref()
            .map_or_else(|_| Vec::new(), |k| k.inputs.clone());
        vec![
            Figure::new(
                "First known limit",
                "The highest voltage of the supply at which a part behind it leaves the range it works in.",
                first,
            ),
            Figure::of(
                "First to stop",
                "The part that reaches its limit first while the supply falls.",
                who,
                inputs,
            ),
            Figure::new(
                "Supply voltage",
                "The voltage of the supply on this board.",
                &self.volts,
            ),
            Figure::new(
                "Falls to",
                "The lowest voltage of the supply that the figures and tables look at.",
                &self.level,
            ),
            Figure::new(
                "Headroom",
                "How far the lowest voltage of the supply stays above the first known limit; negative when the part stops.",
                &headroom,
            ),
        ]
    }

    fn limit_table(&self) -> Table {
        let mut table = Table::new(
            "What stops first",
            &[
                ("Part", "The part that reaches a limit"),
                ("Rail", "The net that supplies the part"),
                ("What happens", "What the part does below the voltage"),
                ("Rail voltage", "The voltage of its own rail at that point"),
                (
                    "Supply voltage",
                    "The voltage of the falling supply at that point",
                ),
                (
                    "At the lowest",
                    "Whether the part is in its range at the voltage that the supply falls to",
                ),
            ],
        );
        for limit in &self.limits {
            table.row(vec![
                Cell::item(limit.part),
                Cell::item(limit.rail),
                Cell::text(limit.what.clone()),
                limit.local.clone().into(),
                limit.at.clone().into(),
                verdict(&self.level, &limit.at).into(),
            ]);
        }
        table
    }

    fn rail_table(&self) -> Table {
        let mut table = Table::new(
            "Rails behind it",
            &[
                ("Rail", "A net that takes its power from the supply"),
                ("Through", "The part that makes it or passes it on"),
                ("Usual voltage", "The voltage at the supply's own voltage"),
                (
                    "At the lowest",
                    "The voltage at the voltage that the supply falls to",
                ),
            ],
        );
        for rail in &self.rails {
            let Some(last) = rail.steps.last() else {
                continue;
            };
            table.row(vec![
                Cell::item(rail.net),
                Cell::item(last.part),
                self.rail_at(rail, &self.volts).into(),
                self.rail_at(rail, &self.level).into(),
            ]);
        }
        table
    }

    /// What a rail has at a voltage of the supply
    fn rail_at(&self, rail: &Rail, supply: &Reading) -> Value {
        let mut at = supply.clone();
        for step in &rail.steps {
            let input = match &at {
                Ok(known) => known.spread,
                Err(missing) => return Value::unknown(missing.0.clone()),
            };
            let name = self.cx.part_name(step.part);
            if step.offs.iter().any(|off| input.high < off.spread.low) {
                return Value::text("off");
            }
            if step.offs.iter().any(|off| input.low < off.spread.high) {
                return Value::unknown(format!("{name} may be off at this voltage."));
            }
            if step.is_unclear_at(input.low) {
                return Value::unknown(format!(
                    "No source states what {name} does at this input voltage."
                ));
            }
            let follows = step.follows;
            at = match &step.set {
                Some(set) => compute(Unit::Volt, &[&at, set, &step.loss], |v| {
                    follows.output(v[0], v[1], v[2])
                }),
                None => compute(Unit::Volt, &[&at, &step.loss], |v| {
                    follows.output(v[0], f64::INFINITY, v[1])
                }),
            };
        }
        at.into()
    }

    /// The rails over the supply voltage
    fn curve(&self, first: &Reading) -> Option<Curve> {
        let cx = self.cx;
        let first = first.as_ref().ok().map(|k| k.spread.nominal);
        let volts = self.volts.as_ref().ok().map(|k| k.spread.high);
        let end = volts
            .or(first.map(|v| v * CURVE_ABOVE))?
            .max(first.unwrap_or(0.0));
        let level = self.level.as_ref().ok().map(|k| k.spread.nominal);
        let limits = self
            .limits
            .iter()
            .filter_map(|l| Some(l.at.as_ref().ok()?.spread.nominal));
        let start = limits.chain(level).fold(end, f64::min) * CURVE_BELOW;
        let over = (start, end, CURVE_POINTS);
        let x = Axis::linear(format!("{} voltage", cx.net_name(self.net)), Unit::Volt);
        let mut curve = Curve::new(
            "Rails as the supply falls",
            x,
            Axis::linear("Voltage", Unit::Volt),
        );
        for rail in &self.rails {
            let at = |v: f64| rail.steps.iter().fold(v, |v, step| step.output(v));
            if at(end).is_finite() {
                curve = curve.line(cx.net_name(rail.net), over, at);
            }
        }
        if let Some(first) = first {
            curve = curve.mark("First known limit", first, first);
        }
        Some(curve)
    }

    fn all_notes(&self, first: &Reading) -> Vec<String> {
        let cx = self.cx;
        let mut notes = Vec::new();
        if let (Ok(level), Ok(first)) = (&self.level, first)
            && level.spread.nominal < first.spread.high
        {
            let at = Unit::Volt.show(level.spread.nominal);
            notes.push(match level.spread.nominal < first.spread.low {
                true => format!("At {at}, a part is out of the range it works in."),
                false => format!(
                    "At {at}, a part may be out of the range it works in: that depends on the tolerances."
                ),
            });
        }
        let unknown = self.limits.iter().filter(|l| l.at.is_err());
        let unknown: BTreeSet<&str> = unknown.map(|l| cx.part_name(l.part)).collect();
        if !unknown.is_empty() {
            let names: Vec<&str> = unknown.into_iter().collect();
            notes.push(format!(
                "These parts have a limit that is not known and may stop earlier: {}.",
                names.join(", ")
            ));
        }
        notes.extend(self.notes.iter().cloned());
        notes
    }
}

/// The current that the project states for a group of nets, the largest of several
pub(crate) fn stated_current(cx: &Circuit, nets: &BTreeSet<NetId>) -> Option<Known> {
    let facts = nets
        .iter()
        .filter_map(|n| Some((*n, cx.project.currents.get(n)?)));
    let (net, fact): (NetId, &Fact<f64>) =
        facts.max_by(|(_, a), (_, b)| a.value.total_cmp(&b.value))?;
    let name = format!("{} current", cx.net_name(net));
    let spread = Spread::exact(fact.value);
    Some(Known::input(
        name,
        spread,
        Unit::Ampere,
        fact.source.clone(),
    ))
}

/// Whether a supply pin only keeps a clock or memory alive, beside another supply of the part
pub(crate) fn is_backup(cx: &Circuit, pin: PinId) -> bool {
    let inst = cx.board().pin(pin);
    let mut others = cx
        .pins
        .of_part(cx.view, inst.part, |u| u == PinUse::Supply)
        .filter_map(|p| cx.board().pin(p).net);
    inst.name.to_uppercase().starts_with("VBAT") && others.any(|n| Some(n) != inst.net)
}

/// The highest duty cycle of a buck converter; 100 % is assumed where no source states one
fn duty(cx: &Circuit, part: PartId) -> Known {
    stated(cx, part, "duty_max", Unit::One).unwrap_or_else(|_| {
        Known::assumed(
            format!("{} duty max", cx.part_name(part)),
            Spread::exact(1.0),
            Unit::One,
            "100 %, no source states the highest duty cycle",
        )
    })
}

/// The voltages between which an enable switches: low for certain at the lower end, high for certain at the upper
fn enable_threshold(cx: &Circuit, pin: PinId) -> Reading {
    let name = cx.pin_name(pin);
    let model = cx.pins.get(pin);
    let volts = |level: Option<&Fact<PinLevel>>| match level?.value {
        PinLevel::Volts(v) => Some((v, level?.source.clone())),
        _ => None,
    };
    let low = volts(model.and_then(|m| m.vil.as_ref()));
    let high = volts(model.and_then(|m| m.vih.as_ref()));
    let (Some((low, _)), Some((high, source))) = (low, high) else {
        return Err(Missing::new(format!(
            "No source states the enable levels of {name} in volts: a part file for its MPN can."
        )));
    };
    let spread = Spread::new(low, f64::midpoint(low, high), high);
    let mut known = Known::input(format!("{name} threshold"), spread, Unit::Volt, source);
    let rule = "halfway between the levels that are low and high for certain".to_owned();
    known.inputs.push(Input::new(
        format!("{name} usual threshold"),
        Value::number(Spread::exact(spread.nominal), Unit::Volt),
        Provenance::Assumed { rule },
    ));
    Ok(known)
}

/// Whether a part works at the voltage that the supply falls to
fn verdict(level: &Reading, at: &Reading) -> Value {
    match (level, at) {
        (Err(missing), _) | (_, Err(missing)) => Value::unknown(missing.0.clone()),
        (Ok(level), Ok(at)) if level.spread.nominal >= at.spread.high => Value::text("in range"),
        (Ok(level), Ok(at)) if level.spread.nominal < at.spread.low => Value::text("out of range"),
        _ => Value::text("depends on tolerances"),
    }
}

/// A phrase as it follows a colon
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_lowercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    #[test]
    fn a_linear_regulator_follows_less_its_dropout() {
        // 3.3 V with 0.3 V of dropout: holds down to 3.6 V, gives 2.7 V from 3 V
        close(Follows::Drop.output(5.0, 3.3, 0.3), 3.3);
        close(Follows::Drop.output(3.0, 3.3, 0.3), 2.7);
        close(Follows::Drop.output(0.1, 3.3, 0.3), 0.0);
        close(Follows::Drop.input_for(3.3, 0.3), 3.6);
    }

    #[test]
    fn a_buck_converter_follows_by_its_duty() {
        // 3.3 V at 90 % at most: holds down to 3.6667 V, gives 2.7 V from 3 V
        close(Follows::Duty.output(5.0, 3.3, 0.9), 3.3);
        close(Follows::Duty.output(3.0, 3.3, 0.9), 2.7);
        close(Follows::Duty.input_for(3.3, 0.9), 3.3 / 0.9);
    }

    #[test]
    fn a_boost_converter_holds() {
        close(Follows::Holds.output(0.9, 5.0, 1.0), 5.0);
        assert!(Follows::Holds.input_for(5.0, 1.0).is_nan());
    }

    #[test]
    fn the_dropout_goes_with_the_load() {
        // 375 mV at 300 mA is 62.5 mV at 50 mA, and never more than at full load
        close(dropout_at(0.375, 0.05, 0.3), 0.0625);
        close(dropout_at(0.375, 0.6, 0.3), 0.375);
    }
}
