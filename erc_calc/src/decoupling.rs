//! Decoupling (RPT-1): the capacitance between each rail and its ground, and what is left of it at the voltage of the
//! rail.
//!
//! A capacitor counts when one end is on the rail and the other on a ground of the same circuit. These do not:
//!
//! - a capacitor on a signal, between two rails, or in series with a resistor (a filter, a snubber, a damping network)
//! - one across an isolation barrier, or to a chassis or another ground that the parts on the rail do not use
//! - one behind a bead, an inductor, a resistor or a fuse: that net is a rail with an entry of its own
//!
//! [`Bias`] and [`farads_left`] have the formulas, on plain numbers.

use crate::circuit::Circuit;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Input, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::calc::bias::fraction_left;
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::power::GroundKind;
use erc_model::part_data::BiasCurve;
use erc_model::passive::{DielectricClass, PassiveParam, Technology};
use erc_model::{NetId, PartClass, PartId, Provenance};
use erc_parts::db::entries_of;
use erc_parts::mpn::mpns;
use std::collections::{BTreeMap, BTreeSet};

/// The loss of a class 2 ceramic at its rated voltage when no source has its curve, percent; `DEC-6` assumes the same
const LOSS_ASSUMED: f64 = 50.0;
/// Below this many farads, a ceramic of unknown rated voltage counts in full: `DEC-6` has the same limit
const SMALL: f64 = 1e-6;
/// How far the curve goes past the voltage on the board
const CURVE_PAST: f64 = 1.25;
/// Enough for the bends of a bias curve
const CURVE_POINTS: usize = 101;

