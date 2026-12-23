//! The walk over the conduction graph (NET-10) of a circuit: breadth first from the start, one wire for each board's
//! part of a net, so that a pair of mated connectors is a step like any other.

use super::query::{
    Contact, Direction, Effect, End, EndSupply, Rail, Side, Step, Through, Trace, TraceQuery,
    Traced, Way, Wire,
};
use better_erc::Config;
use better_erc::analysis::conduction::{Conduction, Edge, Element};
use better_erc::analysis::divider::Divider;
use better_erc::analysis::feed::Feeds;
use better_erc::analysis::graph::net_pins;
use better_erc::analysis::pins::{Drive, Pins};
use better_erc::analysis::pull::pulls;
use better_erc::analysis::supply::part_rails;
use better_erc::analysis::value::{Values, format_si};
use better_erc::checks::Ctx;
use better_erc::lookup::NetPower;
use better_erc::model::{
    BoardId, EcadPinType, NetId, PartClass, PartId, PinId, Subject, Unit, View,
};
use better_erc::workspace::query::{Named, Selected};
use better_erc::workspace::{Circuit, ItemRef, Selection};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The most nets one start adds before the trace stops; going on from a net allows as many again
const WIRES_MAX: usize = 40;

/// A tap that keeps more than this share of the voltage above it is a pulled net behind a series resistor
const DIVIDER_SHARE_MAX: f64 = 0.9;

/// Volts closer than this are one level
const SAME_LEVEL: f64 = 0.05;

/// Answers the query
pub(super) fn trace(query: &TraceQuery, on: &Selection) -> Traced {
    let Some(item) = &query.start else {
        return Traced::NoStart;
    };
    let mut projects = on.projects.iter();
    let found = projects.find_map(|s| Some((s, s.snapshot.resolve(item)?)));
    let Some((selected, subject)) = found else {
        return Traced::Gone;
    };
    let board = subject.board();
    let Some(circuit) = selected.snapshot.circuit(board) else {
        return Traced::Gone;
    };
    let (net, pin) = match subject {
        Subject::Net(_, net) => (circuit.net(board, net), None),
        Subject::Pin(_, own) => {
            let pin = circuit.pin(board, own);
            let net = pin.and_then(|p| circuit.on().pin(p).net);
            if net.is_none() {
                return Traced::NotConnected(pin_named(selected, board, own).name);
            }
            (net, pin)
        }
        _ => return Traced::Gone,
    };
    let Some(net) = net else {
        return Traced::Gone;
    };
    if circuit.analyses.power.is_power_net(net) {
        return Traced::Power(circuit.on().net(net).name.clone());
    }

    let graph = Graph::of(circuit);
    let mut walk = Walk::new(on, selected, circuit, &graph, query.parts_max);
    let Some((first, _)) = walk.wire(net, board, 0, None) else {
        return Traced::Gone;
    };
    walk.follow(first);
    for item in &query.further {
        let place = walk.trace.wires.iter().position(|w| w.net.item == *item);
        if let Some(place) = place {
            walk.follow(place);
        }
    }
    walk.hang(pin);
    walk.trace.start = pin.map(|p| walk.end(p));
    Traced::Trace(Box::new(walk.trace))
}

/// The analyses of a circuit that its snapshot does not keep
struct Graph {
    values: Values,
    pins: Pins,
    feeds: Feeds,
    conduction: Conduction,
    /// The pins each pin of a mated connector meets on the other board
    mates: BTreeMap<PinId, Vec<PinId>>,
}

impl Graph {
    fn of(circuit: &Circuit) -> Graph {
        let config = Config::default();
        let cx = Ctx::new(&circuit.design, circuit.board, circuit.variant, &config);
        let (view, a) = (circuit.view(), &circuit.analyses);
        let values = Values::of(view, &a.classes);
        let data = &cx.part_data().entries;
        let pins = Pins::of(view, &a.classes, &a.power, data, cx.mcu_pins());
        let feeds = Feeds::of(view, &a.classes, &values, &a.power);
        let conduction = Conduction::of(view, &a.classes, &values, &a.power, &pins);
        let mut mates: BTreeMap<PinId, Vec<PinId>> = BTreeMap::new();
        if circuit.map.is_some() {
            for link in &circuit.design.links {
                for (a, b) in link.pairs(&circuit.design) {
                    mates.entry(a).or_default().push(b);
                    mates.entry(b).or_default().push(a);
                }
            }
        }
        Graph {
            values,
            pins,
            feeds,
            conduction,
            mates,
        }
    }
}

