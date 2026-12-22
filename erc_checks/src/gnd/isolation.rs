//! The isolation domains of a board: which grounds its isolators, isolated transceivers and converters,
//! optocouplers and transformers keep apart, and the side of the barrier each net is on. `GND-1`, `GND-4` and
//! `GND-5` share it.
//!
//! A barrier part whose two grounds are named for its sides (`GND1` and `GND2`, `GND` and `GND_ISO`) keeps them apart
//! whatever else joins them. An optocoupler, photorelay, transformer or isolated gate driver may also sit inside one
//! domain, so it tells two grounds apart only where nothing joins them.

use crate::Ctx;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::{net_degree, part_nets};
use erc_analysis::power::{GroundKind, ground_pin_word};
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// Words of an optocoupler or photorelay, whose input and output are on opposite rows of the package
const COUPLERS: &[&str] = &[
    " optocoupler",
    " opto coupler",
    " optoisolator",
    " opto isolator",
    " photocoupler",
    " photorelay",
    " photo relay",
    " photomos",
    " phototriac",
    " opto triac",
    " optotriac",
    " solid state relay",
    " relay solidstate",
];

/// Words of a part with a galvanic barrier inside
const ISOLATED: &[&str] = &[
    " isolated ",
    " isolator",
    " galvanic",
    " isolation amplifier",
];

/// One side of a barrier part
#[derive(Default)]
struct Side {
    grounds: BTreeSet<NetId>,
    /// The other nets of its pins, where the package tells the sides apart
    signals: BTreeSet<NetId>,
}

/// A part with an isolation barrier inside
struct Barrier {
    /// Its grounds are named for its two sides
    strict: bool,
    /// Empty when nothing tells the sides apart
    sides: Vec<Side>,
    /// The one ground that both of its ground names are on
    bridged: Option<NetId>,
}

/// The parts of each domain that take a net for theirs
type Votes = BTreeMap<NetId, BTreeSet<PartId>>;

pub(super) struct Isolation {
    barriers: BTreeMap<PartId, Barrier>,
    /// Each ground's domain, named by the first of its grounds
    domains: BTreeMap<NetId, NetId>,
    /// The domains that barriers connect into one isolated system, by the first of them
    islands: BTreeMap<NetId, NetId>,
    /// Grounds that only a part of one domain might keep apart
    weak: BTreeSet<(NetId, NetId)>,
    /// The parts that join grounds, each with the grounds it is on
    pub joints: Vec<(PartId, BTreeSet<NetId>)>,
    votes: BTreeMap<NetId, Votes>,
}

impl Isolation {
    pub fn of(cx: &Ctx) -> Isolation {
        let barriers: BTreeMap<PartId, Barrier> = cx
            .view()
            .fitted_components()
            .filter_map(|p| Some((p, barrier(cx, p)?)))
            .collect();
        let pairs = |strict: bool| -> BTreeSet<(NetId, NetId)> {
            barriers
                .values()
                .filter(|b| b.strict == strict)
                .flat_map(apart_grounds)
                .collect()
        };
        let (strict, weak) = (pairs(true), pairs(false));
        let joints = joints(cx, &barriers);
        let mut domains: BTreeMap<NetId, NetId> =
            cx.power().grounds.keys().map(|n| (*n, *n)).collect();
        for (_, grounds) in &joints {
            for (a, b) in grounds.iter().zip(grounds.iter().skip(1)) {
                merge(&mut domains, &strict, *a, *b);
            }
        }
        let mut islands: BTreeMap<NetId, NetId> = domains.values().map(|d| (*d, *d)).collect();
        for (a, b) in strict.iter().chain(&weak) {
            let of = |n: &NetId| domains.get(n).and_then(|d| islands.get(d)).copied();
            let (Some(a), Some(b)) = (of(a), of(b)) else {
                continue;
            };
            for island in islands.values_mut().filter(|i| **i == a || **i == b) {
                *island = a.min(b);
            }
        }
        let mut out = Isolation {
            barriers,
            domains,
            islands,
            weak,
            joints,
            votes: BTreeMap::new(),
        };
        out.votes = out.votes(cx);
        out
    }

