//! How fast a P-channel MOSFET connects a supply to a load, for `SEQ-4` and `SEQ-6`: its gate network, the
//! capacitance on both sides of it, and the inrush that follows.
//!
//! The turn-on time is an upper bound: the time in which the gate gets nine tenths of its drive through the resistors
//! to its driver, with all gate capacitors and the whole gate charge to move. The load is charged when it ends, so the
//! load's charge over that time is the least the inrush can be on average.

use crate::Ctx;
use crate::drv::drv_gate::{Fet, NETS_MAX, fet};
use crate::finding::FindingBuilder;
use crate::losses::{about, assumed, datasheet};
use crate::meta::{CheckMeta, Param};
use crate::text::designators;
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::power_tree::{ConverterKind, VoltageBy};
use erc_model::class::{Channel, ConnectorKind};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The settings of both checks
pub(super) const PARAMS: &[Param] = &[
    Param {
        name: "dip_max",
        default: 0.1,
        unit: "",
        doc: "the share of its voltage that the supply may lose to the capacitors of the load",
        choices: &[],
    },
    Param {
        name: "supply_response",
        default: 1e-4,
        unit: "s",
        doc: "the time in which the supply in front of the switch makes up for the charge: a slower turn-on passes",
        choices: &[],
    },
    Param {
        name: "gate_charge",
        default: 1e-7,
        unit: "C",
        doc: "the gate charge taken for a MOSFET whose part data gives none",
        choices: &[],
    },
    Param {
        name: "driver_resistance",
        default: 50.0,
        unit: "ohm",
        doc: "the output resistance taken for what drives the gate",
        choices: &[],
    },
    Param {
        name: "connector_load",
        default: 1e-5,
        unit: "F",
        doc: "the capacitance taken for what is plugged into a connector behind the switch: USB allows a device 10 µF. 0 leaves connectors out",
        choices: &[],
    },
];

/// Time constants until a gate has nine tenths of its drive
const SETTLED: f64 = 2.3;

/// Capacitors with their sum
#[derive(Default)]
pub(super) struct Bank {
    pub parts: BTreeSet<PartId>,
    pub farads: f64,
}

impl Bank {
    fn add(&mut self, part: PartId, farads: f64) {
        if self.parts.insert(part) {
            self.farads += farads;
        }
    }

    /// The capacitors from any of `nets` to ground. `None` when one has no value.
    fn on(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<Bank> {
        let mut bank = Bank::default();
        for net in nets {
            for edge in cx.conduction().edges_at(*net) {
                if let Element::Capacitor(farads) = edge.element
                    && cx.power().is_ground(edge.far(*net))
                {
                    bank.add(edge.part, farads?);
                }
            }
        }
        Some(bank)
    }
}

/// A P-channel MOSFET between a supply and a load that a driver turns on
pub(super) struct Switch {
    pub fet: Fet,
    pub volts: f64,
    volts_source: Provenance,
    /// The supply and the load, each with the nets joined to it without resistance
    pub from: NetId,
    pub to: NetId,
    to_nets: BTreeSet<NetId>,
    /// The converter that makes the supply
    source: PartId,
    /// What pulls the gate down, and the resistors on the way
    pub driver: PinId,
    pub ohms: f64,
    pub resistors: Vec<PartId>,
    /// From the gate to the supply or ground
    pub still: Bank,
    /// From the gate to the load
    pub to_load: Bank,
    pub load: Bank,
    supply: Bank,
}

/// What a hard turn-on does
pub(super) struct Inrush {
    pub seconds: f64,
    pub amps: f64,
    /// The voltage that the supply loses
    pub dip: f64,
    charge: Charge,
    /// The capacitance taken for connectors, with them
    plugged: Option<(f64, BTreeSet<PartId>)>,
    supply_amps: Option<(f64, Provenance)>,
}

/// A gate charge with its source
struct Charge {
    coulombs: f64,
    source: Provenance,
}

/// A link that limits no inrush: copper, a 0 Ω resistor, a ferrite, a fuse
fn hard(l: &Link) -> bool {
    l.transparent() || matches!(l.kind, LinkKind::Ferrite | LinkKind::Fuse)
}

/// The high-side P-channel switches of the board whose gate network is understood
pub(super) fn switches(cx: &Ctx) -> Vec<Switch> {
    let mut seen = BTreeSet::new();
    cx.conduction()
        .edges
        .iter()
        .filter_map(|edge| fet(cx, edge))
        .filter(|fet| fet.channel == Channel::P && seen.insert((fet.part, fet.gate, fet.source)))
        .filter_map(|fet| Switch::of(cx, fet))
        .collect()
}

impl Switch {
    fn of(cx: &Ctx, fet: Fet) -> Option<Switch> {
        let power = cx.power();
        let (from, to) = (fet.source, fet.drain);
        let off = |net: NetId| power.is_ground(net) || power.switching_nodes.contains(&net);
        if off(from) || off(to) || power.is_power_net(fet.gate) {
            return None;
        }
        let voltage = |net: NetId| cx.power_tree().voltage(net);
        // Turned round it is a reverse-polarity switch: its load gets the supply through the body diode first
        if voltage(from).is_some_and(|f| f.value.1 == VoltageBy::Passed(to)) {
            return None;
        }
        let stated = voltage(from).or_else(|| voltage(to))?;
        let volts = stated.value.0.nominal;
        let volts_source = stated.source.clone();
        let joined = |net: NetId| -> BTreeSet<NetId> {
            cx.feeds().region([net], &hard).into_keys().collect()
        };
        let (from_nets, to_nets) = (joined(from), joined(to));
        if volts <= 0.0 || !from_nets.is_disjoint(&to_nets) {
            return None;
        }
        // Behind a connector or a battery the capacitance and the speed of the supply are not known
        let source = from_nets
            .iter()
            .filter_map(|net| cx.power_tree().made_by(*net))
            .find(|c| !matches!(c.kind, ConverterKind::LoadSwitch | ConverterKind::Charger))?
            .part;
        let path = GatePath::of(cx, &fet)?;
        let (still, to_load) = gate_capacitors(cx, &fet, &path, &from_nets, &to_nets)?;
        Some(Switch {
            volts,
            volts_source,
            from,
            to,
            driver: path.driver,
            ohms: path.ohms,
            resistors: path.resistors,
            still,
            to_load,
            load: Bank::on(cx, &to_nets)?,
            supply: Bank::on(cx, &from_nets)?,
            to_nets,
            source,
            fet,
        })
    }

