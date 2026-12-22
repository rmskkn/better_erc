//! What `RATE-10`, `RATE-13`, `RATE-22` and `RATE-24` share: the network behind one end of a diode as one voltage
//! behind one resistance (its Thévenin equivalent), read from the conduction graph, and the diode's figures from the
//! part database.

use super::rate_11_supply::database;
use crate::finding::FindingBuilder;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// Most parts in a row between a diode and a rail
const PARTS_MAX: usize = 6;

/// A figure of a part with where it is from
pub(crate) struct Rating {
    pub value: f64,
    /// Document, table and page
    pub doc: String,
    pub source: Provenance,
}

/// The limit a part's datasheet states under a figure key
pub(crate) fn rating(cx: &Ctx, part: PartId, key: &str) -> Option<Rating> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get(key)?;
    Some(Rating {
        value: figure.max?,
        doc: figure.doc.clone(),
        source: database(entry),
    })
}

/// A diode's typical forward voltage, else the one its datasheet gives
pub(crate) fn forward_voltage(cx: &Ctx, part: PartId) -> Option<Rating> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get("forward_voltage")?;
    Some(Rating {
        value: figure.typ.or(figure.min).or(figure.max)?,
        doc: figure.doc.clone(),
        source: database(entry),
    })
}

/// A computed value to three digits (`41.2 mA`)
pub(crate) fn about(value: f64, unit: Unit) -> String {
    format_si(format!("{value:.2e}").parse().unwrap_or(value), unit)
}

/// Which way the network is asked to push the end of the diode
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Toward {
    /// As high as its rails go
    High,
    /// As low as its rails go
    Low,
}

/// What the transistors and switches of the network do
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Channels {
    /// Those that push the asked way conduct, the rest are open
    Conducting,
    Open,
}

/// The network behind one end of a diode
#[derive(Clone, Debug, Default)]
pub(crate) struct Behind {
    /// Its voltage without a load
    pub volts: f64,
    /// Its resistance, 0 on a rail
    pub ohms: f64,
    /// The rails and grounds it ends at
    pub rails: BTreeSet<NetId>,
    /// Every net of it, the rails included
    pub nets: BTreeSet<NetId>,
    /// The resistors on the way
    pub resistors: BTreeSet<PartId>,
    /// The diodes in series on the way
    pub diodes: BTreeSet<PartId>,
}

/// Something in the network that the model has no figure for
struct Unknown;

struct Walk<'c, 'a> {
    cx: &'c Ctx<'a>,
    toward: Toward,
    channels: Channels,
    seen: BTreeSet<NetId>,
}

/// The network behind the end of `diode` at `net`; `None` when nothing holds the net, or something on the way has no
/// known voltage or resistance. Loads are left out: they only take current away.
pub(crate) fn behind(
    cx: &Ctx,
    diode: &Edge,
    net: NetId,
    toward: Toward,
    channels: Channels,
) -> Option<Behind> {
    let mut walk = Walk {
        cx,
        toward,
        channels,
        seen: BTreeSet::from([diode.far(net)]),
    };
    walk.node(net, diode, 0).ok().flatten()
}

impl Walk<'_, '_> {
    /// The network at `net`, entered through `from`; `Ok(None)` when nothing holds it
    fn node(&mut self, net: NetId, from: &Edge, depth: usize) -> Result<Option<Behind>, Unknown> {
        let cx = self.cx;
        let power = cx.power();
        if power.switching_nodes.contains(&net) {
            return Err(Unknown);
        }
        if let Some(volts) = level(cx, net, self.toward) {
            return Ok(Some(Behind {
                volts,
                rails: BTreeSet::from([net]),
                nets: BTreeSet::from([net]),
                ..Behind::default()
            }));
        }
        if power.is_rail(net) || depth == PARTS_MAX || !self.seen.insert(net) {
            return Err(Unknown);
        }
        let mut branches = Vec::new();
        for edge in cx.conduction().edges_at(net) {
            // What joins the diode's two ends directly is `beside`'s
            if edge == from || (depth == 0 && edge.far(net) == from.far(net)) {
                continue;
            }
            branches.extend(self.branch(net, edge, depth)?);
        }
        let diodes = branches.iter().any(|b| !b.diodes.is_empty());
        if diodes && branches.len() > 1 {
            return Err(Unknown);
        }
        let mut joined = join(branches)?;
        if let Some(b) = &mut joined {
            b.nets.insert(net);
        }
        Ok(joined)
    }

