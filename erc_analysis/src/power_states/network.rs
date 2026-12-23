//! The sources and feeds of a board: what may bring each net up, and which way power goes through the parts that
//! could pass it either way.

use super::{Bias, Control, Feed, PowerSource, PowerStates, Sources};
use crate::conduction::Element;
use crate::feed::{MAX_FEED_OHMS, SourceKind, negative_terminal};
use crate::graph::part_nets;
use crate::pins::PinUse;
use crate::power::RailKind;
use crate::power_tree::{Converter, ConverterKind};
use erc_model::class::{ConnectorKind, DiodeKind};
use erc_model::{Fact, NetId, NetKind, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// A part that passes power between two nets either way: a load switch, a transistor, a selected channel
struct Passage {
    part: PartId,
    a: NetId,
    b: NetId,
    enable: Option<PinId>,
    bias: Option<Bias>,
    control: Fact<Control>,
    way: Way,
}

/// Which way a passage goes when both its ends have power without it
#[derive(Clone, Copy)]
enum Way {
    /// From `a` to `b` by the part's pins
    Pins,
    /// A MOSFET with its body diode from this net to the other
    Body(NetId),
    /// Nothing says
    Open,
}

impl Passage {
    /// The feed that takes power on from one end
    fn feed(&self, from: NetId) -> Feed {
        let to = if from == self.a { self.b } else { self.a };
        let mut control = self.control.clone();
        match self.way {
            // Along its body diode a transistor always conducts
            Way::Body(anode) if anode == from => {
                control = Fact::new(
                    Control::Always,
                    Provenance::Derived {
                        rule: "through the body diode".to_owned(),
                    },
                );
            }
            Way::Pins if from == self.b => {
                control.source = Provenance::Assumed {
                    rule: "power goes in at the pin named as the output".to_owned(),
                };
            }
            _ => {}
        }
        Feed {
            part: self.part,
            from,
            to,
            enable: self.enable,
            bias: self.bias.clone(),
            control,
        }
    }

    /// The feed with power at both ends without this part: a switch works against its body diode, and only an ideal
    /// diode or an ORing stage works along it
    fn between_live_nets(&self) -> Option<Feed> {
        match self.way {
            Way::Pins => Some(self.feed(self.a)),
            Way::Body(anode) => {
                let cathode = if anode == self.a { self.b } else { self.a };
                let switched = matches!(self.control.value, Control::Driven { .. });
                Some(self.feed(if switched { cathode } else { anode }))
            }
            Way::Open => None,
        }
    }
}

pub(super) fn build(src: Sources) -> PowerStates {
    let mut feeds = src.converters();
    feeds.extend(src.supply_outputs());
    let (links, passages) = src.channels();
    feeds.extend(links);
    let (secondaries, unclear) = src.transformers();
    feeds.extend(secondaries);

    let sources = src.sources(&feeds, &passages);
    let roots: BTreeSet<NetId> = sources
        .iter()
        .flat_map(|s| s.nets.iter().copied())
        .collect();
    let directed = direct(&feeds, &passages, &roots);
    feeds.extend(directed);

    // A winding is the primary when its power does not come from a transformer
    let transformer = |f: &&Feed| src.classes.get(f.part) == PartClass::Transformer;
    let fed: Vec<Feed> = feeds.iter().filter(|f| !transformer(f)).cloned().collect();
    let first_hand = reached(&fed, roots.iter().copied());
    let mut unclear: BTreeSet<NetId> = unclear.difference(&first_hand).copied().collect();
    let live = reached(&feeds, roots);
    let rails = src.power.rails.keys().copied();
    unclear.extend(rails.filter(|net| !live.contains(net)));
    for feed in &mut feeds {
        feed.bias = feed.bias.take().and_then(|b| b.followed(&live));
    }
    let supplies = src.driver_supplies(&feeds, &live);

    PowerStates {
        sources,
        feeds,
        unclear,
        supplies,
        ..PowerStates::default()
    }
}

impl Bias {
    /// The bias rails power is known to reach: no state can tell that another one is off
    fn followed(mut self, live: &BTreeSet<NetId>) -> Option<Bias> {
        self.rails.retain(|net| live.contains(net));
        (!self.rails.is_empty()).then_some(self)
    }
}

/// The nets power reaches from `start`, all switches on
fn reached(feeds: &[Feed], start: impl IntoIterator<Item = NetId>) -> BTreeSet<NetId> {
    let mut out: BTreeSet<NetId> = start.into_iter().collect();
    let mut ahead: BTreeMap<NetId, Vec<NetId>> = BTreeMap::new();
    for feed in feeds {
        ahead.entry(feed.from).or_default().push(feed.to);
    }
    let mut open: Vec<NetId> = out.iter().copied().collect();
    while let Some(net) = open.pop() {
        for next in ahead.get(&net).into_iter().flatten() {
            if out.insert(*next) {
                open.push(*next);
            }
        }
    }
    out
}

/// The feeds through `passages`, away from the nets in `start`: each passage takes power on from the end that has it
/// first
fn direct(feeds: &[Feed], passages: &[Passage], start: &BTreeSet<NetId>) -> Vec<Feed> {
    let mut out: Vec<Feed> = Vec::new();
    let mut left: Vec<&Passage> = passages.iter().collect();
    loop {
        let mut all = feeds.to_vec();
        all.extend(out.iter().cloned());
        let live = reached(&all, start.iter().copied());
        let (ready, rest): (Vec<&Passage>, Vec<&Passage>) = left
            .into_iter()
            .partition(|p| live.contains(&p.a) != live.contains(&p.b));
        if ready.is_empty() {
            let both = rest.iter().filter(|p| live.contains(&p.a));
            out.extend(both.filter_map(|p| p.between_live_nets()));
            return out;
        }
        out.extend(
            ready
                .into_iter()
                .map(|p| p.feed(if live.contains(&p.a) { p.a } else { p.b })),
        );
        left = rest;
    }
}

/// Whether a part is what a board takes its power from: a USB port, a barrel jack, a battery
fn power_input(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Battery
            | PartClass::Connector {
                kind: Some(
                    ConnectorKind::UsbA
                        | ConnectorKind::UsbB
                        | ConnectorKind::UsbMicro
                        | ConnectorKind::UsbC
                        | ConnectorKind::Barrel
                )
            }
    )
}

