//! Circuits drawn more than once (`DRAW-57`): the board as a graph of parts and nets, compared with itself.
//!
//! A node is a placed part, or one unit of a part with several units (the two halves of a dual op-amp serve two
//! circuits). Its colour is its class and the roles of its pins; net names, designators and values stay out of it.
//! Rails, grounds and nets to many parts end a circuit: they are where a copy meets the rest of the board.
//!
//! The search starts from two nodes of the same refined colour and grows a matching from them along the nets, the
//! way a reviewer reads two copies side by side: a matched pin pair maps its nets, and the parts on two mapped nets
//! pair by class and the role of their pin there. What stays unpaired, a value that differs or a pin on another net
//! are the differences.

use erc_analysis::class::PartClasses;
use erc_analysis::power::Power;
use erc_analysis::value::Values;
use erc_model::{Board, NetId, NetKind, PartClass, PartId, SheetId, View};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Refinement rounds of the node colours: how far around a node its colour looks
const ROUNDS: usize = 3;

/// Most nodes of one seed colour that start a search; a commoner colour (a row of resistors) only joins one
const SEEDS_MAX: usize = 6;

/// Work limit of one board's search, in candidate comparisons; the search stops there with what it found
pub(crate) const STEPS_MAX: usize = 2_000_000;

/// How a net ends a circuit, or that it does not
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum End {
    Ground,
    Rail,
    /// A signal net to more than `places_max` parts: a bus or a shared signal
    Hub,
    Signal,
}

impl End {
    fn tag(self) -> u32 {
        self as u32
    }
}

/// A part, or one unit of a part with several units
pub(crate) struct Node {
    pub part: PartId,
    /// The unit, 0 for a part drawn as one symbol
    pub unit: u32,
    pub sheet: SheetId,
    /// Role and net index of each pin, sorted by role
    pins: Vec<(u32, Option<usize>)>,
    /// Two pins of one role that may swap (a resistor, a capacitor)
    symmetric: bool,
    value: u32,
}

pub(crate) struct NetNode {
    pub net: NetId,
    pub end: End,
    /// Node and role of each pin on the net
    pins: Vec<(usize, u32)>,
}

/// The board as nodes and nets, with refined colours
pub(crate) struct Graph {
    pub nodes: Vec<Node>,
    pub nets: Vec<NetNode>,
    /// Colour of each node after each round; round 0 is class and pin roles
    colours: Vec<[u32; ROUNDS + 1]>,
    /// The last round's colour with the value: what two seeds share
    seeds: Vec<u32>,
    roles: Vec<String>,
}

/// Ids for signatures, in order of first use: deterministic, unlike a hash
#[derive(Default)]
struct Interner(BTreeMap<Vec<u32>, u32>);

impl Interner {
    fn id(&mut self, key: Vec<u32>) -> u32 {
        let next = u32::try_from(self.0.len()).expect("fewer signatures than u32::MAX");
        *self.0.entry(key).or_insert(next)
    }
}

/// Classes whose two pins are alike
fn symmetric(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Resistor
            | PartClass::Capacitor { polarized: false }
            | PartClass::Inductor
            | PartClass::FerriteBead
            | PartClass::Fuse { .. }
    )
}

/// Inputs of the graph beside the board
pub(crate) struct Sources<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    pub power: &'a Power,
    /// Most parts on a signal net the search follows
    pub places_max: usize,
}