/// The capacitance on each rail, derated at its working voltage.
pub static CALC: Calculation = Calculation {
    name: "decoupling",
    title: "Decoupling",
    summary: "The capacitance on each rail, derated at its working voltage.",
    features: &["RPT-1"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[InputSpec {
    key: "bias_loss",
    title: "Loss at the rated voltage",
    help: "The share of its capacitance that a ceramic capacitor loses at its rated voltage, for those without a bias curve. Without it, 50 % is assumed.",
    kind: InputKind::Number {
        unit: Unit::Percent,
        default: None,
        min: 0.0,
        max: 100.0,
    },
}];

/// What a DC voltage does to the capacitance of a capacitor
#[derive(Clone, Debug, PartialEq)]
pub enum Bias {
    /// It keeps its value: a class 1 ceramic, a film or an electrolytic capacitor
    Keeps,
    /// It follows the curve of its maker; with a curve for each of several order codes, the one that keeps the least
    Curves(Vec<BiasCurve>),
    /// The same with the order code that keeps the most
    MostOf(Vec<BiasCurve>),
    /// It is assumed to lose in proportion to the voltage, up to a loss given for its rated voltage
    Proportional { rated: f64 },
}

impl Bias {
    /// The fraction of the capacitance left at `volts` of either sign; `loss` is that at the rated voltage in percent.
    ///
    /// The straight line is the estimate of the check `DEC-6`. A real curve bends: `GMK316BJ106ML`, rated 35 V, keeps
    /// 0.48 at 10 V (Taiyo Yuden data 24HA08, DC bias characteristic p. 2) where the line with 50 % gives 0.86.
    pub fn left(&self, volts: f64, loss: f64) -> f64 {
        match self {
            Bias::Keeps => 1.0,
            Bias::Curves(curves) => {
                let left = curves.iter().filter_map(|c| fraction_left(c, volts));
                left.fold(1.0, f64::min)
            }
            Bias::MostOf(curves) => {
                let left = curves.iter().filter_map(|c| fraction_left(c, volts));
                left.reduce(f64::max).unwrap_or(1.0)
            }
            Bias::Proportional { rated } => 1.0 - loss / 100.0 * (volts.abs() / rated).min(1.0),
        }
    }
}

/// What capacitors in parallel have left at `volts` together, farads: capacitances in parallel add up
pub fn farads_left(farads: &[f64], biases: &[&Bias], volts: f64, loss: f64) -> f64 {
    let each = farads.iter().zip(biases);
    each.map(|(c, bias)| c * bias.left(volts, loss)).sum()
}

/// Nets that are one rail: 0 Ω resistors, closed jumpers and net ties join them
struct Rail {
    /// The one that names the rail first
    nets: Vec<NetId>,
    /// What joins them
    ties: BTreeSet<PartId>,
}

impl Rail {
    fn main(&self) -> NetId {
        self.nets[0]
    }

    /// The rails of a board, each net in one of them
    fn all(cx: &Circuit) -> Vec<Rail> {
        // A link says nothing of a solder jumper that is drawn open; its channel does
        let is_closed = |link: &Link| {
            link.transparent()
                && cx.conduction.edges_at(link.a).any(|edge| {
                    edge.part == link.part
                        && edge.far(link.a) == link.b
                        && matches!(edge.element, Element::Short | Element::Resistor(_))
                })
        };
        let mut seen: BTreeSet<NetId> = BTreeSet::new();
        let mut rails = Vec::new();
        for net in cx.power.rails.keys() {
            if seen.contains(net) {
                continue;
            }
            let region = cx.feeds.region([*net], &is_closed);
            let ties = region.values().flatten().copied().collect();
            let mut nets: Vec<NetId> = region.into_keys().collect();
            nets.sort_by_key(|n| (cx.power.volts(*n).is_none(), !cx.power.is_rail(*n), *n));
            seen.extend(nets.iter().copied());
            rails.push(Rail { nets, ties });
        }
        rails
    }

    /// The grounds that the ICs on the rail return to. An IC on two separate grounds, such as an isolator, does not
    /// tell which one is the rail's.
    fn grounds(&self, cx: &Circuit) -> BTreeSet<NetId> {
        let pins = self.nets.iter().flat_map(|n| net_pins(cx.board(), *n));
        let parts: BTreeSet<PartId> = pins.map(|p| cx.board().pin(p).part).collect();
        let mut own = BTreeSet::new();
        for part in parts {
            if !cx.view.fitted(part) || !cx.classes.get(part).is_ic() {
                continue;
            }
            let nets = part_nets(cx.board(), part);
            let groups: BTreeSet<&BTreeSet<NetId>> = nets
                .into_iter()
                .filter_map(|n| Some(&cx.power.ground_group(n)?.grounds))
                .collect();
            if groups.len() == 1 {
                own.extend(groups.into_iter().flatten().copied());
            }
        }
        own
    }

    /// The parts that take their supply from it
    fn loads(&self, cx: &Circuit) -> BTreeSet<PartId> {
        let pins = self.nets.iter().filter_map(|n| cx.tree.loads.get(n));
        pins.flatten().map(|p| cx.board().pin(*p).part).collect()
    }
}

/// Whether every ground joined to this one is a chassis or the protective earth, which carries no supply current
fn is_chassis(cx: &Circuit, ground: NetId) -> bool {
    let is_shield = |net: &NetId| {
        let kind = cx.power.grounds.get(net).map(|g| g.kind);
        matches!(kind, Some(GroundKind::Chassis | GroundKind::Earth))
    };
    match cx.power.ground_group(ground) {
        Some(group) => group.grounds.iter().all(is_shield),
        None => is_shield(&ground),
    }
}

/// The order codes a capacitor may be bought by: its MPN fields, else its value
fn codes<'a>(cx: &Circuit<'a>, part: PartId) -> Vec<&'a str> {
    let named: Vec<&str> = mpns(cx.view, part).into_iter().map(|(_, n)| n).collect();
    if named.is_empty() {
        let value = cx.view.value_text(part).map(str::trim);
        return value.filter(|v| !v.is_empty()).into_iter().collect();
    }
    named
}

/// The bias curves of the order codes on a board and where each is from
struct Curves<'a>(BTreeMap<&'a str, (BiasCurve, Provenance)>);