/// A net on one board of the circuit
type Place = (NetId, BoardId);

/// A way on from a wire
enum On<'a> {
    Edge(&'a Edge),
    /// The mated connectors: the part and its pins here, then on the other board
    Mate((PartId, Vec<PinId>), (PartId, Vec<PinId>)),
}

struct Walk<'a> {
    on: &'a Selection,
    selected: &'a Selected,
    circuit: &'a Circuit,
    view: View<'a>,
    graph: &'a Graph,
    parts_max: usize,
    trace: Trace,
    /// The place of each wire, in the order of [`Trace::wires`]
    places: Vec<Place>,
    /// The pin each wire was entered by, when that was a throw of a switch or mux: the signal does not go on to
    /// another throw from there
    throws: Vec<Option<PinId>>,
    boards: Vec<BoardId>,
    /// The edges and pairs of connectors that are steps, by their pins
    passed: BTreeSet<(PinId, PinId)>,
    /// The rails looked up already, as the board that asked names them
    rails: BTreeMap<Place, Rail>,
}

impl<'a> Walk<'a> {
    fn new(
        on: &'a Selection,
        selected: &'a Selected,
        circuit: &'a Circuit,
        graph: &'a Graph,
        parts_max: usize,
    ) -> Walk<'a> {
        Walk {
            on,
            selected,
            circuit,
            view: circuit.view(),
            graph,
            parts_max,
            trace: Trace::default(),
            places: Vec::new(),
            throws: Vec::new(),
            boards: Vec::new(),
            passed: BTreeSet::new(),
            rails: BTreeMap::new(),
        }
    }

    /// The wire at a place and whether it is a new one; `None` when the net is not on that board
    fn wire(
        &mut self,
        net: NetId,
        board: BoardId,
        depth: usize,
        throw: Option<PinId>,
    ) -> Option<(usize, bool)> {
        if let Some(known) = self.places.iter().position(|p| *p == (net, board)) {
            return Some((known, false));
        }
        let snapshot = &self.selected.snapshot;
        let members = self.circuit.members(net);
        let own = members.iter().find(|(b, _)| *b == board)?.1;
        let item = snapshot.item(Subject::Net(board, own))?;
        let at = self.boards.iter().position(|b| *b == board);
        let at = at.unwrap_or_else(|| {
            self.boards.push(board);
            self.trace.boards.push(item.board.name.clone());
            self.boards.len() - 1
        });
        let items = members
            .iter()
            .filter_map(|(b, n)| snapshot.item(Subject::Net(*b, *n)));
        self.trace.wires.push(Wire {
            net: Named {
                item,
                name: snapshot.design.board(board).net(own).name.clone(),
            },
            members: items.collect(),
            board: at,
            depth,
            sides: Vec::new(),
            ends: Vec::new(),
            left: 0,
        });
        self.places.push((net, board));
        self.throws.push(throw);
        Some((self.places.len() - 1, true))
    }

    /// Goes on from a wire until every way ends or meets a limit
    fn follow(&mut self, from: usize) {
        self.trace.wires[from].depth = 0;
        let wires_max = self.places.len() + WIRES_MAX;
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            let depth = self.trace.wires[at].depth;
            let mut left = 0;
            for way in self.ways(at) {
                let (place, throw) = self.far(at, &way);
                let is_known = self.places.contains(&place);
                if !is_known && (depth >= self.parts_max || self.places.len() >= wires_max) {
                    left += 1;
                    continue;
                }
                let Some((to, is_new)) = self.wire(place.0, place.1, depth + 1, throw) else {
                    continue;
                };
                self.pass(at, to, &way);
                if is_new {
                    queue.push_back(to);
                }
            }
            self.trace.wires[at].left = left;
        }
    }

    fn board_of(&self, pin: PinId) -> BoardId {
        self.circuit
            .origin(Subject::Pin(self.circuit.board, pin))
            .board()
    }

    /// The channels at a wire. A MOSFET's body diode beside its channel is no way of its own.
    fn edges(&self, at: usize) -> Vec<&'a Edge> {
        let (net, board) = self.places[at];
        let edges: Vec<&Edge> = self.graph.conduction.edges_at(net).collect();
        let has_channel = |e: &Edge| {
            edges.iter().any(|o| {
                o.part == e.part
                    && matches!(o.element, Element::Transistor { .. })
                    && o.far(net) == e.far(net)
            })
        };
        let own = edges.iter().copied().filter(|e| {
            self.board_of(e.pin_at(net)) == board
                && !(e.element == Element::BodyDiode && has_channel(e))
        });
        own.collect()
    }

    /// The ways on from a wire that are no step yet
    fn ways(&self, at: usize) -> Vec<On<'a>> {
        let (net, board) = self.places[at];
        let edges = self.edges(at).into_iter();
        let mut out: Vec<On<'_>> = edges
            .filter(|e| self.is_way(at, e) && !self.passed.contains(&e.pins))
            .map(On::Edge)
            .collect();
        let b = self.circuit.on();
        let mut mated: BTreeMap<(PartId, PartId), (Vec<PinId>, Vec<PinId>)> = BTreeMap::new();
        for near in net_pins(b, net).filter(|p| self.board_of(*p) == board) {
            for far in self.graph.mates.get(&near).into_iter().flatten() {
                if b.pin(*far).net == Some(net) && !self.passed.contains(&(near, *far)) {
                    let pair = (b.pin(near).part, b.pin(*far).part);
                    let pins = mated.entry(pair).or_default();
                    pins.0.push(near);
                    pins.1.push(*far);
                }
            }
        }
        out.extend(
            mated
                .into_iter()
                .map(|((a, b), (near, far))| On::Mate((a, near), (b, far))),
        );
        out
    }

    /// Whether the signal goes on through a channel at a wire
    fn is_way(&self, at: usize, edge: &Edge) -> bool {
        let net = self.places[at].0;
        !self.circuit.analyses.power.is_power_net(edge.far(net))
            && edge.element != Element::Clamp
            && !self.is_other_throw(at, edge)
            && !self.is_switched_pull(net, edge)
            && !self
                .divider(net)
                .is_some_and(|(_, parts)| parts.iter().any(|(p, _)| *p == edge.part))
    }

    /// Whether a channel leads to another position of the switch the signal came through
    fn is_other_throw(&self, at: usize, edge: &Edge) -> bool {
        is_throw(edge.element) && self.throws[at] == Some(edge.pin_at(self.places[at].0))
    }

    /// Whether a resistor is a pull-up whose supply an output switches
    fn is_switched_pull(&self, net: NetId, edge: &Edge) -> bool {
        if !matches!(edge.element, Element::Resistor(_)) {
            return false;
        }
        let (a, g) = (&self.circuit.analyses, self.graph);
        let found = pulls(self.view, &a.classes, &g.values, &a.power, &g.feeds, net);
        let mut switched = found.switched.iter();
        switched.any(|p| p.part == edge.part && p.via.is_none())
    }

    /// Where a way leads, and the pin it comes in by when that is a throw
    fn far(&self, at: usize, way: &On<'_>) -> (Place, Option<PinId>) {
        let net = self.places[at].0;
        match way {
            On::Edge(edge) => {
                let pin = edge.pin_at(edge.far(net));
                let throw = is_throw(edge.element).then_some(pin);
                ((edge.far(net), self.board_of(pin)), throw)
            }
            On::Mate(_, (_, pins)) => ((net, self.board_of(pins[0])), None),
        }
    }

    /// Makes a way a step
    fn pass(&mut self, from: usize, to: usize, way: &On<'_>) {
        let way = match way {
            On::Edge(edge) => {
                self.passed.insert(edge.pins);
                Way::Part(self.through(from, edge))
            }
            On::Mate((near, near_pins), (far, far_pins)) => {
                for (a, b) in near_pins.iter().zip(far_pins) {
                    self.passed.extend([(*a, *b), (*b, *a)]);
                }
                Way::Mated(self.contact(*near, near_pins), self.contact(*far, far_pins))
            }
        };
        self.trace.steps.push(Step { from, to, way });
    }

    fn contact(&self, part: PartId, pins: &[PinId]) -> Contact {
        let b = self.circuit.on();
        let mut numbers: Vec<String> = pins.iter().map(|p| b.pin(*p).number.clone()).collect();
        numbers.dedup();
        Contact {
            part: self.part(part),
            value: self.value(part),
            pins: numbers,
        }
    }

    fn through(&mut self, from: usize, edge: &Edge) -> Through {
        let (near, board) = self.places[from];
        let far = edge.far(near);
        let b = self.circuit.on();
        let number = |net| b.pin(edge.pin_at(net)).number.clone();
        let power = &self.circuit.analyses.power;
        let rails = match self.circuit.analyses.classes.get(edge.part).is_ic() {
            true => part_rails(self.view, power, edge.part),
            false => Vec::new(),
        };
        Through {
            part: self.part(edge.part),
            pins: (number(near), number(far)),
            has_more_pins: b.part(edge.part).pins.len() > 2,
            class: self.class(edge.part),
            value: self.value_at(edge),
            effect: self.effect(edge, (near, board)),
            rails: rails.into_iter().map(|r| self.rail(r, board)).collect(),
        }
    }

    fn effect(&self, edge: &Edge, (near, board): Place) -> Effect {
        let far = edge.far(near);
        let levels = (self.level(edge, near), self.level(edge, far));
        let is_translator = self.circuit.analyses.classes.get(edge.part).is_translator();
        match edge.element {
            Element::Resistor(Some(0.0)) | Element::Short => Effect::Joins,
            Element::Resistor(_) | Element::Inductor | Element::Ferrite | Element::Fuse => {
                Effect::Series
            }
            Element::Capacitor(_) | Element::Coupled => Effect::AcOnly,
            Element::Diode | Element::Zener | Element::BodyDiode | Element::Clamp => {
                Effect::OneWay {
                    along: edge.a == near,
                }
            }
            Element::Transistor { control } => match (levels, control) {
                ((Some(a), Some(b)), _) if (a - b).abs() > SAME_LEVEL => {
                    Effect::Level(Some(a), Some(b))
                }
                (_, Some(net)) => Effect::SwitchedBy(self.name_on(net, board)),
                (_, None) => Effect::Switch,
            },
            Element::PassGate | Element::Buffered if is_translator => {
                Effect::Level(levels.0, levels.1)
            }
            Element::Switch | Element::PassGate => Effect::Switch,
            Element::Buffered => Effect::Level(levels.0, levels.1),
            Element::Isolated => Effect::Isolates,
        }
    }

    /// The high level of a net at a part that passes it: from the pin's own supply, else the rail that pulls the net
    /// up, else a MOSFET's gate rail at its source, else the one supply of the ICs on the net
    fn level(&self, edge: &Edge, net: NetId) -> Option<f64> {
        let a = &self.circuit.analyses;
        let volts = |rail: NetId| a.power_tree.volts(rail);
        if let Some(rail) = self.supply_of(edge.pin_at(net)) {
            return volts(rail);
        }
        let pulled = self.graph.conduction.edges_at(net).filter_map(|e| {
            let far = e.far(net);
            let pulls = matches!(e.element, Element::Resistor(_)) && a.power.is_rail(far);
            pulls.then(|| volts(far)).flatten()
        });
        if let Some(v) = one_level(pulled) {
            return Some(v);
        }
        if let Element::Transistor {
            control: Some(gate),
        } = edge.element
            && net == edge.b
            && a.power.is_rail(gate)
        {
            return volts(gate);
        }
        let supplies = net_pins(self.circuit.on(), net)
            .filter_map(|p| self.supply_of(p))
            .filter_map(volts);
        one_level(supplies)
    }

    /// The net of the supply a pin's levels refer to
    fn supply_of(&self, pin: PinId) -> Option<NetId> {
        Some(self.graph.pins.get(pin)?.supply.as_ref()?.value)
    }

    /// Puts the side parts and the ends at every wire, `start` left out
    fn hang(&mut self, start: Option<PinId>) {
        for at in 0..self.places.len() {
            let sides = self.sides(at);
            let ends = self.ends(at, start);
            let wire = &mut self.trace.wires[at];
            wire.sides = sides;
            wire.ends = ends;
        }
    }

    fn sides(&mut self, at: usize) -> Vec<Side> {
        let (net, board) = self.places[at];
        let divider = self.divider(net);
        let mut out: Vec<Side> = divider
            .iter()
            .map(|(divider, parts)| self.divider_side(divider, parts, board))
            .collect();
        let in_divider = divider.map_or_else(Vec::new, |(_, parts)| parts);
        for edge in self.edges(at) {
            if self.is_way(at, edge)
                || self.passed.contains(&edge.pins)
                || in_divider.iter().any(|(p, _)| *p == edge.part)
            {
                continue;
            }
            let far = edge.far(net);
            let does = if self.is_other_throw(at, edge) {
                "other position, to".to_owned()
            } else if self.is_switched_pull(net, edge) {
                "pull-up, switched by".to_owned()
            } else {
                let is_ground = self.circuit.analyses.power.is_ground(far);
                hangs(
                    edge.element,
                    self.circuit.analyses.classes.get(edge.part),
                    is_ground,
                )
                .to_owned()
            };
            out.push(Side {
                parts: vec![(self.part(edge.part), self.value_at(edge))],
                does,
                to: Some(self.rail(far, board)),
            });
        }
        for pin in net_pins(self.circuit.on(), net) {
            let part = self.circuit.on().pin(pin).part;
            if self.board_of(pin) != board {
                continue;
            }
            let is_test_point = self.circuit.analyses.classes.get(part) == PartClass::TestPoint;
            let does = match self.view.fitted(part) {
                false => "not fitted",
                true if is_test_point => "test point",
                true => continue,
            };
            out.push(Side {
                parts: vec![(self.part(part), self.value(part))],
                does: does.to_owned(),
                to: None,
            });
        }
        out
    }

    /// The divider with its tap on a net and the parts of it that hang there: all of them below a rail, only the
    /// bottom when the top is a way to another signal
    fn divider(&self, net: NetId) -> Option<(Divider, Vec<(PartId, f64)>)> {
        let a = &self.circuit.analyses;
        let divider = Divider::at(self.view, &a.classes, &self.graph.values, &a.power, net)?;
        if divider.ratio() > DIVIDER_SHARE_MAX {
            return None;
        }
        let mut parts: Vec<(PartId, f64)> = divider
            .bottom
            .resistors()
            .map(|r| (r.part, r.ohms))
            .collect();
        if a.power.is_rail(divider.top.end) {
            parts.extend(divider.top.resistors().map(|r| (r.part, r.ohms)));
        }
        Some((divider, parts))
    }

    /// A divider as one side of its tap
    fn divider_side(&mut self, divider: &Divider, parts: &[(PartId, f64)], board: BoardId) -> Side {
        let of = self.rail(divider.top.end, board);
        Side {
            parts: parts
                .iter()
                .map(|(p, ohms)| (self.part(*p), Some(format_si(*ohms, Unit::Ohm))))
                .collect(),
            does: match of.volts {
                Some(volts) => format!("divider, {:.2} V of", divider.tap_volts(volts)),
                None => format!("divider, {:.1} % of", divider.ratio() * 100.0),
            },
            to: Some(of),
        }
    }

    fn ends(&mut self, at: usize, start: Option<PinId>) -> Vec<End> {
        let (net, board) = self.places[at];
        let b = self.circuit.on();
        let passed: BTreeSet<PinId> = self.edges(at).iter().map(|e| e.pin_at(net)).collect();
        let is_end = |pin: &PinId| {
            let part = b.pin(*pin).part;
            let mut mates = self.graph.mates.get(pin).into_iter().flatten();
            self.board_of(*pin) == board
                && Some(*pin) != start
                && self.view.fitted(part)
                && self.circuit.analyses.classes.get(part) != PartClass::TestPoint
                && !passed.contains(pin)
                && !mates.any(|m| b.pin(*m).net == Some(net))
        };
        let pins: Vec<PinId> = net_pins(b, net).filter(is_end).collect();
        let mut out: Vec<(PartId, End)> = Vec::new();
        for pin in pins {
            let part = b.pin(pin).part;
            let end = self.end(pin);
            let same = out.iter_mut().find(|(p, e)| {
                *p == part && (&e.function, e.direction) == (&end.function, end.direction)
            });
            match same {
                Some((_, known)) => {
                    known.title.push_str(", ");
                    known.title.push_str(&b.pin(pin).number);
                }
                None => out.push((part, end)),
            }
        }
        out.into_iter().map(|(_, end)| end).collect()
    }

    fn end(&mut self, pin: PinId) -> End {
        let p = self.circuit.on().pin(pin);
        let Subject::Pin(board, own) = self.circuit.origin(Subject::Pin(self.circuit.board, pin))
        else {
            unreachable!("a pin comes from a pin");
        };
        let named = pin_named(self.selected, board, own);
        let direction = match self.graph.pins.drive(pin) {
            Some(drive) => Some(match drive {
                Drive::Input => Direction::Input,
                Drive::PushPull => Direction::Output,
                Drive::OpenDrain => Direction::OpenDrain,
                Drive::OpenSource => Direction::OpenSource,
                Drive::Tristate => Direction::ThreeState,
                Drive::Bidirectional => Direction::Both,
            }),
            None => p.etype.get().and_then(|t| drawn_direction(*t)),
        };
        let function = p.alt.as_deref().unwrap_or(&p.name);
        let part = p.part;
        End {
            title: named.name.clone(),
            pin: named,
            class: self.class(part),
            value: self.value(part),
            function: stated(function),
            direction,
            supply: self.end_supply(pin, part, board),
        }
    }

    fn end_supply(&mut self, pin: PinId, part: PartId, board: BoardId) -> EndSupply {
        if has_no_supply(self.circuit.analyses.classes.get(part)) {
            return EndSupply::None;
        }
        if let Some(rail) = self.supply_of(pin) {
            return EndSupply::Rail(self.rail(rail, board));
        }
        match part_rails(self.view, &self.circuit.analyses.power, part)[..] {
            [] => EndSupply::Unknown("No pin of the part is on a rail.".to_owned()),
            [rail] => EndSupply::Rail(self.rail(rail, board)),
            ref several => {
                let names: Vec<String> = several.iter().map(|n| self.name_on(*n, board)).collect();
                EndSupply::Unknown(format!(
                    "The part has several supplies ({}), and no source says which one this pin uses.",
                    names.join(", ")
                ))
            }
        }
    }

    /// The net as a board has it: its own number there, or on the first board that has the net
    fn own(&self, net: NetId, board: BoardId) -> Option<(BoardId, NetId)> {
        let members = self.circuit.members(net);
        let here = members.iter().find(|(b, _)| *b == board);
        here.or(members.first()).copied()
    }

    /// The net's name on a board
    fn name_on(&self, net: NetId, board: BoardId) -> String {
        let design = &self.selected.snapshot.design;
        match self.own(net, board) {
            Some((board, own)) => design.board(board).net(own).name.clone(),
            None => self.circuit.on().net(net).name.clone(),
        }
    }

    fn rail(&mut self, net: NetId, board: BoardId) -> Rail {
        if let Some(known) = self.rails.get(&(net, board)) {
            return known.clone();
        }
        let own = self.own(net, board);
        let item = own.and_then(|(b, n)| self.selected.snapshot.item(Subject::Net(b, n)));
        let row = item.and_then(|i| self.on.net(&i)).map(|detail| detail.row);
        let rail = Rail {
            name: self.name_on(net, board),
            volts: match row.as_ref().map(|r| &r.power) {
                Some(NetPower::Rail { volts }) => *volts,
                _ => None,
            },
            is_rail: self.circuit.analyses.power.is_rail(net),
            supply: row.and_then(|r| r.supply),
        };
        self.rails.insert((net, board), rail.clone());
        rail
    }

    fn part(&self, part: PartId) -> Named {
        let origin = self.circuit.origin(Subject::Part(self.circuit.board, part));
        let Subject::Part(board, own) = origin else {
            unreachable!("a part comes from a part");
        };
        let snapshot = &self.selected.snapshot;
        Named {
            item: snapshot.item(origin).expect("the part is on its board"),
            name: snapshot.design.board(board).part(own).designator.clone(),
        }
    }

    fn class(&self, part: PartId) -> Option<String> {
        let class = self.circuit.analyses.classes.get(part);
        (class != PartClass::Unknown).then(|| class.describe())
    }

    /// The value of a part as its channel has it, else as the schematic writes it
    fn value_at(&self, edge: &Edge) -> Option<String> {
        match edge.element {
            Element::Resistor(Some(ohms)) => Some(format_si(ohms, Unit::Ohm)),
            Element::Capacitor(Some(farads)) => Some(format_si(farads, Unit::Farad)),
            _ => self.value(edge.part),
        }
    }

    fn value(&self, part: PartId) -> Option<String> {
        let value = self.view.value_text(part).and_then(stated)?;
        (value != self.part(part).name).then_some(value)
    }
}