impl Graph {
    /// The parts of the first instance of each sheet file, the other instances left out: they are one drawing
    pub(crate) fn of(src: &Sources) -> Graph {
        let b = src.view.board;
        let first = first_instances(b);
        let mut words = Interner::default();
        let mut role_names: BTreeMap<String, u32> = BTreeMap::new();
        let mut net_index: BTreeMap<NetId, usize> = BTreeMap::new();
        let mut nets: Vec<NetNode> = Vec::new();
        let mut nodes: Vec<Node> = Vec::new();
        let mut kinds: Vec<u32> = Vec::new();
        for p in src.view.components() {
            let class = src.classes.get(p);
            if matches!(class, PartClass::Fiducial | PartClass::MountingHole) {
                continue;
            }
            let part = b.part(p);
            let units: BTreeSet<u32> = part.pins.iter().map(|i| b.pin(*i).unit).collect();
            let split = units.len() > 1;
            let value = value_key(src.values, p);
            let value = words.id(value.bytes().map(u32::from).collect());
            let kind = words.id(format!("{class:?}").bytes().map(u32::from).collect());
            for unit in &units {
                let unit = if split { *unit } else { 0 };
                let sheet = part
                    .units
                    .iter()
                    .find(|u| u.unit == unit)
                    .map_or(part.sheet, |u| u.sheet);
                if !first.contains(&sheet) {
                    continue;
                }
                let pins: Vec<_> = part
                    .pins
                    .iter()
                    .map(|i| b.pin(*i))
                    .filter(|pin| !split || pin.unit == unit)
                    .collect();
                let sym = pins.len() == 2 && symmetric(class);
                let mut out = Vec::new();
                for pin in pins {
                    let unnamed = pin.name.is_empty() || pin.name == "~";
                    let role = if sym {
                        "~".to_owned()
                    } else if split && unnamed {
                        pin.etype.get().map_or("?", |t| t.name()).to_owned()
                    } else if split {
                        unit_free(&pin.name, unit)
                    } else if unnamed {
                        format!("#{}", pin.number)
                    } else {
                        pin.name.clone()
                    };
                    let next = u32::try_from(role_names.len()).expect("fewer roles than u32::MAX");
                    let role = *role_names.entry(role).or_insert(next);
                    let net = pin
                        .net
                        .filter(|n| b.net(*n).kind != NetKind::Unconnected)
                        .map(|n| {
                            *net_index.entry(n).or_insert_with(|| {
                                nets.push(NetNode {
                                    net: n,
                                    end: end(b, src, n),
                                    pins: Vec::new(),
                                });
                                nets.len() - 1
                            })
                        });
                    out.push((role, net));
                }
                out.sort_unstable();
                if out.is_empty() {
                    continue;
                }
                kinds.push(kind);
                nodes.push(Node {
                    part: p,
                    unit,
                    sheet,
                    pins: out,
                    symmetric: sym,
                    value,
                });
                if !split {
                    break;
                }
            }
        }
        for (i, n) in nodes.iter().enumerate() {
            for (role, net) in &n.pins {
                if let Some(net) = net {
                    nets[*net].pins.push((i, *role));
                }
            }
        }
        let mut roles = vec![String::new(); role_names.len()];
        for (name, id) in role_names {
            roles[id as usize] = name;
        }
        let mut g = Graph {
            nodes,
            nets,
            colours: Vec::new(),
            seeds: Vec::new(),
            roles,
        };
        g.refine(&mut words, &kinds);
        g
    }

    /// Weisfeiler-Lehman rounds over nodes and signal nets
    fn refine(&mut self, words: &mut Interner, kinds: &[u32]) {
        const NODE: u32 = u32::MAX;
        const NET: u32 = u32::MAX - 1;
        let mut colours: Vec<[u32; ROUNDS + 1]> = self
            .nodes
            .iter()
            .zip(kinds)
            .map(|(n, k)| {
                let mut key = vec![NODE, *k];
                key.extend(n.pins.iter().map(|(r, _)| *r));
                [words.id(key); ROUNDS + 1]
            })
            .collect();
        for round in 1..=ROUNDS {
            let nets: Vec<u32> = self
                .nets
                .iter()
                .map(|net| {
                    let mut key = vec![NET, net.end.tag()];
                    if net.end == End::Signal {
                        let mut pins: Vec<(u32, u32)> = net
                            .pins
                            .iter()
                            .map(|(i, r)| (*r, colours[*i][round - 1]))
                            .collect();
                        pins.sort_unstable();
                        key.extend(pins.into_iter().flat_map(|(r, c)| [r, c]));
                    }
                    words.id(key)
                })
                .collect();
            for (i, n) in self.nodes.iter().enumerate() {
                let mut pins: Vec<(u32, u32)> = n
                    .pins
                    .iter()
                    .map(|(r, net)| (*r, net.map_or(u32::MAX, |x| nets[x])))
                    .collect();
                pins.sort_unstable();
                let mut key = vec![NODE, colours[i][round - 1]];
                key.extend(pins.into_iter().flat_map(|(r, c)| [r, c]));
                colours[i][round] = words.id(key);
            }
        }
        self.seeds = colours
            .iter()
            .zip(&self.nodes)
            .map(|(c, n)| words.id(vec![NODE, c[ROUNDS], n.value]))
            .collect();
        self.colours = colours;
    }