    /// The nets each IC of one domain and each side of a barrier part takes for its domain
    fn votes(&self, cx: &Ctx) -> BTreeMap<NetId, Votes> {
        let b = cx.board();
        let mut votes: BTreeMap<NetId, Votes> = BTreeMap::new();
        let mut vote = |part: PartId, grounds: &BTreeSet<NetId>, nets: &BTreeSet<NetId>| {
            let of: BTreeSet<NetId> = grounds.iter().filter_map(|g| self.domain(*g)).collect();
            let (Some(domain), 1) = (of.first(), of.len()) else {
                return;
            };
            for net in nets {
                if !cx.power().is_ground(*net) && b.net(*net).kind != NetKind::Unconnected {
                    let by = votes.entry(*net).or_default();
                    by.entry(*domain).or_default().insert(part);
                }
            }
        };
        for part in cx.view().fitted_components() {
            if let Some(barrier) = self.barriers.get(&part) {
                for side in &barrier.sides {
                    vote(part, &side.grounds, &side.signals);
                }
            } else if cx.classes().get(part).is_ic() {
                let nets = part_nets(b, part);
                let grounds = nets
                    .iter()
                    .copied()
                    .filter(|n| is_circuit_ground(cx, *n))
                    .collect();
                vote(part, &grounds, &nets);
            }
        }
        votes
    }

    pub fn is_barrier(&self, part: PartId) -> bool {
        self.barriers.contains_key(&part)
    }

    /// The barrier parts with both of their ground names on one net, by that net
    pub fn bridged(&self) -> BTreeMap<NetId, Vec<PartId>> {
        let mut out: BTreeMap<NetId, Vec<PartId>> = BTreeMap::new();
        for (part, barrier) in &self.barriers {
            if let Some(net) = barrier.bridged {
                out.entry(net).or_default().push(*part);
            }
        }
        out
    }

    /// The domain a net is in: its own as a ground, else the one all parts that vote on it agree on
    pub fn domain(&self, net: NetId) -> Option<NetId> {
        if let Some(domain) = self.domains.get(&net) {
            return Some(*domain);
        }
        let votes = self.votes.get(&net)?;
        let (domain, _) = votes.first_key_value()?;
        (votes.len() == 1).then_some(*domain)
    }

    /// Whether barriers keep two domains apart
    pub fn apart(&self, a: NetId, b: NetId) -> bool {
        a != b && self.islands.contains_key(&a) && self.islands.get(&a) == self.islands.get(&b)
    }

    /// The nets that parts of two isolated domains are on, with who votes for which
    pub fn crossing(&self) -> impl Iterator<Item = (NetId, [(NetId, &BTreeSet<PartId>); 2])> {
        self.votes.iter().flat_map(move |(net, votes)| {
            let by: Vec<_> = votes.iter().map(|(d, parts)| (*d, parts)).collect();
            let mut out = Vec::new();
            for (i, a) in by.iter().enumerate() {
                for b in by[i + 1..].iter().filter(|b| self.apart(a.0, b.0)) {
                    out.push((*net, [*a, *b]));
                }
            }
            out
        })
    }

    /// The parts that vote on a net's domain
    pub fn voters(&self, net: NetId) -> impl Iterator<Item = PartId> {
        self.votes
            .get(&net)
            .into_iter()
            .flat_map(|v| v.values().flatten().copied())
    }

    /// The barrier parts that have one side in each of two domains
    pub fn between(&self, a: NetId, b: NetId) -> Vec<PartId> {
        let on = |barrier: &Barrier, d: NetId| {
            let mut grounds = barrier.sides.iter().flat_map(|s| &s.grounds);
            grounds.any(|g| self.domains.get(g) == Some(&d))
        };
        self.barriers
            .iter()
            .filter(|(_, barrier)| on(barrier, a) && on(barrier, b))
            .map(|(part, _)| *part)
            .collect()
    }