impl<'a> Curves<'a> {
    /// Reads them all at once: each call of [`entries_of`] reads the project's part files
    fn of(cx: &Circuit<'a>) -> Curves<'a> {
        let edges = cx.conduction.edges.iter();
        let capacitors = edges.filter(|e| matches!(e.element, Element::Capacitor(_)));
        let all: BTreeSet<&str> = capacitors.flat_map(|e| codes(cx, e.part)).collect();
        let all: Vec<&str> = all.into_iter().collect();
        let entries = entries_of(cx.part_files, &all);
        let found = all.into_iter().zip(entries).filter_map(|(code, entry)| {
            let entry = entry?;
            let source = Provenance::PartDb {
                file: entry.file,
                entry: format!("{} bias", entry.entry),
            };
            Some((code, (entry.data.bias?, source)))
        });
        Curves(found.collect())
    }
}

/// What is known of the loss of a capacitor
#[derive(Clone)]
struct Loss {
    bias: Bias,
    /// What the table says it rests on
    basis: &'static str,
    /// The sources, for the figures that use it
    inputs: Vec<Input>,
    /// It keeps its value only because it is small
    is_small: bool,
    /// Its order codes without a curve, where another one has it
    uncurved: Vec<String>,
}

impl Loss {
    fn keeps(basis: &'static str) -> Loss {
        Loss {
            bias: Bias::Keeps,
            basis,
            inputs: Vec::new(),
            is_small: false,
            uncurved: Vec::new(),
        }
    }

    /// By the curves of its order codes; `None` when none of them has one
    fn by_curve(cx: &Circuit, curves: &Curves, part: PartId) -> Option<Loss> {
        let name = format!("{} bias curve", cx.part_name(part));
        let mut found = Vec::new();
        let mut inputs = Vec::new();
        let mut uncurved = Vec::new();
        for code in codes(cx, part) {
            let Some((curve, source)) = curves.0.get(code) else {
                uncurved.push(code.to_owned());
                continue;
            };
            let doc = Value::text(curve.doc.clone());
            inputs.push(Input::new(name.clone(), doc, source.clone()));
            found.push(curve.clone());
        }
        (!found.is_empty()).then_some(Loss {
            bias: Bias::Curves(found),
            basis: "bias curve",
            inputs,
            is_small: false,
            uncurved,
        })
    }

    /// By the maker's curve, else by what the capacitor is made of and its rated voltage
    fn of(
        cx: &Circuit,
        curves: &Curves,
        part: PartId,
        farads: &Reading,
        rated: &Reading,
    ) -> Result<Loss, Missing> {
        if let Some(loss) = Loss::by_curve(cx, curves, part) {
            return Ok(loss);
        }
        let name = cx.part_name(part);
        let passive = cx.tech.get(part);
        let is_ceramic = match passive.and_then(|p| p.technology()) {
            Some(technology) => matches!(technology, Technology::Mlcc | Technology::CeramicDisc),
            None => cx.classes.get(part) != PartClass::Capacitor { polarized: true },
        };
        if !is_ceramic {
            return Ok(Loss::keeps("no loss: not a ceramic"));
        }
        if passive.and_then(|p| p.dielectric_class()) == Some(DielectricClass::Class1) {
            return Ok(Loss::keeps("no loss: class 1 ceramic"));
        }
        if let Ok(known) = rated
            && known.spread.nominal > 0.0
        {
            return Ok(Loss {
                bias: Bias::Proportional {
                    rated: known.spread.nominal,
                },
                inputs: known.inputs.clone(),
                ..Loss::keeps("assumed loss")
            });
        }
        if farads.as_ref().is_ok_and(|c| c.spread.nominal < SMALL) {
            let rule = "no loss, for a ceramic below 1 µF of unknown rated voltage".to_owned();
            return Ok(Loss {
                inputs: vec![Input::new(
                    format!("{name} loss"),
                    Value::text("none"),
                    Provenance::Assumed { rule },
                )],
                is_small: true,
                ..Loss::keeps("counted in full: small, rated voltage unknown")
            });
        }
        Err(Missing::new(format!(
            "What {name} loses with the voltage is not known: a part file with its bias curve would tell it, or its rated voltage in a `Voltage` field for an estimate."
        )))
    }
}

/// A capacitor between the rail and its ground
#[derive(Clone)]
struct Cap {
    part: PartId,
    farads: Reading,
    rated: Reading,
    loss: Result<Loss, Missing>,
}

impl Cap {
    fn of(cx: &Circuit, curves: &Curves, part: PartId, nets: &[NetId]) -> Cap {
        let rated = cx.param(part, PassiveParam::RatedVoltage, Unit::Volt, f64::min);
        let farads = match is_single(cx, part, nets) {
            true => cx.main_value(part),
            // Its value is that of one element, and `Conduction` keeps one of several between the same two nets
            false => Err(Missing::new(format!(
                "{} is an array with several pins on the rail or the ground: how many of its elements are between them is not read.",
                cx.part_name(part)
            ))),
        };
        Cap {
            part,
            loss: Loss::of(cx, curves, part, &farads, &rated),
            farads,
            rated,
        }
    }