    /// A pin role's name (`IN-`, `#3`, `~` for either pin of a resistor)
    pub(crate) fn role(&self, role: u32) -> &str {
        &self.roles[role as usize]
    }

    /// How many pins a node has
    pub(crate) fn pins(&self, node: usize) -> usize {
        self.nodes[node].pins.len()
    }

    /// Whether two nodes have the same value
    pub(crate) fn same_value(&self, a: usize, b: usize) -> bool {
        self.nodes[a].value == self.nodes[b].value
    }

    /// Pairs of nodes to start a search from: same colour with the value first, then same colour from the deepest
    /// round to round 1; within a level the rarest colours and the most pins first
    pub(crate) fn seeds(&self) -> Vec<(usize, usize)> {
        let signal = |i: usize| {
            self.nodes[i]
                .pins
                .iter()
                .any(|(_, n)| n.is_some_and(|n| self.nets[n].end == End::Signal))
        };
        let mut out = Vec::new();
        let mut taken = BTreeSet::new();
        let levels = std::iter::once(&self.seeds);
        let rounds: Vec<Vec<u32>> = (1..=ROUNDS)
            .rev()
            .map(|r| self.colours.iter().map(|c| c[r]).collect())
            .collect();
        for colours in levels.chain(rounds.iter()) {
            let mut by: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
            for (i, c) in colours.iter().enumerate() {
                if signal(i) {
                    by.entry(*c).or_default().push(i);
                }
            }
            let mut groups: Vec<Vec<usize>> = by
                .into_values()
                .filter(|g| (2..=SEEDS_MAX).contains(&g.len()))
                .collect();
            groups.sort_by_key(|g| {
                (
                    g.len(),
                    std::cmp::Reverse(self.nodes[g[0]].pins.len()),
                    g[0],
                )
            });
            for g in groups {
                for (k, a) in g.iter().enumerate() {
                    for b in &g[k + 1..] {
                        if taken.insert((*a, *b)) {
                            out.push((*a, *b));
                        }
                    }
                }
            }
        }
        out
    }
}

