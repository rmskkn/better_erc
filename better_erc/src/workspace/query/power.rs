//! The power view: what brings each rail up, what it supplies, and which rails are off in a power state.

use super::{Named, On, Selection, Supply, SwitchOff};
use crate::workspace::ProjectName;
use erc_analysis::feed::SourceKind;
use erc_analysis::power_states::{Cause, Control, Feed, PowerState};
use erc_analysis::power_tree::{Converter, ConverterKind, Span};
use erc_model::NetId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The supplies of one circuit: linked boards are one
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PowerGraph {
    pub project: ProjectName,
    /// The board, or the project's board with those linked to it
    pub name: String,
    /// Every state the design can be in, everything on first
    pub states: Vec<PowerStateRow>,
    /// The state the levels are of: the chosen one, else everything on
    pub state: Option<String>,
    /// Where power enters: connectors and batteries
    pub sources: Vec<PowerSourceRow>,
    /// The parts that make one rail from another
    pub converters: Vec<ConverterRow>,
    /// What brings a net up from another one: converters, switches, diodes and passive links. Those between nets that
    /// power never reaches are left out.
    pub feeds: Vec<FeedRow>,
    /// Every rail and every other net that power reaches in some state
    pub rails: Vec<RailRow>,
}

/// A power state and what sets it apart from everything on
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerStateRow {
    pub name: String,
    /// The pins whose feeds are switched off
    pub switched_off: Vec<Named>,
    /// The connectors unplugged and the batteries removed
    pub absent: Vec<Named>,
    /// The parts that may be off: what controls them is not known
    pub unclear: Vec<Named>,
}

/// A connector or battery that brings power
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSourceRow {
    pub part: Named,
    pub kind: SourceKind,
    pub rails: Vec<Named>,
}

/// A regulator, charger or load switch
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConverterRow {
    pub part: Named,
    pub kind: ConverterKind,
    pub inputs: Vec<Named>,
    pub output: Option<Named>,
    pub enable: Option<Named>,
}

/// A part that brings one net up from another
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedRow {
    pub part: Named,
    pub from: Named,
    pub to: Named,
    /// The enable, gate or base that switches it
    pub enable: Option<Named>,
    pub control: FeedControl,
    /// What says so (`rule ...`), with the reason when the control is not known
    pub because: String,
}

/// When a feed passes power
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "when")]
pub enum FeedControl {
    Always,
    Never,
    /// While all `rails` are on
    RailsOn {
        rails: Vec<Named>,
    },
    /// While not all `rails` are on
    RailsOff {
        rails: Vec<Named>,
    },
    /// While a pin holds its line high
    High {
        driver: Named,
    },
    /// While a pin holds its line low
    Low {
        driver: Named,
    },
    Unknown,
}

/// A net that carries a supply
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RailRow {
    pub net: Named,
    /// The boards it runs on
    pub boards: Vec<String>,
    /// Its nominal voltage: in the state where the project gives one for it, else with everything on
    pub volts: Option<f64>,
    /// Its lowest and highest voltage with the nominal one
    pub span: Option<Span>,
    /// What states the voltage (`sch`: its name; `project`, `derived`)
    pub volts_from: Option<String>,
    /// Whether it is on in the state
    pub supply: Supply,
    /// The power states that switch it off, or why none does
    pub switch_off: SwitchOff,
    /// The parts it supplies
    pub loads: Vec<Named>,
}

impl Selection {
    /// The supplies of each circuit with a selected board, whole: power does not end at a board's edge
    pub fn power(&self) -> Vec<PowerGraph> {
        let circuits = self.projects.iter().flat_map(|s| s.circuits());
        circuits.map(|on| on.power_graph()).collect()
    }
}