    /// The same with the most that can be left of it: in full where an order code has no curve
    fn at_most(&self) -> Cap {
        let loss = match &self.loss {
            Ok(loss) if loss.uncurved.is_empty() => match &loss.bias {
                Bias::Curves(curves) => Loss {
                    bias: Bias::MostOf(curves.clone()),
                    ..loss.clone()
                },
                _ => Loss::keeps("in full"),
            },
            _ => Loss::keeps("in full"),
        };
        Cap {
            loss: Ok(loss),
            ..self.clone()
        }
    }

    fn is_assumed(&self) -> bool {
        let loss = self.loss.as_ref();
        loss.is_ok_and(|l| matches!(l.bias, Bias::Proportional { .. }))
    }
}

/// Whether a capacitor has one element on the rail: two terminals, or one pin on the rail and one on a ground
fn is_single(cx: &Circuit, part: PartId, nets: &[NetId]) -> bool {
    let pins = &cx.board().part(part).pins;
    let on = |is_there: &dyn Fn(NetId) -> bool| {
        let there = pins.iter().filter_map(|p| cx.board().pin(*p).net);
        there.filter(|n| is_there(*n)).count()
    };
    pins.len() == 2 || (on(&|n| nets.contains(&n)) == 1 && on(&|n| cx.power.is_ground(n)) == 1)
}

/// A rail with its capacitors and what is known of them
struct Found<'a> {
    cx: &'a Circuit<'a>,
    rail: &'a Rail,
    caps: Vec<Cap>,
    /// Capacitors to a ground that is not the rail's
    others: Vec<(PartId, NetId)>,
    volts: Reading,
    /// What a ceramic without a curve loses at its rated voltage, percent
    loss: Reading,
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let rails = Rail::all(cx);
    let curves = Curves::of(cx);
    let mut entries = Vec::new();
    let mut bare = Vec::new();
    for rail in &rails {
        let found = Found::of(cx, &curves, rail, inputs);
        if !found.caps.is_empty() {
            entries.push(found.entry());
            continue;
        }
        let loads = rail.loads(cx);
        if !loads.is_empty() {
            bare.push(format!(
                "{} has no capacitor to its ground, and it supplies {}.",
                cx.net_name(rail.main()),
                names(cx, loads)
            ));
        }
    }
    let mut answer = Answer::of(
        entries,
        "The board has no rail with a capacitor to its ground.",
    );
    answer.notes.extend(bare);
    answer
}

fn names(cx: &Circuit, parts: impl IntoIterator<Item = PartId>) -> String {
    let names: Vec<&str> = parts.into_iter().map(|p| cx.part_name(p)).collect();
    names.join(", ")
}