    /// The name of a domain's ground: the one with the most pins
    pub fn ground_name<'b>(&self, cx: &Ctx<'b>, domain: NetId) -> &'b str {
        &cx.board().net(self.ground(cx, domain)).name
    }

    /// The net a domain is named after, its ground with the most pins
    pub fn ground(&self, cx: &Ctx, domain: NetId) -> NetId {
        let b = cx.board();
        let mut best = domain;
        for (net, d) in &self.domains {
            if *d == domain && net_degree(b, *net) > net_degree(b, best) {
                best = *net;
            }
        }
        best
    }

    /// The grounds of each domain, chassis and earth left out; a domain in which a barrier part might keep two of
    /// them apart is not listed
    pub fn undivided(&self, cx: &Ctx) -> Vec<BTreeSet<NetId>> {
        let mut by_domain: BTreeMap<NetId, BTreeSet<NetId>> = BTreeMap::new();
        for (net, domain) in &self.domains {
            if is_circuit_ground(cx, *net) {
                by_domain.entry(*domain).or_default().insert(*net);
            }
        }
        by_domain
            .into_values()
            .filter(|g| {
                !self
                    .weak
                    .iter()
                    .any(|(a, b)| g.contains(a) && g.contains(b))
            })
            .collect()
    }
}

/// A ground of the circuit, not a chassis or protective earth
pub(super) fn is_circuit_ground(cx: &Ctx, net: NetId) -> bool {
    cx.power()
        .grounds
        .get(&net)
        .is_some_and(|g| !matches!(g.kind, GroundKind::Chassis | GroundKind::Earth))
}

/// The pairs of different grounds on the sides of a barrier part
fn apart_grounds(barrier: &Barrier) -> Vec<(NetId, NetId)> {
    let mut out = Vec::new();
    for (i, one) in barrier.sides.iter().enumerate() {
        for other in &barrier.sides[i + 1..] {
            if one.grounds.is_disjoint(&other.grounds) {
                for a in &one.grounds {
                    out.extend(other.grounds.iter().map(|b| (*a, *b)));
                }
            }
        }
    }
    out
}

/// Puts two grounds in one domain, unless that would join a pair a strict barrier keeps apart
fn merge(
    domains: &mut BTreeMap<NetId, NetId>,
    strict: &BTreeSet<(NetId, NetId)>,
    a: NetId,
    b: NetId,
) {
    let (Some(a), Some(b)) = (domains.get(&a).copied(), domains.get(&b).copied()) else {
        return;
    };
    let kept_apart = strict.iter().any(|(x, y)| {
        let pair = (domains.get(x), domains.get(y));
        pair == (Some(&a), Some(&b)) || pair == (Some(&b), Some(&a))
    });
    if a == b || kept_apart {
        return;
    }
    for domain in domains.values_mut().filter(|d| **d == a || **d == b) {
        *domain = a.min(b);
    }
}

/// Whether a channel joins its nets into one at DC: a net tie, closed jumper, 0 Ω, ferrite, winding or fuse
fn joins(edge: &Edge) -> bool {
    matches!(
        edge.element,
        Element::Short | Element::Ferrite | Element::Inductor | Element::Fuse
    ) || edge.element == Element::Resistor(Some(0.0))
}