impl On<'_> {
    fn power_graph(&self) -> PowerGraph {
        let analyses = &self.circuit.analyses;
        let states = &analyses.power_states;
        let chosen = self.circuit.state(self.selected.power_state.as_deref());
        let feed_ends = states.feeds.iter().flat_map(|f| [f.from, f.to]);
        let mut nets: BTreeSet<NetId> = analyses.power.rails.keys().copied().collect();
        nets.extend(feed_ends.filter(|n| self.level(*n).is_some()));
        PowerGraph {
            project: self.selected.snapshot.project.clone(),
            name: self.circuit.on().name.clone(),
            states: self
                .circuit
                .states()
                .iter()
                .map(|s| self.power_state(s))
                .collect(),
            state: chosen.map(|s| s.name.clone()),
            sources: states
                .sources
                .iter()
                .map(|s| PowerSourceRow {
                    part: self.part(s.part),
                    kind: s.kind,
                    rails: self.nets(&s.nets),
                })
                .collect(),
            converters: analyses
                .power_tree
                .converters
                .iter()
                .map(|c| self.converter(c))
                .collect(),
            feeds: states
                .feeds
                .iter()
                .filter(|f| nets.contains(&f.from) && nets.contains(&f.to))
                .map(|f| self.feed(f))
                .collect(),
            rails: nets.into_iter().map(|n| self.rail(n)).collect(),
        }
    }

    pub(super) fn nets(&self, nets: &BTreeSet<NetId>) -> Vec<Named> {
        nets.iter().map(|n| self.net(*n)).collect()
    }

    fn power_state(&self, state: &PowerState) -> PowerStateRow {
        let mut row = PowerStateRow {
            name: state.name.clone(),
            switched_off: Vec::new(),
            absent: Vec::new(),
            unclear: Vec::new(),
        };
        for cause in &state.causes {
            match cause {
                Cause::SwitchedOff(pin) => row.switched_off.push(self.pin(*pin)),
                Cause::Absent(part) => row.absent.push(self.part(*part)),
                Cause::Unclear(part) => row.unclear.push(self.part(*part)),
            }
        }
        row
    }

    fn converter(&self, c: &Converter) -> ConverterRow {
        ConverterRow {
            part: self.part(c.part),
            kind: c.kind,
            inputs: self.nets(&c.inputs),
            output: c.output.map(|n| self.net(n)),
            enable: c.enable.map(|p| self.pin(p)),
        }
    }

    fn feed(&self, f: &Feed) -> FeedRow {
        let control = match &f.control.value {
            Control::Always => FeedControl::Always,
            Control::Never => FeedControl::Never,
            Control::Unknown => FeedControl::Unknown,
            Control::Rails { rails, inverted } => {
                let rails = self.nets(rails);
                if *inverted {
                    FeedControl::RailsOff { rails }
                } else {
                    FeedControl::RailsOn { rails }
                }
            }
            Control::Driven { driver, high, .. } => {
                let driver = self.pin(*driver);
                if *high {
                    FeedControl::High { driver }
                } else {
                    FeedControl::Low { driver }
                }
            }
        };
        FeedRow {
            part: self.part(f.part),
            from: self.net(f.from),
            to: self.net(f.to),
            enable: f.enable.map(|p| self.pin(p)),
            control,
            because: f.control.source.to_string(),
        }
    }

    fn rail(&self, net: NetId) -> RailRow {
        let tree = &self.circuit.analyses.power_tree;
        let design = &self.selected.snapshot.design;
        let state = self.circuit.state(self.selected.power_state.as_deref());
        let of_state = state.and_then(|s| Some((s.voltage(net)?, s.source.as_ref()?)));
        let usual = || tree.voltage(net).map(|v| (v.value.0, &v.source));
        let voltage = of_state.or_else(usual);
        let board = self.circuit.on();
        let loads: BTreeMap<_, _> = tree
            .loads
            .get(&net)
            .into_iter()
            .flatten()
            .map(|pin| board.pin(*pin).part)
            .map(|part| (part, self.part(part)))
            .collect();
        let boards: BTreeSet<_> = self.circuit.members(net).iter().map(|m| m.0).collect();
        RailRow {
            net: self.net(net),
            boards: boards
                .into_iter()
                .map(|b| design.board(b).name.clone())
                .collect(),
            volts: voltage.map(|(span, _)| span.nominal),
            span: voltage.map(|(span, _)| span),
            volts_from: voltage.map(|(_, source)| source.kind().to_owned()),
            supply: self.supply(net).unwrap_or_else(|| Supply::Unknown {
                reason: "no power state is known".to_owned(),
                causes: Vec::new(),
            }),
            switch_off: self.switch_off(net),
            loads: loads.into_values().collect(),
        }
    }
}
