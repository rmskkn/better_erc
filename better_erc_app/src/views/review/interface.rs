//! The interfaces that a net or part is on: the I2C buses and what the recogniser found, in one form.

use better_erc::analysis::buses::{Interface, MemberRole, Termination};
use better_erc::analysis::i2c::{I2cBus, Node};
use better_erc::model::{BoardId, NetId, PartId, Subject};
use better_erc::workspace::query::Named;
use better_erc::workspace::{Circuit, ItemRef, ProjectName, Selection, Snapshot};
use std::collections::BTreeMap;

/// An interface that a net or part is on, for a row
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnInterface {
    /// `I2C`, `SPI`
    pub kind: &'static str,
    /// What the interface is called; `None` when its nets have no name in common
    pub name: Option<String>,
    /// What the net carries (`SDA`), or what the part does on it (`controller`)
    pub role: String,
}

impl OnInterface {
    /// `I2C SDA`
    pub(super) fn words(&self) -> String {
        format!("{} {}", self.kind, self.role)
    }
}

/// An interface with its lines and parts, for the open item
#[derive(Clone, Debug, PartialEq)]
pub(super) struct InterfaceDetail {
    pub(super) kind: &'static str,
    pub(super) name: Option<String>,
    /// Each line's signal and net
    pub(super) lines: Vec<(String, OnBoards)>,
    /// The parts on it with what each does there
    pub(super) members: Vec<(Named, &'static str)>,
    /// Its pull-ups or termination; `None` for a kind that has none
    pub(super) ends: Option<EndsDetail>,
}

/// A net by its name, with its item on every board
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OnBoards {
    pub(super) named: Named,
    pub(super) members: Vec<ItemRef>,
}

/// How the lines of an interface end
#[derive(Clone, Debug, PartialEq)]
pub(super) struct EndsDetail {
    pub(super) words: String,
    pub(super) parts: Vec<Named>,
    pub(super) is_missing: bool,
}

/// An interface in the ids of its circuit
struct Found {
    kind: &'static str,
    name: Option<String>,
    lines: Vec<(String, NetId)>,
    members: Vec<(PartId, &'static str)>,
    ends: Option<Ends>,
}

struct Ends {
    words: String,
    parts: Vec<PartId>,
    is_missing: bool,
}

/// Every interface of a circuit
fn found(circuit: &Circuit) -> Vec<Found> {
    let i2c = circuit.analyses.i2c.buses.iter();
    let others = circuit.analyses.interfaces.interfaces.iter();
    i2c.map(|bus| of_i2c(circuit, bus))
        .chain(others.map(of_interface))
        .collect()
}

fn of_i2c(circuit: &Circuit, bus: &I2cBus) -> Found {
    let mut members = Vec::new();
    for node in &bus.nodes {
        match *node {
            Node::Device(part) => members.push((part, "device or controller")),
            Node::Connector(part) => members.push((part, "connector")),
            Node::TestPoint(part) => members.push((part, "test point")),
            Node::Translator { part, .. } => members.push((part, "translator")),
            Node::DiscreteTranslator {
                scl_fet, sda_fet, ..
            } => members.extend(both(scl_fet, sda_fet).map(|p| (p, "translator"))),
            Node::Tie {
                scl_tie, sda_tie, ..
            } => members.extend(both(scl_tie, sda_tie).map(|p| (p, "in series"))),
            Node::Unknown(part) => members.push((part, "role not known")),
        }
    }
    let ends = match &bus.pull_up {
        Some(pull_up) => {
            let rail = &circuit.on().net(pull_up.rail).name;
            Ends {
                words: format!("Pulled up to {rail} by"),
                parts: both(pull_up.scl, pull_up.sda)
                    .chain(bus.redundant_pull_ups.iter().copied())
                    .collect(),
                is_missing: false,
            }
        }
        None => Ends {
            words: "No pair of pull-ups found".to_owned(),
            parts: Vec::new(),
            is_missing: true,
        },
    };
    Found {
        kind: "I2C",
        name: Some(bus.name.clone()),
        lines: vec![("SCL".to_owned(), bus.scl), ("SDA".to_owned(), bus.sda)],
        members,
        ends: Some(ends),
    }
}

/// Two parts, or the one that serves both lines
fn both(scl: PartId, sda: PartId) -> impl Iterator<Item = PartId> {
    std::iter::once(scl).chain((sda != scl).then_some(sda))
}

fn of_interface(of: &Interface) -> Found {
    let lines = of.lines.iter().map(|l| (l.signal.clone(), l.net));
    let members = of.members.iter().map(|m| (m.part, role(m.role)));
    Found {
        kind: of.kind.name(),
        name: of.name.clone(),
        lines: lines.collect(),
        members: members.collect(),
        ends: ends(&of.termination),
    }
}

fn role(role: MemberRole) -> &'static str {
    match role {
        MemberRole::Controller => "controller",
        MemberRole::Device => "device",
        MemberRole::Transceiver => "transceiver",
        MemberRole::Connector => "connector",
        MemberRole::TestPoint => "test point",
        MemberRole::Unknown => "role not known",
    }
}

fn ends(termination: &Termination) -> Option<Ends> {
    let without_parts = |words: String, is_missing: bool| Ends {
        words,
        parts: Vec::new(),
        is_missing,
    };
    match termination {
        Termination::NotNeeded => None,
        Termination::Fitted(all) => {
            let ohms = all.iter().map(|t| match t.ohms {
                Some(ohms) => format!("{ohms:.0} Ω"),
                None => "a value that does not read".to_owned(),
            });
            let ohms: Vec<String> = ohms.collect();
            Some(Ends {
                words: format!("Terminated with {} by", ohms.join(" and ")),
                parts: all.iter().flat_map(|t| t.parts.iter().copied()).collect(),
                is_missing: false,
            })
        }
        Termination::Missing => Some(without_parts(
            "No termination on this board".to_owned(),
            true,
        )),
        Termination::Unknown(why) => Some(without_parts(
            format!("Whether it is terminated is not known: {why}"),
            false,
        )),
    }
}

/// The circuit an item is in, and the item there
fn place<'a>(snapshot: &'a Snapshot, item: &ItemRef) -> Option<(&'a Circuit, Subject)> {
    let subject = snapshot.resolve(item)?;
    let circuit = snapshot.circuit(subject.board())?;
    let there = match subject {
        Subject::Net(board, net) => Subject::Net(circuit.board, circuit.net(board, net)?),
        Subject::Part(board, part) => Subject::Part(circuit.board, circuit.part(board, part)?),
        _ => return None,
    };
    Some((circuit, there))
}