/// The parts that join grounds: at DC, those on an isolated ground last, then the ICs with ground pins on several
/// (an ADC's `AGND` and `DGND`). An IC whose ground names read as two sides may be an isolator nothing describes,
/// so it joins none.
fn joints(cx: &Ctx, barriers: &BTreeMap<PartId, Barrier>) -> Vec<(PartId, BTreeSet<NetId>)> {
    let b = cx.board();
    let power = cx.power();
    let mut ties: Vec<(PartId, BTreeSet<NetId>)> = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| joins(e) && !barriers.contains_key(&e.part))
        .filter(|e| power.is_ground(e.a) && power.is_ground(e.b))
        .map(|e| (e.part, BTreeSet::from([e.a, e.b])))
        .collect();
    ties.sort_by_key(|(_, grounds)| {
        grounds.iter().any(|g| {
            let ground = power.grounds.get(g);
            ground.is_some_and(|g| g.kind == GroundKind::Isolated)
        })
    });
    for part in cx.view().fitted_components() {
        let ic = cx.classes().get(part).is_ic() && !barriers.contains_key(&part);
        if !ic || named_sides(cx, part).is_some() {
            continue;
        }
        let grounds: BTreeSet<NetId> = b
            .part(part)
            .pins
            .iter()
            .map(|p| b.pin(*p))
            .filter(|p| p.name.split('/').any(|n| ground_pin_word(n).is_some()))
            .filter_map(|p| p.net)
            .filter(|n| is_circuit_ground(cx, *n))
            .collect();
        if grounds.len() > 1 {
            ties.push((part, grounds));
        }
    }
    ties
}

/// The barrier inside a part, by its class and the words of its symbol
fn barrier(cx: &Ctx, part: PartId) -> Option<Barrier> {
    let class = cx.classes().get(part);
    let passive = class.is_resistor()
        || class.is_capacitor()
        || class.is_connector()
        || matches!(class, PartClass::Inductor | PartClass::FerriteBead);
    if passive || cx.board().part(part).pins.len() < 4 {
        return None;
    }
    let text = words(cx, part);
    let says = |phrases: &[&str]| phrases.iter().any(|p| text.contains(p));
    let coupler = says(COUPLERS);
    let isolated = class == PartClass::Isolator || says(ISOLATED);
    let unclear = matches!(class, PartClass::Transistor | PartClass::Unknown);
    let transformer = (class == PartClass::Transformer || unclear && says(&[" transformer"]))
        && !says(&[" choke", " common mode"]);
    if !(coupler || isolated || transformer) {
        return None;
    }
    let mut out = Barrier {
        strict: false,
        sides: Vec::new(),
        bridged: None,
    };
    let rows = rows(cx, part);
    if isolated && let Some(named) = named_sides(cx, part) {
        named_barrier(cx, &named, rows.as_ref(), &mut out);
        out.strict = !says(&[" gate driver"]);
        if !out.strict {
            out.bridged = None;
        }
    } else if (coupler || class == PartClass::Isolator)
        && let Some(rows) = rows
    {
        out.sides = by_row(cx, &rows);
    } else if transformer {
        out.sides = circuit_grounds(cx, &cx.board().part(part).pins)
            .into_iter()
            .map(|g| Side {
                grounds: BTreeSet::from([g]),
                signals: BTreeSet::new(),
            })
            .collect();
    }
    Some(out)
}

/// The sides of a part whose ground names tell them: each on one ground, or both on the same (bridged). The rows of
/// the package give the other pins their side, where the grounds sit on opposite ones.
fn named_barrier(
    cx: &Ctx,
    named: &[Vec<PinId>; 2],
    rows: Option<&BTreeMap<PinId, usize>>,
    out: &mut Barrier,
) {
    let [first, second] = named.each_ref().map(|pins| circuit_grounds(cx, pins));
    let (Some(a), Some(b), 1, 1) = (first.first(), second.first(), first.len(), second.len())
    else {
        return;
    };
    if a == b {
        out.bridged = Some(*a);
        return;
    }
    let row_of = |pins: &[PinId]| -> Option<usize> {
        let on: BTreeSet<usize> = pins
            .iter()
            .map(|p| rows?.get(p).copied())
            .collect::<Option<_>>()?;
        on.first().copied().filter(|_| on.len() == 1)
    };
    let opposite = matches!((row_of(&named[0]), row_of(&named[1])), (Some(x), Some(y)) if x != y);
    out.sides = named
        .iter()
        .zip([first, second])
        .map(|(pins, grounds)| Side {
            grounds,
            signals: match (rows, row_of(pins)) {
                (Some(rows), Some(row)) if opposite => signals(cx, rows, row),
                _ => BTreeSet::new(),
            },
        })
        .collect();
}

