//! Net names across sheets as KiCad 10 gives them: a port of eeschema's `CONNECTION_GRAPH` from the point where
//! each sheet instance's subgraphs and drivers are known (`connection_graph.cpp`, `processSubGraphs` onwards).
//!
//! KiCad names nets by mutating connections in a fixed order, so the port keeps its steps and their order:
//!
//! 1. Every net member of a bus label gets a subgraph of its own on the label's sheet, with no items
//!    (`generateBusAliasMembers`).
//! 2. Per sheet instance, in subgraph order: weakly driven subgraphs with a name another subgraph has get a
//!    suffix; a sheet pin driver is promoted to strong; a strong subgraph absorbs the strong ones of the same
//!    sheet whose driver has one of its names, and a bus links the nets named like its members as its bus
//!    neighbours (`processSubGraphs`).
//! 3. Subgraphs with several global names take the preferred one (`buildConnectionGraph`).
//! 4. Each subgraph not yet reached propagates its name: a bus first renames its neighbours to its members'
//!    names, then the subgraphs joined through sheet pins and hierarchical labels take the best name among them,
//!    and buses among them rename their neighbours again (`propagateToNeighbors`).
//! 5. A net that is the neighbour of several buses links those buses' members (`buildConnectionGraph`).
//! 6. A weakly driven subgraph whose only driver is one pin is `unconnected-(...)`.
//!
//! Item order inside a sheet follows the file within KiCad's order of item types; KiCad walks a spatial index
//! there, which only matters where its own result depends on order.

use super::connect::{Driver, Item, NameKind, Priority, Subgraph, resolve_drivers};
use super::parse::{SchFile, SchLabelKind};
use super::{Inst, label_netname};
use erc_model::bus::Bus;
use std::collections::{BTreeSet, HashMap, HashSet};

mod conn;
mod order;

use order::kicad_order;

type ConnId = usize;
type SgId = usize;

/// `CONNECTION_TYPE`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    None,
    Net,
    Vector,
    Group,
}

/// What drove a connection, as far as its name depends on it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    None,
    /// A local or hierarchical label, or a sheet pin
    Label,
    GlobalLabel,
    PowerPin {
        local: bool,
    },
    Pin,
}

/// `SCH_CONNECTION`: a name, the sheet it is named on and, for a bus, its members
#[derive(Clone, Debug)]
struct Conn {
    kind: Kind,
    name: String,
    prefix: String,
    suffix: String,
    local_name: String,
    local_prefix: String,
    bus_prefix: String,
    sheet: usize,
    source: Source,
    /// Attached to an item; a copy is not, and its name has no sheet path
    has_parent: bool,
    vector_index: Option<usize>,
    members: Vec<ConnId>,
}

/// `CONNECTION_SUBGRAPH`
#[derive(Debug)]
struct Sg {
    inst: usize,
    /// The geometric subgraph, `None` for a bus member's subgraph without items
    real: Option<usize>,
    drivers: Vec<Driver>,
    driver: Option<usize>,
    conn: Option<ConnId>,
    strong: bool,
    local_driver: bool,
    multiple: bool,
    /// Sheet pins: sheet index in the file, pin index
    hier_pins: Vec<(usize, usize)>,
    /// Hierarchical labels, by name
    hier_ports: Vec<String>,
    absorbed_by: Option<SgId>,
    absorbed: Vec<SgId>,
    /// Bus member (a copy) to the net subgraphs it names
    bus_neighbors: Vec<(ConnId, BTreeSet<SgId>)>,
    bus_parents: Vec<(ConnId, BTreeSet<SgId>)>,
    dirty: bool,
}

/// The names KiCad gives: per geometric subgraph its net name and what named it (`None`: no driver, or a bus),
/// and the subgraph of the same sheet it joined, if any
pub(super) struct Naming {
    pub name: Vec<Option<(String, NameKind)>>,
    pub joined_into: Vec<Option<usize>>,
}

/// Names the geometric subgraphs `sgs` as KiCad does
pub(super) fn name(
    files: &[SchFile],
    insts: &[Inst],
    aliases: &HashMap<String, Vec<String>>,
    sgs: &[Subgraph],
) -> Naming {
    let mut g = Graph::new(files, insts, aliases, sgs);
    g.add_bus_members();
    g.process();
    g.canonical_globals();
    g.propagate_all();
    g.link_bus_parents();
    g.naming(sgs.len())
}