/// A pin by its part's designator and its number on its own board
fn pin_named(selected: &Selected, board: BoardId, pin: PinId) -> Named {
    let snapshot = &selected.snapshot;
    let b = snapshot.design.board(board);
    let p = b.pin(pin);
    let item: Option<ItemRef> = snapshot.item(Subject::Pin(board, pin));
    Named {
        item: item.expect("the pin is on its board"),
        name: format!("{}.{}", b.part(p.part).designator, p.number),
    }
}

/// A text of the schematic; `None` for an empty one and for KiCad's `~`
fn stated(text: &str) -> Option<String> {
    (!matches!(text.trim(), "" | "~")).then(|| text.to_owned())
}

/// Whether a part of this class works without a supply of its own
fn has_no_supply(class: PartClass) -> bool {
    use PartClass as C;
    class.is_transistor()
        || matches!(
            class,
            C::Resistor
                | C::Thermistor { .. }
                | C::Capacitor { .. }
                | C::Inductor
                | C::FerriteBead
                | C::Diode { .. }
                | C::Connector { .. }
                | C::Mated
                | C::TestPoint
                | C::Switch { .. }
                | C::Relay
                | C::SolidStateRelay
                | C::Motor
                | C::Solenoid
                | C::Crystal
                | C::Fuse { .. }
                | C::Battery
                | C::Transformer
                | C::NetTie
                | C::Jumper
                | C::Fiducial
                | C::MountingHole
        )
}