    /// Whether a capacitor slows the gate
    pub fn is_slowed(&self) -> bool {
        self.still.farads + self.to_load.farads > 0.0
    }

    /// The gate capacitors, those to the load last
    pub fn gate_capacitors(&self) -> impl Iterator<Item = PartId> + '_ {
        self.still.parts.iter().chain(&self.to_load.parts).copied()
    }

    /// The inrush when the load is charged faster than the supply can follow, out of the supply's own capacitors.
    /// `None` when the supply keeps enough of its voltage, or when what it can deliver is enough.
    pub fn inrush(&self, cx: &Ctx, meta: &'static CheckMeta) -> Option<Inrush> {
        let charge = self.gate_charge(cx, meta);
        let driver = cx.param(meta, "driver_resistance");
        // A capacitor to the load moves by the load's swing as well as by the gate's
        let farads = self.still.farads + 2.0 * self.to_load.farads + charge.coulombs / self.volts;
        let seconds = SETTLED * (self.ohms + driver) * farads;
        if seconds > cx.param(meta, "supply_response") {
            return None;
        }
        let plugged = self.plugged(cx, meta);
        let load = self.load.farads + plugged.as_ref().map_or(0.0, |(farads, _)| *farads);
        if load <= 0.0 {
            return None;
        }
        let share = load / (load + self.supply.farads);
        let amps = load * self.volts / seconds;
        let supply_amps = self.supply_amps(cx);
        let enough = supply_amps.as_ref().is_some_and(|(most, _)| *most >= amps);
        (share > cx.param(meta, "dip_max") && !enough).then_some(Inrush {
            seconds,
            amps,
            dip: share * self.volts,
            charge,
            plugged,
            supply_amps,
        })
    }

    fn gate_charge(&self, cx: &Ctx, meta: &'static CheckMeta) -> Charge {
        let stated = cx
            .part_data()
            .get(self.fet.part)
            .and_then(|entry| entry.data.figures.get("gate_charge"))
            .and_then(|figure| Some((figure.max.or(figure.typ)?, datasheet(figure))));
        let (coulombs, source) = stated.unwrap_or_else(|| {
            (
                cx.param(meta, "gate_charge"),
                assumed(cx, meta, "gate_charge"),
            )
        });
        Charge { coulombs, source }
    }