struct Graph<'a> {
    files: &'a [SchFile],
    insts: &'a [Inst],
    aliases: &'a HashMap<String, Vec<String>>,
    conns: Vec<Conn>,
    sgs: Vec<Sg>,
    /// `m_driver_subgraphs`, in KiCad's order
    order: Vec<SgId>,
    /// `m_net_name_to_subgraphs_map`
    by_name: HashMap<String, Vec<SgId>>,
    /// `m_sheet_to_subgraphs_map`
    by_sheet: Vec<Vec<SgId>>,
    child_of: HashMap<(usize, usize), usize>,
}

impl<'a> Graph<'a> {
    fn new(
        files: &'a [SchFile],
        insts: &'a [Inst],
        aliases: &'a HashMap<String, Vec<String>>,
        geo: &[Subgraph],
    ) -> Graph<'a> {
        let mut g = Graph {
            files,
            insts,
            aliases,
            conns: Vec::new(),
            sgs: Vec::new(),
            order: Vec::new(),
            by_name: HashMap::new(),
            by_sheet: vec![Vec::new(); insts.len()],
            child_of: HashMap::new(),
        };
        for (ii, inst) in insts.iter().enumerate() {
            if let (Some(p), Some(s)) = (inst.parent, inst.sheet_in_parent) {
                g.child_of.insert((p, s), ii);
            }
        }
        for (i, s) in geo.iter().enumerate() {
            let f = &files[insts[s.inst].file];
            let mut hier_pins = Vec::new();
            let mut hier_ports = Vec::new();
            for it in &s.items {
                match *it {
                    Item::SheetPin(sh, p) => hier_pins.push((sh, p)),
                    Item::Label(l) if f.labels[l].kind == SchLabelKind::Hierarchical => {
                        hier_ports.push(label_netname(&f.labels[l].text));
                    }
                    _ => {}
                }
            }
            let sg = Sg {
                inst: s.inst,
                real: Some(i),
                drivers: s.drivers.clone(),
                driver: None,
                conn: None,
                strong: false,
                local_driver: false,
                multiple: false,
                hier_pins,
                hier_ports,
                absorbed_by: None,
                absorbed: Vec::new(),
                bus_neighbors: Vec::new(),
                bus_parents: Vec::new(),
                dirty: false,
            };
            g.sgs.push(sg);
            g.resolve(i);
        }
        g.order = kicad_order(files, insts, geo)
            .into_iter()
            .filter(|&i| g.sgs[i].driver.is_some())
            .collect();
        // collectAllDriverValues
        for &s in &g.order {
            let c = g.conn(s);
            let full = g.full(c);
            if g.conns[c].kind == Kind::Vector {
                let prefix = format!("{}[]", full.split('[').next().unwrap_or(""));
                g.by_name.entry(prefix).or_default().push(s);
            }
            g.by_name.entry(full).or_default().push(s);
            g.sgs[s].dirty = true;
        }
        g
    }

    /// The connection of a live subgraph with a driver
    fn conn(&self, s: SgId) -> ConnId {
        self.sgs[s]
            .conn
            .expect("a subgraph in the driver list has a connection")
    }

    /// `ResolveDrivers`: picks the driver and sets up its connection
    fn resolve(&mut self, s: SgId) {
        let sg = &mut self.sgs[s];
        let (driver, top) = resolve_drivers(&mut sg.drivers);
        if top >= Some(Priority::HierLabel) {
            sg.strong = true;
        }
        sg.local_driver = top < Some(Priority::GlobalPowerPin);
        if sg.strong && sg.drivers.len() > 1 {
            sg.multiple = true;
        }
        sg.driver = driver;
        let Some(d) = driver else {
            return;
        };
        let d = sg.drivers[d].clone();
        let inst = sg.inst;
        let c = self.new_conn(inst, true);
        self.configure(c, &d.name, d.bus.as_ref());
        self.set_source(c, source(&d));
        self.sgs[s].conn = Some(c);
    }

    fn live(&self, mut s: SgId) -> SgId {
        while let Some(a) = self.sgs[s].absorbed_by {
            s = a;
        }
        s
    }

    fn prio(&self, s: SgId) -> Priority {
        let sg = &self.sgs[s];
        sg.driver.map_or(Priority::None, |d| sg.drivers[d].prio)
    }

    /// `recacheSubgraphName`
    fn recache(&mut self, s: SgId, old: &str) {
        if let Some(v) = self.by_name.get_mut(old) {
            v.retain(|&x| x != s);
        }
        let new = self.full(self.conn(s));
        self.by_name.entry(new).or_default().push(s);
    }

    /// The name of a sheet pin as its driver
    fn pin_name(&self, inst: usize, sheet: usize, pin: usize) -> String {
        let f = &self.files[self.insts[inst].file];
        label_netname(&f.sheets[sheet].pins[pin].name)
    }

    /// `generateBusAliasMembers`: a strong subgraph without items for every net member of every bus label
    fn add_bus_members(&mut self) {
        let mut new = Vec::new();
        for &s in &self.order {
            let inst = self.sgs[s].inst;
            for d in &self.sgs[s].drivers {
                if !matches!(d.item, Item::Label(_)) || d.bus.is_none() {
                    continue;
                }
                let tmp = self.conns.len();
                let mut members = Vec::new();
                {
                    // Members as the label names them, without touching the graph's connections
                    let mut scratch = Graph {
                        files: self.files,
                        insts: self.insts,
                        aliases: self.aliases,
                        conns: Vec::new(),
                        sgs: Vec::new(),
                        order: Vec::new(),
                        by_name: HashMap::new(),
                        by_sheet: Vec::new(),
                        child_of: HashMap::new(),
                    };
                    let c = scratch.new_conn(inst, true);
                    scratch.configure(c, &d.name, d.bus.as_ref());
                    for &m in &scratch.conns[c].members {
                        let x = &scratch.conns[m];
                        if x.kind == Kind::Net {
                            members.push(format!("{}{}{}", x.local_prefix, x.local_name, x.suffix));
                        }
                    }
                }
                debug_assert_eq!(tmp, self.conns.len(), "no connection was added");
                for name in members {
                    new.push((inst, name));
                }
            }
        }
        for (inst, name) in new {
            let c = self.new_conn(inst, true);
            self.conns[c].kind = Kind::Net;
            self.conns[c].name = name;
            let s = self.sgs.len();
            self.sgs.push(Sg {
                inst,
                real: None,
                drivers: Vec::new(),
                driver: None,
                conn: Some(c),
                strong: true,
                local_driver: false,
                multiple: false,
                hier_pins: Vec::new(),
                hier_ports: Vec::new(),
                absorbed_by: None,
                absorbed: Vec::new(),
                bus_neighbors: Vec::new(),
                bus_parents: Vec::new(),
                dirty: false,
            });
            // Filed under the bare name, as KiCad does
            let bare = self.bare(c);
            self.by_name.entry(bare).or_default().push(s);
            self.order.push(s);
        }
    }

    /// The connections of a subgraph's other strong drivers (`add_connections_to_check`)
    fn secondary(&mut self, s: SgId, out: &mut Vec<ConnId>) {
        let Some(c) = self.sgs[s].conn else { return };
        let (kind, bare) = (self.conns[c].kind, self.bare(c));
        let inst = self.sgs[s].inst;
        let chosen = self.sgs[s].driver;
        let drivers = self.sgs[s].drivers.clone();
        for (i, d) in drivers.iter().enumerate() {
            if Some(i) == chosen {
                continue;
            }
            let Some(x) = self.default_conn(d, inst) else {
                continue;
            };
            if self.conns[x].kind != kind || self.bare(x) == bare {
                continue;
            }
            out.push(x);
        }
    }

    /// `getDefaultConnection`: a label's or power pin's own connection
    fn default_conn(&mut self, d: &Driver, inst: usize) -> Option<ConnId> {
        let ok = matches!(d.item, Item::Label(_))
            || (matches!(d.item, Item::Pin(..))
                && matches!(d.prio, Priority::LocalPowerPin | Priority::GlobalPowerPin));
        if !ok {
            return None;
        }
        let c = self.new_conn(inst, true);
        self.configure(c, &d.name, d.bus.as_ref());
        Some(c)
    }

    /// The weakly driven subgraph's next name: `_1`, `_2`, ... after it (for a group, after its prefix)
    fn suffixed(&mut self, c: ConnId, base: &str, n: usize) -> String {
        if self.conns[c].kind == Kind::Group {
            let prefix = self.conns[c].bus_prefix.clone();
            let shown = if prefix.is_empty() { "BUS" } else { &prefix };
            let rest: String = base.chars().skip(prefix.chars().count()).collect();
            let label = format!("{shown}_{n}{rest}");
            let bus = Bus::parse(&super::unescape(&label)).map(|b| b.with_aliases(self.aliases));
            let src = self.conns[c].source;
            self.configure(c, &label, bus.as_ref());
            self.set_source(c, src);
        } else {
            self.conns[c].suffix = format!("_{n}");
        }
        self.full(c)
    }

    /// `processSubGraphs`
    fn process(&mut self) {
        self.file_by_sheet();
        let mut invalidated: BTreeSet<SgId> = BTreeSet::new();
        for s in self.order.clone() {
            if self.sgs[s].absorbed_by.is_some() {
                continue;
            }
            if !self.sgs[s].strong {
                self.suffix_weak(s);
            }
            self.sgs[s].dirty = true;
            if self.sgs[s].strong {
                self.absorb_same_sheet(s, &mut invalidated);
            }
        }
        for s in invalidated {
            if self.sgs[s].absorbed_by.is_none() {
                self.resolve(s);
            }
        }
        self.order.retain(|&s| self.sgs[s].absorbed_by.is_none());
        for list in &mut self.by_sheet {
            list.clear();
        }
        self.file_by_sheet();
    }

    /// Files the subgraphs of `order` under their sheet instance
    fn file_by_sheet(&mut self) {
        for &s in &self.order {
            let inst = self.sgs[s].inst;
            self.by_sheet[inst].push(s);
        }
    }

    /// A weakly driven subgraph whose name another subgraph has takes a `_n` suffix; a sheet pin driving it is
    /// promoted to strong
    fn suffix_weak(&mut self, s: SgId) {
        let conn = self.conn(s);
        let name = self.full(conn);
        let mut key = name.clone();
        let mut count = self.by_name.get(&key).map_or(0, Vec::len);
        if count <= 1 && self.conns[conn].kind == Kind::Vector {
            let prefix = format!("{}[]", name.split('[').next().unwrap_or(""));
            if let Some(v) = self.by_name.get(&prefix) {
                key = prefix;
                count = v.len();
            }
        }
        if count > 1 {
            let mut n = 1;
            let mut new_name = self.suffixed(conn, &name, n);
            while self.by_name.contains_key(&new_name) {
                n += 1;
                new_name = self.suffixed(conn, &name, n);
            }
            if let Some(v) = self.by_name.get_mut(&key) {
                v.retain(|&x| x != s);
            }
            self.by_name.entry(new_name).or_default().push(s);
            self.promote_sheet_pin(s);
        } else if self.sgs[s].driver.is_some() {
            self.promote_sheet_pin(s);
        }
    }

    /// A strong subgraph absorbs the strong subgraphs of its sheet driven by one of its names; a bus links the
    /// nets named like its members as neighbours instead
    fn absorb_same_sheet(&mut self, s: SgId, invalidated: &mut BTreeSet<SgId>) {
        let conn = self.conn(s);
        let inst = self.sgs[s].inst;
        let candidates: Vec<SgId> = self.by_sheet[inst]
            .iter()
            .copied()
            .filter(|&c| c != s && self.sgs[c].absorbed_by.is_none() && self.sgs[c].strong)
            .collect();
        let first = self.copy(conn);
        let mut check = vec![first];
        self.secondary(s, &mut check);
        let mut checked: HashSet<ConnId> = HashSet::new();
        let mut i = 0;
        while i < check.len() {
            let member = check[i];
            i += 1;
            if !checked.insert(member) {
                continue;
            }
            if self.is_bus(member) {
                check.extend(self.conns[member].members.clone());
            }
            let test = self.bare(member);
            for &cand in &candidates {
                if self.sgs[cand].absorbed_by.is_some() || !self.matches(cand, &test) {
                    continue;
                }
                let cand_conn = self.conn(cand);
                if self.is_bus(conn) && self.conns[cand_conn].kind == Kind::Net {
                    add_link(&mut self.sgs[s].bus_neighbors, member, cand);
                    add_link(&mut self.sgs[cand].bus_parents, member, s);
                } else if (!self.is_bus(conn) && !self.is_bus(cand_conn))
                    || self.conns[conn].kind == self.conns[cand_conn].kind
                {
                    self.secondary(cand, &mut check);
                    self.absorb(s, cand);
                    invalidated.insert(s);
                }
            }
        }
    }

    /// Whether a candidate subgraph is driven by `name` (its chosen driver, or another of its strong drivers)
    fn matches(&self, cand: SgId, name: &str) -> bool {
        let sg = &self.sgs[cand];
        if self.bare(self.conn(cand)) == name {
            return true;
        }
        if !sg.multiple {
            return false;
        }
        sg.drivers.iter().enumerate().any(|(i, d)| {
            Some(i) != sg.driver
                && !matches!(d.item, Item::SheetPin(..))
                && match d.item {
                    Item::Pin(..) => {
                        matches!(d.prio, Priority::LocalPowerPin | Priority::GlobalPowerPin)
                            && d.name == name
                    }
                    _ => d.name == name,
                }
        })
    }

    /// A sheet pin driver becomes strong unless a global name on its sheet has its name
    fn promote_sheet_pin(&mut self, s: SgId) {
        let sg = &self.sgs[s];
        let Some(d) = sg.driver else { return };
        if !matches!(sg.drivers[d].item, Item::SheetPin(..)) {
            return;
        }
        let bare = self.bare(self.conn(s));
        if let Some(v) = self.by_name.get(&bare)
            && v.iter().any(|&c| self.sgs[c].inst == sg.inst)
        {
            return;
        }
        self.sgs[s].strong = true;
    }

    /// `Absorb`
    fn absorb(&mut self, s: SgId, other: SgId) {
        let o = std::mem::take(&mut self.sgs[other].drivers);
        let pins = std::mem::take(&mut self.sgs[other].hier_pins);
        let ports = std::mem::take(&mut self.sgs[other].hier_ports);
        let nb = std::mem::take(&mut self.sgs[other].bus_neighbors);
        let bp = std::mem::take(&mut self.sgs[other].bus_parents);
        let mut sub = std::mem::take(&mut self.sgs[other].absorbed);
        let multiple = self.sgs[other].multiple;
        {
            let me = &mut self.sgs[s];
            me.drivers.extend(o);
            me.hier_pins.extend(pins);
            me.hier_ports.extend(ports);
            me.bus_neighbors.extend(nb);
            me.bus_parents.extend(bp);
            me.multiple |= multiple;
        }
        sub.push(other);
        for &x in &sub {
            self.sgs[x].absorbed_by = Some(s);
        }
        self.sgs[s].absorbed.extend(sub);
        let o = &mut self.sgs[other];
        o.dirty = false;
        o.driver = None;
        o.conn = None;
    }

    /// The global-name equivalence classes take one name each
    fn canonical_globals(&mut self) {
        let globals: Vec<SgId> = self
            .order
            .iter()
            .copied()
            .filter(|&s| !self.sgs[s].local_driver)
            .collect();
        let mut root: HashMap<SgId, SgId> = HashMap::new();
        fn find(root: &mut HashMap<SgId, SgId>, mut x: SgId) -> SgId {
            while let Some(&p) = root.get(&x) {
                if p == x {
                    break;
                }
                x = p;
            }
            x
        }
        let mut by_name: Vec<(String, Vec<SgId>)> = Vec::new();
        for &s in &globals {
            for d in &self.sgs[s].drivers {
                if d.prio < Priority::GlobalPowerPin {
                    continue;
                }
                match by_name.iter_mut().find(|(n, _)| *n == d.name) {
                    Some((_, v)) => v.push(s),
                    None => by_name.push((d.name.clone(), vec![s])),
                }
            }
        }
        for (_, list) in &by_name {
            for &b in &list[1..] {
                let a = list[0];
                root.entry(a).or_insert(a);
                root.entry(b).or_insert(b);
                let (ra, rb) = (find(&mut root, a), find(&mut root, b));
                if ra == rb {
                    continue;
                }
                let (pa, pb) = (self.prio(ra), self.prio(rb));
                let a_first = if pa != pb {
                    pa > pb
                } else {
                    self.full(self.conn(ra)) < self.full(self.conn(rb))
                };
                if a_first {
                    root.insert(rb, ra);
                } else {
                    root.insert(ra, rb);
                }
            }
        }
        let mut keys: Vec<SgId> = root.keys().copied().collect();
        keys.sort_unstable();
        for s in keys {
            let r = find(&mut root, s);
            if r == s {
                continue;
            }
            let (a, b) = (self.conn(s), self.conn(r));
            if self.full(a) != self.full(b) {
                self.clone_into(a, b);
            }
        }
    }

    /// The propagation loop of `buildConnectionGraph`
    fn propagate_all(&mut self) {
        let globals: Vec<SgId> = self
            .order
            .iter()
            .copied()
            .filter(|&s| !self.sgs[s].local_driver)
            .collect();
        for s in self.order.clone() {
            if !self.sgs[s].dirty {
                continue;
            }
            if !self.sgs[s].local_driver && self.sgs[s].multiple {
                let drivers = self.sgs[s].drivers.clone();
                let chosen = self.sgs[s].driver;
                for (i, d) in drivers.iter().enumerate() {
                    if Some(i) == chosen || d.name == self.full(self.conn(s)) {
                        continue;
                    }
                    let global = d.prio >= Priority::GlobalPowerPin;
                    for &c in &globals {
                        if c == s || (!global && self.sgs[c].inst != self.sgs[s].inst) {
                            continue;
                        }
                        let hits = self.sgs[c]
                            .drivers
                            .iter()
                            .filter(|x| x.name == d.name)
                            .count();
                        for _ in 0..hits {
                            let (a, b) = (self.conn(c), self.conn(s));
                            self.clone_into(a, b);
                            self.sgs[c].dirty = false;
                            self.propagate(c, false);
                        }
                    }
                }
            }
            self.propagate(s, false);
        }
        for s in self.order.clone() {
            if self.sgs[s].dirty {
                self.propagate(s, true);
            }
        }
    }

    /// The subgraphs one step away through sheet pins and hierarchical labels (`visit`)
    fn visit(&self, parent: SgId, visited: &HashSet<SgId>, out: &mut Vec<SgId>) {
        let p = &self.sgs[parent];
        for &(sh, pin) in &p.hier_pins {
            let Some(&child) = self.child_of.get(&(p.inst, sh)) else {
                continue;
            };
            let name = self.pin_name(p.inst, sh, pin);
            for &c in &self.by_sheet[child] {
                let cs = &self.sgs[c];
                if !cs.strong || cs.hier_ports.is_empty() || visited.contains(&c) {
                    continue;
                }
                if cs.hier_ports.contains(&name) {
                    out.push(c);
                }
            }
        }
        let inst = &self.insts[p.inst];
        let (Some(up), Some(sheet)) = (inst.parent, inst.sheet_in_parent) else {
            return;
        };
        let kind = self.conns[self.conn(parent)].kind;
        for port in &p.hier_ports {
            for &c in &self.by_sheet[up] {
                let cs = &self.sgs[c];
                if cs.hier_pins.is_empty()
                    || visited.contains(&c)
                    || self.conns[self.conn(c)].kind != kind
                {
                    continue;
                }
                if cs
                    .hier_pins
                    .iter()
                    .any(|&(sh, pin)| sh == sheet && self.pin_name(up, sh, pin) == *port)
                {
                    out.push(c);
                }
            }
        }
    }

    /// `propagateToNeighbors`
    fn propagate(&mut self, s: SgId, force: bool) {
        let mut stale: Vec<ConnId> = Vec::new();
        if self.is_bus(self.conn(s)) {
            self.bus_neighbors(s, force, &mut stale);
        }
        let (ports, pins) = (
            !self.sgs[s].hier_ports.is_empty(),
            !self.sgs[s].hier_pins.is_empty(),
        );
        if !force && ports && pins {
            return;
        }
        if !ports && !pins {
            self.sgs[s].dirty = false;
            return;
        }
        let chain = self.chain(s);
        let best = self.best_of(&chain);
        let conn = self.conn(best);
        for &c in &chain {
            let target = self.conn(c);
            let old = self.full(target);
            self.clone_into(target, conn);
            if old != self.full(conn) {
                self.recache(c, &old);
            }
            if self.is_bus(conn) {
                self.bus_neighbors(c, force, &mut stale);
            }
        }
        if self.is_bus(conn) {
            for m in stale.clone() {
                for &c in &chain {
                    if let Some(member) = self.match_member(self.conn(c), m) {
                        self.clone_into(member, m);
                        self.bus_neighbors(c, force, &mut stale);
                    }
                }
            }
        }
        self.sgs[s].dirty = false;
    }

    /// The subgraphs joined to `s` through sheet pins and hierarchical labels, `s` first, in the order reached
    fn chain(&mut self, s: SgId) -> Vec<SgId> {
        let mut visited: HashSet<SgId> = HashSet::from([s]);
        let mut chain = vec![s];
        let mut search = Vec::new();
        self.visit(s, &visited, &mut search);
        let mut i = 0;
        while i < search.len() {
            let child = search[i];
            i += 1;
            if visited.insert(child) {
                chain.push(child);
                let mut more = Vec::new();
                self.visit(child, &visited, &mut more);
                search.extend(more);
            }
            self.sgs[child].dirty = false;
        }
        chain
    }

    /// The subgraph of `chain` whose name the whole chain takes
    fn best_of(&self, chain: &[SgId]) -> SgId {
        let mut best = chain[0];
        let mut highest = self.prio(best);
        if highest >= Priority::GlobalPowerPin {
            return best;
        }
        let mut best_strong = highest >= Priority::HierLabel;
        let mut best_name = self.full(self.conn(best));
        for &c in &chain[1..] {
            let prio = self.prio(c);
            let strong = prio >= Priority::HierLabel;
            let name = self.full(self.conn(c));
            let (d, bd) = (
                self.insts[self.sgs[c].inst].depth,
                self.insts[self.sgs[best].inst].depth,
            );
            if prio >= Priority::GlobalPowerPin
                || (!best_strong && strong)
                || (prio > highest && strong)
                || (prio == highest && strong && d < bd)
                || (best_strong == strong && d <= bd && prio == highest && name < best_name)
            {
                best = c;
                highest = prio;
                best_strong = strong;
                best_name = name;
            }
        }
        best
    }

    /// `propagate_bus_neighbors`: the nets a bus links take its members' names
    fn bus_neighbors(&mut self, pg: SgId, force: bool, stale: &mut Vec<ConnId>) {
        let mut keys: Vec<(String, usize)> = self.sgs[pg]
            .bus_neighbors
            .iter()
            .enumerate()
            .map(|(i, (k, _))| (self.full(*k), i))
            .collect();
        keys.sort();
        for (_, ki) in keys {
            let (key, set) = self.sgs[pg].bus_neighbors[ki].clone();
            for &n0 in &set {
                let n = self.live(n0);
                let parent = self.conn(pg);
                let mut member = self.match_member(parent, key);
                if member.is_none() {
                    'outer: for &sg in &set {
                        if !self.sgs[sg].multiple {
                            continue;
                        }
                        let inst = self.sgs[sg].inst;
                        for d in self.sgs[sg].drivers.clone() {
                            let Some(c) = self.default_conn(&d, inst) else {
                                continue;
                            };
                            member = self.match_member(parent, c);
                            if member.is_some() {
                                break 'outer;
                            }
                        }
                    }
                }
                let Some(member) = member else { continue };
                let nconn = self.conn(n);
                let nname = self.full(nconn);
                if nname == self.full(member) {
                    continue;
                }
                if self.conns[nconn].sheet != self.sgs[n].inst {
                    if self.conns[nconn].sheet != self.conns[parent].sheet {
                        continue;
                    }
                    if self.conns[parent]
                        .members
                        .iter()
                        .any(|&m| self.full(m) == nname)
                    {
                        continue;
                    }
                }
                if self.conns[nconn].kind != Kind::Net {
                    continue;
                }
                if self.prio(n) >= Priority::GlobalPowerPin {
                    self.clone_into(member, nconn);
                    stale.push(member);
                } else {
                    self.clone_into(nconn, member);
                    self.recache(n, &nname);
                    self.sgs[n].dirty = true;
                    self.propagate(n, force);
                    if self.full(nconn) != self.full(member) {
                        self.clone_into(member, nconn);
                        stale.push(member);
                    }
                }
            }
        }
    }

    /// A net linked to several buses links their members (the last loop of `buildConnectionGraph`)
    fn link_bus_parents(&mut self) {
        for s in self.order.clone() {
            if self.sgs[s].bus_parents.len() < 2 {
                continue;
            }
            let conn = self.conn(s);
            if self.conns[conn].kind != Kind::Net {
                continue;
            }
            for (link, parents) in self.sgs[s].bus_parents.clone() {
                for p in parents {
                    let p = self.live(p);
                    for bus in self.sharing_name(p) {
                        let bc = self.conn(bus);
                        let Some(m) = self.match_member(bc, link) else {
                            continue;
                        };
                        if self.full(conn) == self.full(m) {
                            continue;
                        }
                        let old = self.full(m);
                        let mut stale = Vec::new();
                        for (k, nbs) in &self.sgs[bus].bus_neighbors {
                            if self.match_member(bc, *k) != Some(m) {
                                continue;
                            }
                            stale.extend(
                                nbs.iter()
                                    .copied()
                                    .filter(|&x| self.prio(x) < Priority::GlobalPowerPin),
                            );
                        }
                        self.clone_into(m, conn);
                        if let Some(v) = self.by_name.get(&old) {
                            stale.extend(v.iter().copied());
                        }
                        for x in stale {
                            let x = self.live(x);
                            let xc = self.conn(x);
                            let before = self.full(xc);
                            self.clone_into(xc, conn);
                            if before != self.full(xc) {
                                self.recache(x, &before);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The bus subgraphs named like `s`, `s` first (`busSubgraphsSharingName`)
    fn sharing_name(&self, s: SgId) -> Vec<SgId> {
        let name = self.full(self.conn(s));
        let mut out = vec![s];
        for &c in self.by_name.get(&name).into_iter().flatten() {
            let c = self.live(c);
            let cc = self.conn(c);
            if c != s && self.is_bus(cc) && self.full(cc) == name {
                out.push(c);
            }
        }
        out
    }

    /// The final names by geometric subgraph
    fn naming(&self, n: usize) -> Naming {
        let mut out = Naming {
            name: vec![None; n],
            joined_into: vec![None; n],
        };
        for (i, sg) in self.sgs.iter().enumerate() {
            let Some(real) = sg.real else { continue };
            let live = self.live(i);
            if live != i {
                out.joined_into[real] = self.sgs[live].real;
            }
            let ls = &self.sgs[live];
            // A weakly driven subgraph whose only driver is one pin is unconnected
            if !ls.strong
                && ls.drivers.len() == 1
                && let Some(nc) = &ls.drivers[0].nc_name
            {
                out.name[real] = Some((nc.clone(), NameKind::Pin));
                continue;
            }
            let Some(c) = ls.conn else {
                continue;
            };
            if self.is_bus(c) {
                continue;
            }
            let kind = match self.conns[c].source {
                Source::PowerPin { .. } => NameKind::Power,
                Source::Pin => NameKind::Pin,
                _ => NameKind::Label,
            };
            out.name[real] = Some((self.full(c), kind));
        }
        out
    }
}

fn add_link(list: &mut Vec<(ConnId, BTreeSet<SgId>)>, key: ConnId, sg: SgId) {
    match list.iter_mut().find(|(k, _)| *k == key) {
        Some((_, set)) => {
            set.insert(sg);
        }
        None => list.push((key, BTreeSet::from([sg]))),
    }
}

/// What a driver's connection is named after
fn source(d: &Driver) -> Source {
    match d.item {
        Item::Pin(..) => match d.prio {
            Priority::GlobalPowerPin => Source::PowerPin { local: false },
            Priority::LocalPowerPin => Source::PowerPin { local: true },
            _ => Source::Pin,
        },
        Item::Label(_) if d.prio == Priority::Global => Source::GlobalLabel,
        _ => Source::Label,
    }
}