    /// What one channel at `net` leads to
    fn branch(&mut self, net: NetId, edge: &Edge, depth: usize) -> Result<Option<Behind>, Unknown> {
        let cx = self.cx;
        let far = edge.far(net);
        let (ohms, volts) = match edge.element {
            Element::Resistor(Some(ohms)) => (ohms, 0.0),
            Element::Ferrite | Element::Short | Element::Fuse => (0.0, 0.0),
            Element::Capacitor(_)
            | Element::Clamp
            | Element::BodyDiode
            | Element::PassGate
            | Element::Buffered
            | Element::Isolated
            | Element::Coupled => return Ok(None),
            // A TVS conducts in a surge only
            Element::Zener if is_tvs(cx, edge.part) => return Ok(None),
            Element::Transistor { .. } | Element::Switch => {
                if self.channels == Channels::Open {
                    return Ok(None);
                }
                // One that leads to neither a rail nor a ground may set the current itself
                if level(cx, far, self.toward).is_none() {
                    return Err(Unknown);
                }
                let pulls_low = cx.power().is_ground(far);
                if pulls_low != (self.toward == Toward::Low) {
                    return Ok(None);
                }
                (0.0, 0.0)
            }
            Element::Diode if self.channels == Channels::Conducting => {
                let drop = forward_voltage(cx, edge.part).ok_or(Unknown)?.value;
                match self.toward {
                    Toward::High if edge.b == net => (0.0, -drop),
                    Toward::Low if edge.a == net => (0.0, drop),
                    _ => return Err(Unknown),
                }
            }
            Element::Resistor(None) | Element::Inductor | Element::Diode | Element::Zener => {
                return Err(Unknown);
            }
        };
        let mut behind = self.node(far, edge, depth + 1)?;
        if let Some(b) = &mut behind {
            b.ohms += ohms;
            b.volts += volts;
            if ohms > 0.0 {
                b.resistors.insert(edge.part);
            }
            if edge.element == Element::Diode {
                b.diodes.insert(edge.part);
            }
        }
        Ok(behind)
    }
}

/// Several branches at one net as one
fn join(mut branches: Vec<Behind>) -> Result<Option<Behind>, Unknown> {
    if branches.len() <= 1 {
        return Ok(branches.pop());
    }
    let direct: Vec<usize> = (0..branches.len())
        .filter(|i| branches[*i].ohms <= 0.0)
        .collect();
    match direct[..] {
        [] => {}
        [one] => return Ok(Some(branches.swap_remove(one))),
        _ => return Err(Unknown),
    }
    let siemens: f64 = branches.iter().map(|b| b.ohms.recip()).sum();
    let amperes: f64 = branches.iter().map(|b| b.volts / b.ohms).sum();
    let mut out = Behind {
        volts: amperes / siemens,
        ohms: siemens.recip(),
        ..Behind::default()
    };
    for b in branches {
        out.rails.extend(b.rails);
        out.nets.extend(b.nets);
        out.resistors.extend(b.resistors);
    }
    Ok(Some(out))
}

/// The voltage a rail or ground goes to, the asked way
fn level(cx: &Ctx, net: NetId, toward: Toward) -> Option<f64> {
    if cx.power().is_ground(net) {
        return Some(0.0);
    }
    let span = cx.power_tree().voltage(net)?.value.0;
    Some(match toward {
        Toward::High => span.max,
        Toward::Low => span.min,
    })
}

pub(crate) fn is_tvs(cx: &Ctx, part: PartId) -> bool {
    matches!(
        cx.classes().get(part),
        PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. })
        }
    )
}

/// What sits directly across a diode
#[derive(Default)]
pub(crate) struct Beside {
    /// The conductance of the resistors across it
    pub siemens: f64,
    /// Another diode the same way round, which shares the current
    pub same_way: bool,
    /// A diode the other way round, which holds the reverse voltage
    pub other_way: bool,
}