    /// The connectors that the switch feeds. A card socket is `SEQ-3`'s.
    fn plugged(&self, cx: &Ctx, meta: &'static CheckMeta) -> Option<(f64, BTreeSet<PartId>)> {
        let each = cx.param(meta, "connector_load");
        let connectors: BTreeSet<PartId> = self
            .to_nets
            .iter()
            .flat_map(|net| net_pins(cx.board(), *net))
            .map(|pin| cx.board().pin(pin).part)
            .filter(|part| {
                let class = cx.classes().get(*part);
                let card = PartClass::Connector {
                    kind: Some(ConnectorKind::Card),
                };
                cx.fitted(*part) && class.is_connector() && class != card
            })
            .collect();
        (each > 0.0 && !connectors.is_empty()).then_some((each, connectors))
    }

    /// The rated current of the converter that makes the supply
    fn supply_amps(&self, cx: &Ctx) -> Option<(f64, Provenance)> {
        let entry = cx.part_data().get(self.source)?;
        let figure = entry.data.figures.get("iout_max")?;
        Some((figure.max?, datasheet(figure)))
    }

    /// Adds the switch, what sets its speed and both sides of it to a finding
    pub fn state<'b, 'a>(&self, cx: &Ctx, f: FindingBuilder<'b, 'a>) -> FindingBuilder<'b, 'a> {
        let b = cx.board();
        f.part(self.fet.part)
            .net(self.to)
            .related_nets([self.from, self.fet.gate])
            .related_pins([self.driver])
            .related_parts([self.source])
            .related_parts(self.resistors.iter().copied())
            .related_parts(self.gate_capacitors())
            .related_parts(self.load.parts.iter().copied())
            .fact(
                format!("{} voltage", b.net(self.from).name),
                about(self.volts, Unit::Volt),
                self.volts_source.clone(),
            )
            .input("volts", self.volts)
            .input("gate resistance", self.ohms)
            .input("gate capacitance", self.still.farads + self.to_load.farads)
            .input("load capacitance", self.load.farads)
    }

    /// Adds what an inrush rests on
    pub fn state_inrush<'b, 'a>(
        &self,
        cx: &Ctx,
        meta: &'static CheckMeta,
        inrush: &Inrush,
        f: FindingBuilder<'b, 'a>,
    ) -> FindingBuilder<'b, 'a> {
        let b = cx.board();
        let from = &b.net(self.from).name;
        let sum = |bank: &Bank| Provenance::Derived {
            rule: format!(
                "the nominal values of {}",
                designators(cx, bank.parts.iter().copied())
            ),
        };
        let mut f = self
            .state(cx, f)
            .fact(
                format!("{} gate charge", b.part(self.fet.part).designator),
                nanocoulombs(inrush.charge.coulombs),
                inrush.charge.source.clone(),
            )
            .input("gate charge", inrush.charge.coulombs)
            .fact(
                "driver resistance",
                about(cx.param(meta, "driver_resistance"), Unit::Ohm),
                assumed(cx, meta, "driver_resistance"),
            )
            .fact(
                "largest dip",
                format!("{} %", cx.param(meta, "dip_max") * 100.0),
                cx.param_source(meta, "dip_max"),
            )
            .input("dip_max", cx.param(meta, "dip_max"))
            .input("supply capacitance", self.supply.farads);
        if !self.load.parts.is_empty() {
            let shown = about(self.load.farads, Unit::Farad);
            f = f.fact("load capacitance", shown, sum(&self.load));
        }
        if !self.supply.parts.is_empty() {
            let shown = about(self.supply.farads, Unit::Farad);
            f = f.related_parts(self.supply.parts.iter().copied()).fact(
                format!("{from} capacitance"),
                shown,
                sum(&self.supply),
            );
        }
        if let Some((farads, connectors)) = &inrush.plugged {
            f = f
                .related_parts(connectors.iter().copied())
                .fact(
                    format!(
                        "capacitance behind {}",
                        designators(cx, connectors.iter().copied())
                    ),
                    about(*farads, Unit::Farad),
                    assumed(cx, meta, "connector_load"),
                )
                .input("connector load", farads);
        }
        if let Some((amps, source)) = &inrush.supply_amps {
            f = f
                .fact(
                    format!("{from} supply current"),
                    about(*amps, Unit::Ampere),
                    source.clone(),
                )
                .input("supply current", amps);
        }
        f
    }

    /// `+5V loses 2.4 V to them, and at least 1.2 A flow`, after what the switch does
    pub fn consequence(&self, cx: &Ctx, inrush: &Inrush) -> String {
        let load = match (&inrush.plugged, self.load.parts.is_empty()) {
            (Some((_, connectors)), true) => format!(
                "the capacitors behind {}",
                designators(cx, connectors.iter().copied())
            ),
            (Some((_, connectors)), false) => format!(
                "{} and the capacitors behind {}",
                designators(cx, self.load.parts.iter().copied()),
                designators(cx, connectors.iter().copied())
            ),
            (None, _) => designators(cx, self.load.parts.iter().copied()),
        };
        format!(
            "{load} charge within {} with {} or more, and {} drops by about {}",
            time(inrush.seconds),
            about(inrush.amps, Unit::Ampere),
            cx.board().net(self.from).name,
            about(inrush.dip, Unit::Volt),
        )
    }
}