impl Sources<'_> {
    /// A net that can carry a supply: connected, no ground, no switching node
    fn carries(self, net: NetId) -> bool {
        !self.power.is_ground(net)
            && self.view.board.net(net).kind != NetKind::Unconnected
            && !self.power.switching_nodes.contains(&net)
            && !self
                .tree
                .converters
                .iter()
                .any(|c| c.switch_node == Some(net))
    }

    /// The nets of a part's pins with a use, that can carry a supply
    fn nets_used(self, part: PartId, wanted: fn(PinUse) -> bool) -> BTreeSet<NetId> {
        self.pins
            .of_part(self.view, part, wanted)
            .filter_map(|p| self.view.board.pin(p).net)
            .filter(|n| self.carries(*n))
            .collect()
    }

    fn always(rule: &str) -> Fact<Control> {
        Fact::new(
            Control::Always,
            Provenance::Derived {
                rule: rule.to_owned(),
            },
        )
    }

    /// When a converter runs, as far as its enable decides
    fn runs(self, c: &Converter) -> Fact<Control> {
        if let Some(pin) = c.enable {
            return self.enabled(pin);
        }
        let mut enables = self.pins.of_part(self.view, c.part, PinUse::is_enable);
        match enables.next() {
            Some(_) => self.unknown(format!(
                "which enable of {} is this output's",
                self.view.board.part(c.part).designator
            )),
            None => Self::always("no enable pin"),
        }
    }

    /// The supplies a converter needs beside the input its output current comes from
    fn bias(self, c: &Converter) -> Option<Bias> {
        let input = c.power_input?;
        let others = c.inputs.iter().copied();
        let rails: BTreeSet<NetId> = others
            .filter(|net| *net != input && self.carries(*net))
            .collect();
        (!rails.is_empty()).then_some(Bias {
            rails,
            // The bias of a switching converter is often a second supply it can do without
            is_required: matches!(c.kind, ConverterKind::Linear | ConverterKind::LoadSwitch),
        })
    }

    /// The supplies of the parts whose pins drive the feeds, by the pin. A connector and a switch have none, and a part
    /// with a supply that is not followed back to a source is left out: nothing tells when it is off.
    fn driver_supplies(
        self,
        feeds: &[Feed],
        live: &BTreeSet<NetId>,
    ) -> BTreeMap<PinId, BTreeSet<NetId>> {
        let b = self.view.board;
        let mut of_part: BTreeMap<PartId, BTreeSet<NetId>> = BTreeMap::new();
        for (net, pins) in &self.tree.loads {
            for pin in pins {
                of_part.entry(b.pin(*pin).part).or_default().insert(*net);
            }
        }
        let drivers = feeds.iter().filter_map(|f| match &f.control.value {
            Control::Driven { driver, others, .. } => Some(others.iter().chain([driver])),
            _ => None,
        });
        drivers
            .flatten()
            .filter_map(|pin| {
                let part = b.pin(*pin).part;
                let nets = of_part.get(&part)?;
                let is_known = !self.classes.get(part).is_connector() && nets.is_subset(live);
                is_known.then(|| (*pin, nets.clone()))
            })
            .collect()
    }

    /// The converters from each input that can carry the output current, and between the outputs of a charger with its
    /// battery and system rail. Load switches are passages: some are used from their output to their input.
    fn converters(self) -> Vec<Feed> {
        let mut out = Vec::new();
        let mut charged: BTreeMap<PartId, BTreeSet<NetId>> = BTreeMap::new();
        for c in &self.tree.converters {
            let Some(to) = c.output else { continue };
            if c.kind == ConverterKind::Charger {
                charged.entry(c.part).or_default().insert(to);
            }
            if c.kind == ConverterKind::LoadSwitch {
                continue;
            }
            let control = self.runs(c);
            out.extend(self.inputs(c).into_iter().map(|from| Feed {
                part: c.part,
                from,
                to,
                enable: c.enable,
                bias: self.bias(c),
                control: follows_itself(control.clone(), from),
            }));
        }
        for (part, nets) in charged {
            for from in &nets {
                out.extend(nets.iter().filter(|to| *to != from).map(|to| Feed {
                    part,
                    from: *from,
                    to: *to,
                    enable: None,
                    bias: None,
                    control: Fact::new(
                        Control::Always,
                        Provenance::Assumed {
                            rule: "a charger joins its battery and system rail".to_owned(),
                        },
                    ),
                }));
            }
        }
        out
    }

    /// The input a converter's output current comes from; each of them for a part that takes the higher one
    fn inputs(self, c: &Converter) -> BTreeSet<NetId> {
        match c.power_input {
            Some(input) => BTreeSet::from([input]),
            None => c.inputs.clone(),
        }
    }

    /// The supply outputs of parts that are no converter: a module's 3.3 V pin, an IC's internal regulator
    fn supply_outputs(self) -> Vec<Feed> {
        let mut out = Vec::new();
        for part in self.view.fitted_components() {
            let class = self.classes.get(part);
            if !(class.is_ic() || class == PartClass::Unknown)
                || class == PartClass::AnalogSwitch
                || self.tree.of_part(part).next().is_some()
            {
                continue;
            }
            let supplies = self.nets_used(part, |u| u == PinUse::Supply);
            let made = self.nets_used(part, |u| {
                matches!(u, PinUse::PowerOutput | PinUse::InternalSupply)
            });
            let control = if supplies.len() == 1 {
                Self::always("made inside the part from its only supply")
            } else {
                self.unknown(format!(
                    "which supply of {} makes it",
                    self.view.board.part(part).designator
                ))
            };
            for to in made.difference(&supplies) {
                out.extend(supplies.iter().map(|from| Feed {
                    part,
                    from: *from,
                    to: *to,
                    enable: None,
                    bias: None,
                    control: control.clone(),
                }));
            }
        }
        out
    }

    /// The links and diodes as feeds, and what can pass power either way
    fn channels(self) -> (Vec<Feed>, Vec<Passage>) {
        let mut links = Vec::new();
        let mut passages: Vec<Passage> = self.load_switches();
        for edge in &self.conduction.edges {
            if !self.carries(edge.a) || !self.carries(edge.b) {
                continue;
            }
            let class = self.classes.get(edge.part);
            let rails = self.power.is_rail(edge.a) && self.power.is_rail(edge.b);
            let name = &self.view.board.part(edge.part).designator;
            let passage = |enable, control, way| Passage {
                part: edge.part,
                a: edge.a,
                b: edge.b,
                enable,
                bias: None,
                control,
                way,
            };
            let link = |from, to| Feed {
                part: edge.part,
                from,
                to,
                enable: None,
                bias: None,
                control: Self::always("no switch on the way"),
            };
            match edge.element {
                Element::Resistor(Some(ohms)) if ohms > MAX_FEED_OHMS => {}
                Element::Resistor(None) if rails => {
                    let control = self.unknown(format!("{name} has no value that reads"));
                    passages.push(passage(None, control, Way::Open));
                }
                Element::Resistor(Some(_))
                | Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse => {
                    links.push(link(edge.a, edge.b));
                    links.push(link(edge.b, edge.a));
                }
                Element::Diode
                    if matches!(
                        class,
                        PartClass::Diode {
                            kind: None | Some(DiodeKind::Rectifier | DiodeKind::Schottky)
                        }
                    ) =>
                {
                    links.push(link(edge.a, edge.b));
                }
                Element::Transistor { control } => {
                    let pin = self.control_pin(edge.part, control);
                    let body = self.conduction.edges_at(edge.a).find(|e| {
                        e.part == edge.part
                            && e.element == Element::BodyDiode
                            && e.far(edge.a) == edge.b
                    });
                    let way = body.map_or(Way::Open, |e| Way::Body(e.a));
                    passages.push(passage(pin, self.conducts(edge.part, pin), way));
                }
                Element::Switch if class.is_switch() => {
                    let driver = edge.pins.0;
                    let control = Fact::new(
                        Control::Driven {
                            driver,
                            high: true,
                            others: BTreeSet::new(),
                            idle: None,
                        },
                        Provenance::Derived {
                            rule: format!("the switch {name}"),
                        },
                    );
                    passages.push(passage(None, control, Way::Open));
                }
                // An open jumper, or one channel of an analog switch that selects a supply
                Element::Switch | Element::PassGate if rails => {
                    let control = self.unknown(format!("which supply {name} selects"));
                    passages.push(passage(None, control, Way::Open));
                }
                _ => {}
            }
        }
        (links, passages)
    }

    fn load_switches(self) -> Vec<Passage> {
        let mut out = Vec::new();
        for c in &self.tree.converters {
            let Some(to) = c.output.filter(|_| c.kind == ConverterKind::LoadSwitch) else {
                continue;
            };
            let control = self.runs(c);
            out.extend(self.inputs(c).into_iter().map(|from| Passage {
                part: c.part,
                a: from,
                b: to,
                enable: c.enable,
                bias: self.bias(c),
                control: follows_itself(control.clone(), from),
                way: Way::Pins,
            }));
        }
        out
    }

    /// The gate or base of a transistor on a net
    fn control_pin(self, part: PartId, net: Option<NetId>) -> Option<PinId> {
        self.pins
            .of_part(self.view, part, |u| {
                matches!(u, PinUse::Gate | PinUse::Base)
            })
            .find(|p| net.is_some() && self.view.board.pin(*p).net == net)
    }

    /// The windings of a transformer that one converter switches, fed from the converter's input. The windings of any
    /// other transformer come back as nets whose supply is not known.
    fn transformers(self) -> (Vec<Feed>, BTreeSet<NetId>) {
        let b = self.view.board;
        let mut feeds = Vec::new();
        let mut unclear = BTreeSet::new();
        for part in self.view.fitted_components() {
            if self.classes.get(part) != PartClass::Transformer {
                continue;
            }
            let windings = part_nets(b, part);
            let mut switchers = self
                .tree
                .converters
                .iter()
                .filter(|c| c.output.is_none())
                .filter(|c| {
                    self.pins
                        .of_part(self.view, c.part, |u| u == PinUse::SwitchNode)
                        .filter_map(|p| b.pin(p).net)
                        .any(|n| windings.contains(&n))
                });
            let switcher = switchers.next().filter(|_| switchers.next().is_none());
            let primary = switcher.map(|c| part_nets(b, c.part)).unwrap_or_default();
            for to in windings.difference(&primary).filter(|n| self.carries(**n)) {
                let Some(c) = switcher else {
                    unclear.insert(*to);
                    continue;
                };
                let control = self.runs(c);
                feeds.extend(self.inputs(c).into_iter().map(|from| Feed {
                    part,
                    from,
                    to: *to,
                    enable: c.enable,
                    bias: self.bias(c),
                    control: follows_itself(control.clone(), from),
                }));
            }
        }
        (feeds, unclear)
    }

    /// The connectors and batteries that bring power in. A rail that a converter on the board makes is handed out at a
    /// connector, as is one that a USB port, barrel jack or battery feeds at a pin header.
    fn sources(self, feeds: &[Feed], passages: &[Passage]) -> Vec<PowerSource> {
        let mut ports: BTreeMap<PartId, (SourceKind, BTreeSet<NetId>)> = BTreeMap::new();
        for (net, pins) in &self.feeds.sources {
            for source in pins {
                let outlet = matches!(
                    self.classes.get(source.part),
                    PartClass::Connector {
                        kind: Some(ConnectorKind::Card | ConnectorKind::Rj45)
                    }
                );
                let port = matches!(source.kind, SourceKind::Connector | SourceKind::Battery);
                // The net of a battery's terminal carries its supply, also when no name calls it a rail
                let terminal = source.kind == SourceKind::Battery
                    && self.carries(*net)
                    && !negative_terminal(&self.view.board.pin(source.pin).name);
                if port && !outlet && (terminal || self.power.is_rail(*net)) {
                    let (_, nets) = ports
                        .entry(source.part)
                        .or_insert((source.kind, BTreeSet::new()));
                    nets.insert(*net);
                }
            }
        }
        let outputs = |switches: bool| {
            self.tree
                .converters
                .iter()
                .filter(move |c| (c.kind == ConverterKind::LoadSwitch) == switches)
                .filter_map(|c| c.output)
        };
        let links: Vec<Feed> = feeds
            .iter()
            .filter(|f| self.tree.of_part(f.part).next().is_none())
            .cloned()
            .collect();
        let switched = reached(&links, outputs(true));
        let mut made = reached(feeds, outputs(false));
        made.extend(&switched);
        // A battery brings power in at the rail its charger feeds
        let wires: Vec<Feed> = links
            .iter()
            .filter(|f| links.iter().any(|g| (g.from, g.to) == (f.to, f.from)))
            .cloned()
            .collect();
        let battery = reached(&wires, self.battery_rails());

        let mut out: BTreeMap<PartId, PowerSource> = BTreeMap::new();
        let mut take = |inputs: bool, handed_out: &BTreeSet<NetId>| {
            for (part, (kind, nets)) in &ports {
                if power_input(self.classes.get(*part)) != inputs {
                    continue;
                }
                let brings = |net: &NetId| {
                    *kind == SourceKind::Battery
                        || battery.contains(net)
                        || !handed_out.contains(net)
                };
                let nets: BTreeSet<NetId> = nets.iter().copied().filter(brings).collect();
                if !nets.is_empty() {
                    let source = PowerSource {
                        part: *part,
                        kind: *kind,
                        nets,
                    };
                    out.insert(*part, source);
                }
            }
            out.values()
                .flat_map(|s| s.nets.iter().copied())
                .collect::<BTreeSet<NetId>>()
        };
        let mut start = take(true, &made);
        start.extend(outputs(false));
        start.extend(self.module_outputs());
        let mut all = feeds.to_vec();
        all.extend(direct(feeds, passages, &start));
        let mut handed_out = reached(&all, start);
        handed_out.extend(&switched);
        take(false, &handed_out);
        out.into_values().collect()
    }

    /// The outputs of chargers that are the battery's: by name, or the only one
    fn battery_rails(self) -> Vec<NetId> {
        let chargers = || {
            let converters = self.tree.converters.iter();
            converters.filter(|c| c.kind == ConverterKind::Charger)
        };
        chargers()
            .filter_map(|c| {
                let net = c.output?;
                let named = self
                    .power
                    .rails
                    .get(&net)
                    .is_some_and(|r| r.kind == RailKind::Battery);
                let only = chargers().filter(|o| o.part == c.part).count() == 1;
                (named || only).then_some(net)
            })
            .collect()
    }

    /// The nets that parts other than converters give power to
    fn module_outputs(self) -> Vec<NetId> {
        let sources = self.feeds.sources.iter();
        sources
            .filter(|(_, pins)| {
                pins.iter()
                    .any(|s| matches!(s.kind, SourceKind::PowerOut | SourceKind::Regulator))
            })
            .map(|(net, _)| *net)
            .collect()
    }
}

/// An enable tied to the rail its own part runs from switches nothing
fn follows_itself(control: Fact<Control>, from: NetId) -> Fact<Control> {
    let itself = matches!(&control.value, Control::Rails { rails, inverted: false }
        if rails.len() == 1 && rails.contains(&from));
    if itself {
        control.map(|_| Control::Always)
    } else {
        control
    }
}