/// Whether one of a part's channels conducts at a time
fn is_throw(element: Element) -> bool {
    matches!(element, Element::Switch | Element::PassGate)
}

/// The level all agree on
fn one_level(mut levels: impl Iterator<Item = f64>) -> Option<f64> {
    let first = levels.next()?;
    levels
        .all(|v| (v - first).abs() <= SAME_LEVEL)
        .then_some(first)
}

/// What a part between a net and a rail or ground does to the net
fn hangs(element: Element, class: PartClass, is_ground: bool) -> &'static str {
    match element {
        Element::Resistor(Some(0.0))
        | Element::Short
        | Element::Fuse
        | Element::Ferrite
        | Element::Inductor => "tied to",
        Element::Resistor(_) if is_ground => "pull-down to",
        Element::Resistor(_) => "pull-up to",
        Element::Capacitor(_) => "capacitor to",
        Element::Diode if class.is_led() => "LED to",
        Element::Diode | Element::BodyDiode => "diode to",
        Element::Zener | Element::Clamp => "clamp to",
        Element::Coupled => "winding to",
        Element::Transistor { .. }
        | Element::Switch
        | Element::PassGate
        | Element::Buffered
        | Element::Isolated => "switch to",
    }
}

/// The direction the symbol gives a pin
fn drawn_direction(etype: EcadPinType) -> Option<Direction> {
    match etype {
        EcadPinType::Input => Some(Direction::Input),
        EcadPinType::Output => Some(Direction::Output),
        EcadPinType::Bidirectional => Some(Direction::Both),
        EcadPinType::TriState => Some(Direction::ThreeState),
        EcadPinType::OpenCollector => Some(Direction::OpenDrain),
        EcadPinType::OpenEmitter => Some(Direction::OpenSource),
        _ => None,
    }
}