/// The two rows of a package as the two sides of its barrier
fn by_row(cx: &Ctx, rows: &BTreeMap<PinId, usize>) -> Vec<Side> {
    [0, 1]
        .map(|row| {
            let pins: Vec<PinId> = rows
                .iter()
                .filter(|(_, r)| **r == row)
                .map(|(p, _)| *p)
                .collect();
            Side {
                grounds: circuit_grounds(cx, &pins),
                signals: signals(cx, rows, row),
            }
        })
        .into()
}

/// The nets on one row of a package that are no ground
fn signals(cx: &Ctx, rows: &BTreeMap<PinId, usize>, row: usize) -> BTreeSet<NetId> {
    rows.iter()
        .filter(|(_, r)| **r == row)
        .filter_map(|(p, _)| cx.board().pin(*p).net)
        .filter(|n| !cx.power().is_ground(*n))
        .collect()
}

/// The circuit grounds that pins are on
fn circuit_grounds(cx: &Ctx, pins: &[PinId]) -> BTreeSet<NetId> {
    pins.iter()
        .filter_map(|p| cx.board().pin(*p).net)
        .filter(|n| is_circuit_ground(cx, *n))
        .collect()
}

/// The row of each pin of a two-row package: 0 for the first half of the pin numbers, 1 for the second. `None` when
/// the numbers are not those of two equal rows.
fn rows(cx: &Ctx, part: PartId) -> Option<BTreeMap<PinId, usize>> {
    let b = cx.board();
    let numbers: Vec<(PinId, usize)> = b
        .part(part)
        .pins
        .iter()
        .map(|p| Some((*p, b.pin(*p).number.parse::<usize>().ok()?)))
        .collect::<Option<_>>()?;
    let last = numbers.iter().map(|(_, n)| *n).max()?;
    let counted = numbers.iter().all(|(_, n)| *n > 0);
    (counted && last >= 4 && last.is_multiple_of(2)).then(|| {
        numbers
            .into_iter()
            .map(|(p, n)| (p, usize::from(n > last / 2)))
            .collect()
    })
}

/// The ground pins of a part's two sides, where their names tell the sides apart: `GND1` with `GND2`, `GND` with
/// `GND_ISO` or `0V`, `VIN-` with `VOUT-`. `AGND`, `DGND` and `PGND` name no side.
fn named_sides(cx: &Ctx, part: PartId) -> Option<[Vec<PinId>; 2]> {
    let b = cx.board();
    let (mut first, mut second, mut outputs) = (Vec::new(), Vec::new(), Vec::new());
    for pin in &b.part(part).pins {
        let mut name = b.pin(*pin).name.to_uppercase();
        name.retain(|c| c.is_ascii_alphanumeric() || c == '-');
        match name.as_str() {
            "GND" | "GND1" | "VSS" | "VSS1" | "GNDP" | "GNDIN" | "GNDA" | "-VIN" | "VIN-" => {
                first.push(*pin);
            }
            "GND2" | "VSS2" | "GNDISO" | "ISOGND" | "GNDS" | "GNDOUT" | "GNDB" | "0V" | "COM" => {
                second.push(*pin);
            }
            "-VO" | "VO-" | "-VOUT" | "VOUT-" => outputs.push(*pin),
            _ => {}
        }
    }
    if second.is_empty() {
        second = outputs;
    }
    (!first.is_empty() && !second.is_empty()).then_some([first, second])
}

/// The library id, description and keywords of a part's symbol in lower case, its words between single spaces
fn words(cx: &Ctx, part: PartId) -> String {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    let text = format!(
        "{} {} {} {}",
        p.lib_id,
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        cx.view().field(part, "Description").unwrap_or(""),
    )
    .to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    format!(" {} ", words.join(" ")).replace(" non isolated ", " ")
}