impl<'a> Found<'a> {
    fn of(cx: &'a Circuit<'a>, curves: &Curves, rail: &'a Rail, inputs: &Inputs) -> Found<'a> {
        let own = rail.grounds(cx);
        let is_own = |ground: NetId| match own.is_empty() {
            true => !is_chassis(cx, ground),
            false => own.contains(&ground),
        };
        let mut parts = BTreeSet::new();
        let mut others = BTreeMap::new();
        for net in &rail.nets {
            for edge in cx.conduction.edges_at(*net) {
                let far = edge.far(*net);
                if !matches!(edge.element, Element::Capacitor(_)) || !cx.power.is_ground(far) {
                    continue;
                }
                if is_own(far) {
                    parts.insert(edge.part);
                } else {
                    others.insert(edge.part, far);
                }
            }
        }
        let given = inputs.known("bias_loss", "Loss at the rated voltage");
        let assumed = || {
            Known::assumed(
                "Loss at the rated voltage",
                Spread::exact(LOSS_ASSUMED),
                Unit::Percent,
                "50 % for a ceramic capacitor without a bias curve, and less in proportion below its rated voltage",
            )
        };
        Found {
            cx,
            rail,
            caps: parts
                .into_iter()
                .map(|p| Cap::of(cx, curves, p, &rail.nets))
                .collect(),
            others: others.into_iter().collect(),
            volts: cx.volts(rail.main()),
            loss: Ok(given.unwrap_or_else(assumed)),
        }
    }

    /// A value of `caps` at the voltage of the rail. `formula` gets their capacitances and what is left of them
    /// together. The voltage and the assumed loss count only where a capacitor needs them.
    fn at_volts(&self, unit: Unit, caps: &[Cap], formula: impl Fn(&[f64], f64) -> f64) -> Reading {
        let mut losses: Vec<&Loss> = Vec::new();
        for cap in caps {
            losses.push(cap.loss.as_ref().map_err(Clone::clone)?);
        }
        let biases: Vec<&Bias> = losses.iter().map(|l| &l.bias).collect();
        let unused: Reading = Ok(Known {
            spread: Spread::exact(0.0),
            unit: Unit::One,
            inputs: Vec::new(),
        });
        let loses = biases.iter().any(|b| **b != Bias::Keeps);
        let is_assumed = caps.iter().any(Cap::is_assumed);
        let volts = if loses { &self.volts } else { &unused };
        let loss = if is_assumed { &self.loss } else { &unused };
        let farads = caps.iter().map(|c| &c.farads);
        let from: Vec<&Reading> = [volts, loss].into_iter().chain(farads).collect();
        let mut known = compute(unit, &from, |v| {
            let farads = &v[2..];
            formula(farads, farads_left(farads, &biases, v[0], v[1]))
        })?;
        for input in losses.iter().flat_map(|l| &l.inputs) {
            if !known.inputs.contains(input) {
                known.inputs.push(input.clone());
            }
        }
        Ok(known)
    }

    fn entry(&self) -> Entry {
        let cx = self.cx;
        let mut entry = Entry::new(cx.net_name(self.rail.main()))
            .about(self.rail.nets.iter().copied())
            .about(self.caps.iter().map(|c| c.part))
            .about(self.rail.ties.iter().copied());
        entry.figures = self.figures();
        entry.tables.push(self.table());
        entry.curves.extend(self.curve());
        entry.notes = self.notes();
        entry
    }

    fn figures(&self) -> Vec<Figure> {
        let farads: Vec<&Reading> = self.caps.iter().map(|c| &c.farads).collect();
        let nominal = compute(Unit::Farad, &farads, |c| c.iter().sum());
        let most: Vec<Cap> = self.caps.iter().map(Cap::at_most).collect();
        vec![
            Figure::new(
                "Capacitance at the rail voltage",
                "What is left of the capacitance between the rail and its ground when the rail has its voltage: a ceramic capacitor loses capacitance with the DC voltage across it.",
                &self.at_volts(Unit::Farad, &self.caps, |_, left| left),
            ),
            Figure::new(
                "Capacitance",
                "The values of all capacitors between the rail and its ground added up, without a loss by the voltage.",
                &nominal,
            ),
            Figure::new(
                "At most at the rail voltage",
                "The most that can be left at the rail voltage: only the losses that a bias curve states are taken off, those of the order code that keeps the most, and every other capacitor counts in full.",
                &self.at_volts(Unit::Farad, &most, |_, left| left),
            ),
            Figure::new(
                "Share left",
                "The capacitance at the rail voltage as a share of the values added up.",
                &self.at_volts(Unit::Percent, &self.caps, percent_left),
            ),
            Figure::new(
                "Rail voltage",
                "The DC voltage across the capacitors.",
                &self.volts,
            ),
        ]
    }

    fn table(&self) -> Table {
        let mut table = Table::new(
            "Capacitors",
            &[
                ("Part", "A capacitor between the rail and its ground"),
                ("Value", "The capacitance without a voltage"),
                ("Role", "What the circuit around it uses it for"),
                ("Rated voltage", "The highest DC voltage it is made for"),
                ("Share left", "What the rail voltage leaves of its value"),
                ("Left", "Its capacitance at the rail voltage"),
                ("Based on", "Where the loss comes from"),
            ],
        );
        for cap in &self.caps {
            let one = std::slice::from_ref(cap);
            let role = self.cx.roles.get(cap.part).first();
            let basis = cap.loss.as_ref().map_or("not known", |l| l.basis);
            table.row(vec![
                Cell::item(cap.part),
                cap.farads.clone().into(),
                Cell::text(role.map_or("not recognized", |r| r.value.role.name())),
                cap.rated.clone().into(),
                self.at_volts(Unit::Percent, one, percent_left).into(),
                self.at_volts(Unit::Farad, one, |_, left| left).into(),
                Cell::text(basis),
            ]);
        }
        table
    }

    /// The capacitance over the rail voltage; none when no capacitor loses any or something is not known
    fn curve(&self) -> Option<Curve> {
        let volts = self.volts.as_ref().ok()?.spread.nominal;
        let loss = self.loss.as_ref().ok()?.spread.nominal;
        let mut farads = Vec::new();
        let mut biases = Vec::new();
        for cap in &self.caps {
            farads.push(cap.farads.as_ref().ok()?.spread.nominal);
            biases.push(&cap.loss.as_ref().ok()?.bias);
        }
        if volts == 0.0 || biases.iter().all(|b| **b == Bias::Keeps) {
            return None;
        }
        let left = |v: f64| farads_left(&farads, &biases, v, loss);
        let end = volts * CURVE_PAST;
        let (from, to) = (end.min(0.0), end.max(0.0));
        let nominal: f64 = farads.iter().sum();
        let x = Axis::linear("Rail voltage", Unit::Volt);
        let y = Axis::linear("Capacitance", Unit::Farad);
        let curve = Curve::new("Capacitance over the rail voltage", x, y)
            .line("Without a loss", (from, to, 2), |_| nominal)
            .line("Left", (from, to, CURVE_POINTS), left)
            .mark("On this board", volts, left(volts));
        Some(curve)
    }

    /// The names of the capacitors that `is_one` picks; `None` when it picks none
    fn those(&self, is_one: impl Fn(&Cap) -> bool) -> Option<String> {
        let parts: Vec<PartId> = self
            .caps
            .iter()
            .filter(|c| is_one(c))
            .map(|c| c.part)
            .collect();
        (!parts.is_empty()).then(|| names(self.cx, parts))
    }

    fn notes(&self) -> Vec<String> {
        let cx = self.cx;
        let mut notes = Vec::new();
        if self.rail.nets.len() > 1 {
            let nets: Vec<&str> = self.rail.nets.iter().map(|n| cx.net_name(*n)).collect();
            notes.push(format!(
                "These nets are one rail: {}. {} joins them.",
                nets.join(", "),
                names(cx, self.rail.ties.iter().copied())
            ));
        }
        if let Some(parts) = self.those(Cap::is_assumed) {
            notes.push(format!(
                "No source has the bias curve of {parts}, so the loss is an estimate. A large value in a small case can lose much more."
            ));
        }
        let is_small = |c: &Cap| c.loss.as_ref().is_ok_and(|l| l.is_small);
        if let Some(parts) = self.those(is_small) {
            notes.push(format!(
                "The rated voltage of {parts} is not known. A ceramic capacitor below 1 µF counts in full then."
            ));
        }
        for cap in &self.caps {
            if let Ok(loss) = &cap.loss
                && !loss.uncurved.is_empty()
            {
                notes.push(format!(
                    "{} may also be {}, for which no source has a bias curve. It can lose more than the figures say.",
                    cx.part_name(cap.part),
                    loss.uncurved.join(" or ")
                ));
            }
        }
        if self
            .those(|c| c.loss.as_ref().is_ok_and(|l| l.bias != Bias::Keeps))
            .is_some()
        {
            notes.push(
                "Temperature and age take more off a ceramic capacitor. The figures do not include that."
                    .to_owned(),
            );
        }
        for (part, ground) in &self.others {
            notes.push(format!(
                "{} goes to {}, which is not the ground of this rail. It does not count.",
                cx.part_name(*part),
                cx.net_name(*ground)
            ));
        }
        notes.extend(self.neighbours());
        notes
    }

    /// The rails behind a part that parts them for fast currents, each a sentence
    fn neighbours(&self) -> Vec<String> {
        let cx = self.cx;
        let nets = &self.rail.nets;
        let parts_them = |link: &&Link| {
            let is_filter = match link.kind {
                LinkKind::Ferrite | LinkKind::Inductor | LinkKind::Fuse => true,
                LinkKind::Resistor => link.ohms != Some(0.0),
                _ => false,
            };
            is_filter && nets.contains(&link.a) != nets.contains(&link.b)
        };
        let links = cx.feeds.links.iter().filter(parts_them);
        let far = links.map(|l| (l.part, if nets.contains(&l.a) { l.b } else { l.a }));
        far.filter(|(_, net)| cx.power.is_rail(*net))
            .map(|(part, net)| {
                format!(
                    "{} leads to {}. The capacitors there do not count here.",
                    cx.part_name(part),
                    cx.net_name(net)
                )
            })
            .collect()
    }
}

/// What is left as a share of the values added up, percent
fn percent_left(farads: &[f64], left: f64) -> f64 {
    100.0 * left / farads.iter().sum::<f64>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs(), "{a} is not {b}");
    }

    #[test]
    fn a_loss_in_proportion_to_the_voltage() {
        let bias = Bias::Proportional { rated: 10.0 };
        close(bias.left(0.0, 50.0), 1.0);
        // Half of the rated voltage takes half of the 50 %
        close(bias.left(5.0, 50.0), 0.75);
        close(bias.left(-5.0, 50.0), 0.75);
        close(bias.left(10.0, 80.0), 0.2);
        // Above the rated voltage the estimate has no more to say
        close(bias.left(20.0, 50.0), 0.5);
    }

    #[test]
    fn capacitors_in_parallel_add_what_each_has_left() {
        let to = |end: f64| BiasCurve {
            left: vec![[0.0, 1.0], [10.0, end]],
            doc: "TEST p. 1".to_owned(),
        };
        // The order code that keeps the least counts
        let curve = Bias::Curves(vec![to(0.8), to(0.4)]);
        let line = Bias::Proportional { rated: 10.0 };
        // At 5 V: 10 µF × 0.7 + 4 µF × 0.75 + 1 µF
        let left = farads_left(
            &[10e-6, 4e-6, 1e-6],
            &[&curve, &line, &Bias::Keeps],
            5.0,
            50.0,
        );
        close(left, 11e-6);
    }
}