/// The way from a gate to what pulls it down
struct GatePath {
    driver: PinId,
    ohms: f64,
    resistors: Vec<PartId>,
    /// The nets joined to the gate through resistors, the gate among them
    nets: BTreeSet<NetId>,
}

impl GatePath {
    /// The way of least resistance to a transistor to ground or an output of an IC. `None` without one, when a
    /// resistor has no value, and when the network is too large.
    fn of(cx: &Ctx, fet: &Fet) -> Option<GatePath> {
        let mut reached: BTreeMap<NetId, (f64, Vec<PartId>)> =
            BTreeMap::from([(fet.gate, (0.0, Vec::new()))]);
        let mut open = vec![fet.gate];
        while let Some(net) = open.pop() {
            let (so_far, parts) = reached[&net].clone();
            for edge in cx.conduction().edges_at(net) {
                let ohms = match edge.element {
                    Element::Resistor(ohms) => ohms?,
                    Element::Short => 0.0,
                    _ => continue,
                };
                let far = edge.far(net);
                let total = so_far + ohms;
                let nearer = reached.get(&far).is_none_or(|(known, _)| total < *known);
                if cx.power().is_power_net(far) || !nearer {
                    continue;
                }
                let mut way = parts.clone();
                way.push(edge.part);
                reached.insert(far, (total, way));
                open.push(far);
                if reached.len() > NETS_MAX {
                    return None;
                }
            }
        }
        let (driver, ohms, resistors) = reached
            .iter()
            .filter_map(|(net, (ohms, parts))| Some((pulls_down(cx, fet, *net)?, *ohms, parts)))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some(GatePath {
            driver,
            ohms,
            resistors: resistors.clone(),
            nets: reached.keys().copied().collect(),
        })
    }
}

/// The pin that pulls a net of the gate network low
fn pulls_down(cx: &Ctx, fet: &Fet, net: NetId) -> Option<PinId> {
    let transistor = cx.conduction().edges_at(net).find(|edge| {
        matches!(edge.element, Element::Transistor { .. })
            && edge.part != fet.part
            && cx.power().is_ground(edge.far(net))
    });
    if let Some(edge) = transistor {
        return Some(edge.pin_at(net));
    }
    net_pins(cx.board(), net).find(|pin| {
        let part = cx.board().pin(*pin).part;
        cx.fitted(part)
            && cx.classes().get(part).is_ic()
            && matches!(
                cx.pins().drive(*pin),
                Some(Drive::PushPull | Drive::OpenDrain | Drive::Tristate | Drive::Bidirectional)
            )
    })
}

/// The capacitors at the gate: those to the supply or ground, and those to the load. `None` when one has no value,
/// leads elsewhere, or sits behind a gate resistor, where its effect is not the plain one.
fn gate_capacitors(
    cx: &Ctx,
    fet: &Fet,
    path: &GatePath,
    from: &BTreeSet<NetId>,
    to: &BTreeSet<NetId>,
) -> Option<(Bank, Bank)> {
    let (mut still, mut to_load) = (Bank::default(), Bank::default());
    for net in &path.nets {
        for edge in cx.conduction().edges_at(*net) {
            let Element::Capacitor(farads) = edge.element else {
                continue;
            };
            let far = edge.far(*net);
            if *net != fet.gate {
                return None;
            }
            if to.contains(&far) {
                to_load.add(edge.part, farads?);
            } else if from.contains(&far) || cx.power().is_ground(far) {
                still.add(edge.part, farads?);
            } else {
                return None;
            }
        }
    }
    Some((still, to_load))
}

/// `46 µs`
pub(super) fn time(seconds: f64) -> String {
    let (value, unit) = if seconds < 1e-6 {
        (seconds * 1e9, "ns")
    } else if seconds < 1e-3 {
        (seconds * 1e6, "µs")
    } else if seconds < 1.0 {
        (seconds * 1e3, "ms")
    } else {
        (seconds, "s")
    };
    if value < 10.0 {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}

fn nanocoulombs(coulombs: f64) -> String {
    format!("{} nC", (coulombs * 1e10).round() / 10.0)
}