/// What joins the diode's two nets beside it; `None` when a part among it has no known resistance
pub(crate) fn beside(cx: &Ctx, diode: &Edge) -> Option<Beside> {
    let mut out = Beside::default();
    let across = cx
        .conduction()
        .edges_at(diode.a)
        .filter(|e| *e != diode && e.far(diode.a) == diode.b);
    for edge in across {
        match edge.element {
            Element::Resistor(Some(ohms)) if ohms > 0.0 => out.siemens += ohms.recip(),
            Element::Diode | Element::Zener | Element::BodyDiode => {
                if edge.a == diode.a {
                    out.same_way = true;
                } else {
                    out.other_way = true;
                }
            }
            Element::Resistor(_)
            | Element::Inductor
            | Element::Ferrite
            | Element::Short
            | Element::Fuse => return None,
            _ => {}
        }
    }
    Some(out)
}

/// The nets joined to `net` by fuses, ferrites, net ties and 0 Ω resistors, itself included
pub(crate) fn same_rail(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let mut nets = BTreeSet::from([net]);
    let mut open = vec![net];
    while let Some(at) = open.pop() {
        for edge in cx.conduction().edges_at(at).filter(|e| drops_nothing(e)) {
            let far = edge.far(at);
            if !cx.power().is_ground(far) && nets.insert(far) {
                open.push(far);
            }
        }
    }
    nets
}

pub(crate) fn drops_nothing(edge: &Edge) -> bool {
    match edge.element {
        Element::Fuse | Element::Ferrite | Element::Short => true,
        Element::Resistor(Some(ohms)) => ohms <= 0.0,
        _ => false,
    }
}

/// Whether nothing but passive parts, connectors and test points sit on `net`
pub(crate) fn no_active_part(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p))
        .all(|p| {
            let class = cx.classes().get(p);
            class.is_capacitor()
                || class.is_resistor()
                || class.is_diode()
                || class.is_connector()
                || matches!(
                    class,
                    PartClass::TestPoint
                        | PartClass::Battery
                        | PartClass::Fuse { .. }
                        | PartClass::FerriteBead
                        | PartClass::NetTie
                )
        })
}

/// The finding with the voltage of each rail as a fact and an input; grounds are left out
pub(crate) fn rail_facts<'c, 'a>(
    cx: &Ctx,
    mut finding: FindingBuilder<'c, 'a>,
    rails: impl IntoIterator<Item = (NetId, Toward)>,
) -> FindingBuilder<'c, 'a> {
    for (rail, toward) in rails {
        let Some(voltage) = cx
            .power_tree()
            .voltage(rail)
            .filter(|_| !cx.power().is_ground(rail))
        else {
            continue;
        };
        let name = &cx.board().net(rail).name;
        let span = voltage.value.0;
        let volts = match toward {
            Toward::High => span.max,
            Toward::Low => span.min,
        };
        finding = finding
            .related_nets([rail])
            .fact(
                format!("{name} voltage"),
                about(volts, Unit::Volt),
                voltage.source.clone(),
            )
            .input(format!("net {name}"), format!("{}..{}", span.min, span.max));
    }
    finding
}

/// The rails of both networks with the way each was read
pub(crate) fn rails_of(high: &Behind, low: &Behind) -> Vec<(NetId, Toward)> {
    let up = high.rails.iter().map(|n| (*n, Toward::High));
    let down = low.rails.iter().map(|n| (*n, Toward::Low));
    up.chain(down).collect()
}

/// The names of the rails and grounds of a network, for a message that names them as related nets
pub(crate) fn rail_names(cx: &Ctx, rails: &BTreeSet<NetId>) -> String {
    let names: Vec<&str> = rails
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    crate::text::and_list(&names)
}

/// The worst case of each part: a part of several diodes is one finding
#[derive(Default)]
pub(crate) struct Worst(BTreeMap<PartId, (f64, Finding)>);

impl Worst {
    pub(crate) fn add(&mut self, part: PartId, share: f64, finding: Finding) {
        if self.0.get(&part).is_none_or(|(s, _)| *s < share) {
            self.0.insert(part, (share, finding));
        }
    }

    pub(crate) fn findings(self) -> Vec<Finding> {
        self.0.into_values().map(|(_, f)| f).collect()
    }
}