/// A pin name of one unit without the unit's own letter or number, so that the units of a part compare: `OUTA` and
/// `OUTB` are `OUT`, `IN1-` and `IN2-` are `IN-`. The letter goes where a word starts or ends, the number where it
/// stands alone.
fn unit_free(name: &str, unit: u32) -> String {
    let letter = u8::try_from(unit)
        .ok()
        .filter(|u| (1..=26).contains(u))
        .map(|u| char::from(b'A' + u - 1));
    let digits = unit.to_string();
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let before = i.checked_sub(1).map(|k| chars[k]);
        if Some(chars[i]) == letter {
            let after = chars.get(i + 1).copied();
            let edge = |c: Option<char>| !c.is_some_and(|c| c.is_ascii_alphabetic());
            if edge(before) || edge(after) {
                i += 1;
                continue;
            }
        }
        let end = i + digits.len();
        if chars[i..].starts_with(&digits.chars().collect::<Vec<_>>())
            && !before.is_some_and(|c| c.is_ascii_digit())
            && !chars.get(end).is_some_and(|c| c.is_ascii_digit())
        {
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The first instance of each sheet file
fn first_instances(b: &Board) -> BTreeSet<SheetId> {
    let mut seen = BTreeSet::new();
    let mut out = BTreeSet::new();
    for (i, s) in b.sheets.iter().enumerate() {
        if seen.insert(s.file.as_str()) {
            out.insert(SheetId::from_index(i));
        }
    }
    out
}

fn end(b: &Board, src: &Sources, net: NetId) -> End {
    if src.power.is_ground(net) {
        return End::Ground;
    }
    if src.power.is_rail(net) {
        return End::Rail;
    }
    let parts: BTreeSet<PartId> = b.net(net).pins.iter().map(|p| b.pin(*p).part).collect();
    if parts.len() > src.places_max {
        End::Hub
    } else {
        End::Signal
    }
}

/// The value as compared: the quantity where it reads as one, else the text
fn value_key(values: &Values, p: PartId) -> String {
    let v = values.get(p);
    match v.quantity() {
        Some(q) => format!("{:.4e} {:?}", q.value, q.unit),
        None => v.text.trim().to_lowercase(),
    }
}

/// Two drawings of one circuit, as the search paired them
#[derive(Clone, Debug, Default)]
pub(crate) struct Match {
    /// Paired nodes, first copy and second copy
    pub pairs: Vec<(usize, usize)>,
    /// Nodes beside each copy, on its nets, with no partner in the other
    pub extra: [BTreeSet<usize>; 2],
    /// Pairs with a pin on another net: node pair and the pin role
    pub moved: Vec<(usize, usize, u32)>,
    /// Nets of the first copy against the second's at each pin pair, the copy's own nets left out
    pub ports: BTreeSet<(usize, usize)>,
}

impl Match {
    /// Each copy's nodes
    pub(crate) fn sides(&self) -> [BTreeSet<usize>; 2] {
        [
            self.pairs.iter().map(|p| p.0).collect(),
            self.pairs.iter().map(|p| p.1).collect(),
        ]
    }

    /// The same match seen from the second copy
    pub(crate) fn swapped(&self) -> Match {
        let [e0, e1] = self.extra.clone();
        Match {
            pairs: self.pairs.iter().map(|(x, y)| (*y, *x)).collect(),
            extra: [e1, e0],
            moved: self.moved.iter().map(|(x, y, r)| (*y, *x, *r)).collect(),
            ports: self.ports.iter().map(|(a, b)| (*b, *a)).collect(),
        }
    }

    /// The share of the larger copy that matches, pins and all
    pub(crate) fn same(&self) -> f64 {
        let moved: BTreeSet<(usize, usize)> = self.moved.iter().map(|m| (m.0, m.1)).collect();
        let larger = self.pairs.len() + self.extra[0].len().max(self.extra[1].len());
        (self.pairs.len() - moved.len()) as f64 / larger.max(1) as f64
    }
}

/// One search, from a seed pair along the nets
pub(crate) struct Search<'g> {
    g: &'g Graph,
    /// 1 or 2 for a node in the first or second copy
    side: BTreeMap<usize, u8>,
    nets: [BTreeMap<usize, usize>; 2],
    queue: VecDeque<(usize, usize)>,
    m: Match,
    /// Signal nets both copies share
    shared: BTreeSet<usize>,
    /// The sheet of each copy: a copy stays on the sheet of its seed, what it meets elsewhere is a port
    sheets: [SheetId; 2],
}

impl<'g> Search<'g> {
    /// Grows a match from `a` and `b`; `steps` counts the comparisons against [`STEPS_MAX`]
    pub(crate) fn run(g: &'g Graph, a: usize, b: usize, steps: &mut usize) -> Match {
        let mut s = Search {
            g,
            side: BTreeMap::new(),
            nets: [BTreeMap::new(), BTreeMap::new()],
            queue: VecDeque::new(),
            m: Match::default(),
            shared: BTreeSet::new(),
            sheets: [g.nodes[a].sheet, g.nodes[b].sheet],
        };
        s.pair(a, b);
        while *steps <= STEPS_MAX
            && let Some((x, y)) = s.queue.pop_front()
        {
            for (px, py) in s.pin_pairs(x, y) {
                s.follow(x, y, px, py, steps);
            }
        }
        s.finish()
    }

    fn pair(&mut self, x: usize, y: usize) {
        self.side.insert(x, 1);
        self.side.insert(y, 2);
        self.m.pairs.push((x, y));
        self.queue.push_back((x, y));
    }

    /// The pins of `x` against those of `y`, role by role; the two pins of a symmetric part the way round its nets
    /// already map
    fn pin_pairs(&self, x: usize, y: usize) -> Vec<(usize, usize)> {
        let (nx, ny) = (&self.g.nodes[x], &self.g.nodes[y]);
        let straight: Vec<(usize, usize)> = (0..nx.pins.len().min(ny.pins.len()))
            .map(|i| (i, i))
            .collect();
        if !(nx.symmetric && ny.symmetric) {
            return straight;
        }
        let fits = |pairs: &[(usize, usize)]| {
            pairs
                .iter()
                .filter(|(i, j)| self.agrees(nx.pins[*i].1, ny.pins[*j].1))
                .count()
        };
        let crossed = vec![(0, 1), (1, 0)];
        if fits(&crossed) > fits(&straight) {
            crossed
        } else {
            straight
        }
    }

    /// Whether two nets of a pin pair agree with the map so far
    fn agrees(&self, a: Option<usize>, b: Option<usize>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => {
                let (ea, eb) = (self.g.nets[a].end, self.g.nets[b].end);
                ea == eb && (ea != End::Signal || self.nets[0].get(&a) == Some(&b))
            }
            (None, None) => true,
            _ => false,
        }
    }

    fn follow(&mut self, x: usize, y: usize, px: usize, py: usize, steps: &mut usize) {
        let (rx, a) = self.g.nodes[x].pins[px];
        let (_, b) = self.g.nodes[y].pins[py];
        let (Some(a), Some(b)) = (a, b) else {
            if a != b {
                self.m.moved.push((x, y, rx));
            }
            return;
        };
        let (ea, eb) = (self.g.nets[a].end, self.g.nets[b].end);
        if ea != eb {
            self.m.moved.push((x, y, rx));
            return;
        }
        if a == b {
            if ea == End::Signal {
                self.shared.insert(a);
            }
            return;
        }
        if ea != End::Signal {
            self.m.ports.insert((a, b));
            return;
        }
        match (self.nets[0].get(&a), self.nets[1].get(&b)) {
            (Some(m), _) if *m == b => {}
            (None, None) => {
                self.nets[0].insert(a, b);
                self.nets[1].insert(b, a);
                self.m.ports.insert((a, b));
                self.extend(a, b, steps);
            }
            _ => self.m.moved.push((x, y, rx)),
        }
    }

    /// Pairs the free parts on two mapped nets: same class and pin roles, same role on the net, the deepest
    /// colour and the value deciding between several
    fn extend(&mut self, a: usize, b: usize, steps: &mut usize) {
        let free = |net: usize, sheet: SheetId| -> Vec<(usize, u32)> {
            self.g.nets[net]
                .pins
                .iter()
                .filter(|(i, _)| !self.side.contains_key(i) && self.g.nodes[*i].sheet == sheet)
                .copied()
                .collect()
        };
        let left = free(a, self.sheets[0]);
        let mut right = free(b, self.sheets[1]);
        for (u, ru) in left {
            if self.side.contains_key(&u) {
                continue;
            }
            let mut best: Option<(usize, usize)> = None;
            for (k, (v, rv)) in right.iter().enumerate() {
                *steps += 1;
                if *v == u || ru != *rv || self.side.contains_key(v) {
                    continue;
                }
                let (cu, cv) = (&self.g.colours[u], &self.g.colours[*v]);
                if cu[0] != cv[0] {
                    continue;
                }
                let depth = (0..=ROUNDS).take_while(|r| cu[*r] == cv[*r]).count() * 2
                    + usize::from(self.g.same_value(u, *v));
                if best.is_none_or(|(_, d)| depth > d) {
                    best = Some((k, depth));
                }
            }
            match best {
                Some((k, _)) => {
                    let (v, _) = right.remove(k);
                    self.pair(u, v);
                }
                None => {
                    self.m.extra[0].insert(u);
                }
            }
        }
        for (v, _) in right {
            if !self.side.contains_key(&v) {
                self.m.extra[1].insert(v);
            }
        }
    }

    fn finish(mut self) -> Match {
        let paired = |i: &usize| self.side.contains_key(i);
        let both: BTreeSet<usize> = self.m.extra[0]
            .intersection(&self.m.extra[1])
            .copied()
            .collect();
        for e in &mut self.m.extra {
            e.retain(|i| !paired(i) && !both.contains(i));
        }
        // A net that stays inside its copy is no port: every pin on it belongs to the copy
        let [first, second] = self.m.sides();
        let inside = |net: usize, side: &BTreeSet<usize>| {
            self.g.nets[net].pins.iter().all(|(i, _)| side.contains(i))
                && self.g.nets[net].end == End::Signal
        };
        self.m
            .ports
            .retain(|(a, b)| !(inside(*a, &first) && inside(*b, &second)));
        self.m.ports.extend(self.shared.iter().map(|n| (*n, *n)));
        self.m
    }
}