/// The interfaces of every net and part of a selection
pub(super) struct Marks(BTreeMap<ProjectName, BTreeMap<Subject, Vec<OnInterface>>>);

impl Marks {
    pub(super) fn of(on: &Selection) -> Marks {
        let mut projects = BTreeMap::new();
        for selected in &on.projects {
            let mut marks: BTreeMap<Subject, Vec<OnInterface>> = BTreeMap::new();
            for circuit in &selected.snapshot.circuits {
                for found in found(circuit) {
                    found.mark(circuit.board, &mut marks);
                }
            }
            projects.insert(selected.snapshot.project.clone(), marks);
        }
        Marks(projects)
    }

    /// The interfaces that `item` of `snapshot` is on
    pub(super) fn on(&self, snapshot: &Snapshot, item: &ItemRef) -> Vec<OnInterface> {
        let there = place(snapshot, item).map(|(_, subject)| subject);
        let marks = there.and_then(|s| self.0.get(&snapshot.project)?.get(&s));
        marks.cloned().unwrap_or_default()
    }
}

impl Found {
    fn mark(&self, board: BoardId, marks: &mut BTreeMap<Subject, Vec<OnInterface>>) {
        let nets = self.lines.iter();
        let nets = nets.map(|(signal, net)| (Subject::Net(board, *net), signal.as_str()));
        let parts = self.members.iter();
        let parts = parts.map(|(part, role)| (Subject::Part(board, *part), *role));
        for (subject, role) in nets.chain(parts) {
            marks.entry(subject).or_default().push(OnInterface {
                kind: self.kind,
                name: self.name.clone(),
                role: role.to_owned(),
            });
        }
    }

    /// Whether the net or part is on it
    fn has(&self, subject: Subject) -> bool {
        match subject {
            Subject::Net(_, net) => self.lines.iter().any(|(_, n)| *n == net),
            Subject::Part(_, part) => self.members.iter().any(|(p, _)| *p == part),
            _ => false,
        }
    }
}

/// The interfaces that `item` is on, with their lines and parts
pub(super) fn details(snapshot: &Snapshot, item: &ItemRef) -> Vec<InterfaceDetail> {
    let Some((circuit, subject)) = place(snapshot, item) else {
        return Vec::new();
    };
    let on = found(circuit).into_iter().filter(|f| f.has(subject));
    let named = Names { snapshot, circuit };
    on.map(|f| named.detail(f)).collect()
}

/// Names what is in a circuit
struct Names<'a> {
    snapshot: &'a Snapshot,
    circuit: &'a Circuit,
}

impl Names<'_> {
    fn detail(&self, found: Found) -> InterfaceDetail {
        let lines = found.lines.into_iter();
        let members = found.members.into_iter();
        InterfaceDetail {
            kind: found.kind,
            name: found.name,
            lines: lines
                .filter_map(|(signal, net)| Some((signal, self.net(net)?)))
                .collect(),
            members: members
                .filter_map(|(part, role)| Some((self.part(part)?, role)))
                .collect(),
            ends: found.ends.map(|ends| EndsDetail {
                words: ends.words,
                parts: ends.parts.iter().filter_map(|p| self.part(*p)).collect(),
                is_missing: ends.is_missing,
            }),
        }
    }

    fn net(&self, id: NetId) -> Option<OnBoards> {
        let members = self.circuit.members(id).iter();
        let members: Vec<ItemRef> = members
            .filter_map(|(board, net)| self.snapshot.item(Subject::Net(*board, *net)))
            .collect();
        Some(OnBoards {
            named: Named {
                item: members.first()?.clone(),
                name: self.circuit.on().net(id).name.clone(),
            },
            members,
        })
    }

    fn part(&self, id: PartId) -> Option<Named> {
        let origin = self.circuit.origin(Subject::Part(self.circuit.board, id));
        Some(Named {
            item: self.snapshot.item(origin)?,
            name: self.circuit.on().part(id).designator.clone(),
        })
    }
}
