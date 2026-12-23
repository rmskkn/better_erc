//! What the inspector shows: the details of one item, or a line for each of several.

use super::source::Source;
use crate::session::Query;
use better_erc::analysis::power_tree::{Span, VoltageBy};
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::model::{NetId, Subject};
use better_erc::parts::mpn::mpn_entries;
use better_erc::workspace::query::{FindingRow, Named, NetDetail, PartDetail, PartPin, Selected};
use better_erc::workspace::{Circuit, FindingFilter, GroupBy, Item, ItemRef, Selection, Snapshot};
use std::collections::BTreeMap;

/// The details of the selected items
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct DetailQuery(pub Vec<ItemRef>);

#[derive(Debug)]
pub(super) enum Details {
    One(Box<Detail>),
    /// More than one item: which they are, to pick one
    Several(Vec<Brief>),
}

/// A selected item in a line
#[derive(Debug)]
pub(super) struct Brief {
    pub named: Named,
    /// A net's members on every board, else empty
    pub members: Vec<ItemRef>,
    pub kind: &'static str,
    /// Its class and value
    pub about: String,
}

#[derive(Debug)]
pub(super) struct Detail {
    pub what: What,
    /// The findings about it; why they are not known when the checks could not run
    pub findings: Result<Vec<FindingRow>, String>,
}

#[derive(Debug)]
pub(super) enum What {
    Net(NetDetail, NetMore),
    Part(Box<PartDetail>, PartMore),
    Pin(Box<PartPin>, Named, Option<Statement>),
    Board(BoardFacts),
    /// An item without details of its own, by its name
    Other(String),
    /// The design has it no more
    Gone(String),
}

/// A voltage that something states for a net
#[derive(Clone, Debug)]
pub(super) struct Statement {
    pub span: Span,
    /// What states it (`the net's name`, `the output of`)
    pub by: &'static str,
    /// The part or rail that `by` is about
    pub item: Option<Named>,
    pub source: Source,
    /// The one berc goes by
    pub is_used: bool,
}

/// What the nets query does not tell of a net
#[derive(Debug)]
pub(super) struct NetMore {
    /// Every voltage stated for it, the one berc goes by first
    pub stated: Vec<Statement>,
    /// What the project file says; why it cannot say anything about this net
    pub in_file: Result<InFile, String>,
}

/// A net in the project file
#[derive(Debug)]
pub(super) struct InFile {
    /// The name the file has it under
    pub net: String,
    /// `None`: the file states none
    pub voltage: Option<NetVoltage>,
}

/// What the parts query does not tell of a part
#[derive(Debug, Default)]
pub(super) struct PartMore {
    pub class_from: Option<Source>,
    pub order_codes: Vec<OrderCode>,
    pub fields: Vec<FieldFact>,
    /// The statement berc goes by for the net of each pin that has one
    pub volts: BTreeMap<ItemRef, Statement>,
}

#[derive(Debug)]
pub(super) struct OrderCode {
    pub code: String,
    pub maker: Option<String>,
    pub source: Option<Source>,
}

#[derive(Debug)]
pub(super) struct FieldFact {
    pub name: String,
    pub value: String,
    pub source: Source,
}

#[derive(Debug)]
pub(super) struct BoardFacts {
    pub name: String,
    pub project: String,
    /// Not the project's own, but one linked to it
    pub is_linked: bool,
    pub tool: String,
    pub version: Option<String>,
    pub files: Vec<String>,
    pub revision: Option<String>,
    pub sheets: usize,
    pub parts: usize,
    pub nets: usize,
}

impl Query for DetailQuery {
    type Answer = Details;

    fn run(&self, on: &Selection) -> Details {
        let mut briefs: Vec<Brief> = Vec::new();
        for item in &self.0 {
            // A net is selected with its members on every board, and counts once
            if !briefs.iter().any(|b| b.members.contains(item)) {
                briefs.push(brief(on, item));
            }
        }
        match briefs.as_slice() {
            [one] => Details::One(Box::new(Detail {
                what: what(on, &one.named.item),
                findings: findings(on, &one.named.item),
            })),
            _ => Details::Several(briefs),
        }
    }
}

fn brief(on: &Selection, item: &ItemRef) -> Brief {
    let words = |texts: [Option<&String>; 2]| {
        let texts: Vec<&str> = texts.into_iter().flatten().map(String::as_str).collect();
        texts.join(" ")
    };
    let plain = |kind, about: String| Brief {
        named: Named {
            item: item.clone(),
            name: item_name(&item.item, &item.board.name),
        },
        members: Vec::new(),
        kind,
        about,
    };
    match what(on, item) {
        What::Net(net, _) => Brief {
            named: net.row.net,
            members: net.row.members,
            kind: "net",
            about: match net.row.pins {
                1 => "1 pin".to_owned(),
                pins => format!("{pins} pins"),
            },
        },
        What::Part(part, _) => Brief {
            about: words([part.row.class.as_ref(), part.row.value.as_ref()]),
            named: part.row.part,
            ..plain("part", String::new())
        },
        What::Pin(pin, part, _) => Brief {
            named: Named {
                item: item.clone(),
                name: format!("{}.{}", part.name, pin.number),
            },
            about: words([pin.name.as_ref(), None]),
            ..plain("pin", String::new())
        },
        What::Board(board) => plain("board", format!("{} parts", board.parts)),
        What::Other(_) => plain("item", String::new()),
        What::Gone(_) => plain("item", "no longer in the design".to_owned()),
    }
}

/// The name of an item without the design it is in
fn item_name(item: &Item, board: &str) -> String {
    match item {
        Item::Board => board.to_owned(),
        Item::Part(part) => part.name.clone(),
        Item::Pin { part, pin } => format!("{}.{}", part.name, pin.name),
        Item::Net(net) => net.name.clone(),
        Item::Sheet(sheet) => sheet.name.clone(),
        Item::Label { label, .. } => label.name.clone(),
        Item::Pad { footprint, pad } => format!("{footprint}.{}", pad.name),
    }
}

fn what(on: &Selection, item: &ItemRef) -> What {
    let gone = || What::Gone(item_name(&item.item, &item.board.name));
    let found = on
        .projects
        .iter()
        .find_map(|s| Some((s, s.snapshot.resolve(item)?)));
    let Some((selected, subject)) = found else {
        return gone();
    };
    let circuit = selected.snapshot.circuit(subject.board());
    let place = circuit.map(|circuit| Place { selected, circuit });
    let details = match subject {
        Subject::Net(board, net) => on.net(item).map(|detail| {
            let known = place.and_then(|p| Some(p.statements(p.circuit.net(board, net)?)));
            let more = NetMore {
                stated: known.unwrap_or_default(),
                in_file: in_file(&selected.snapshot, &detail),
            };
            What::Net(detail, more)
        }),
        Subject::Part(..) => on.part(item).map(|detail| {
            let more = place.and_then(|p| p.part_more(subject));
            What::Part(Box::new(detail), more.unwrap_or_default())
        }),
        Subject::Pin(board, pin) => on.part(item).and_then(|detail| {
            let own = detail.pins.into_iter().find(|p| p.item == *item)?;
            let net = selected.snapshot.design.board(board).pin(pin).net;
            let volts = net
                .zip(place)
                .and_then(|(n, p)| p.used(p.circuit.net(board, n)?));
            Some(What::Pin(Box::new(own), detail.row.part, volts))
        }),
        Subject::Board(_) => Some(What::Board(board_facts(selected, subject))),
        _ => Some(What::Other(item_name(&item.item, &item.board.name))),
    };
    details.unwrap_or_else(gone)
}

/// The project file knows a net that runs over linked boards by its name on the first of them
fn in_file(snapshot: &Snapshot, net: &NetDetail) -> Result<InFile, String> {
    let first = net.row.members.first().unwrap_or(&net.row.net.item);
    let Item::Net(name) = &first.item else {
        return Err("The net has no name".to_owned());
    };
    let is_own = snapshot.board_of(first).is_some_and(|b| snapshot.is_own(b));
    if !is_own {
        let board = &first.board.name;
        return Err(format!(
            "The net is on {board}, a linked board: its own project file states the voltage"
        ));
    }
    let file = snapshot.project_file.as_ref();
    let facts = file.and_then(|f| f.config.nets.get(&name.name));
    Ok(InFile {
        net: name.name.clone(),
        voltage: facts.and_then(|f| f.voltage),
    })
}

fn findings(on: &Selection, item: &ItemRef) -> Result<Vec<FindingRow>, String> {
    let not_checked = on.not_checked();
    if let Some((_, error)) = not_checked.iter().find(|(p, _)| *p == item.project) {
        return Err(error.to_string());
    }
    let filter = FindingFilter {
        item: Some(item.clone()),
        ..FindingFilter::default()
    };
    let groups = on.findings(&filter, GroupBy::Severity);
    Ok(groups.into_iter().flat_map(|g| g.findings).collect())
}

fn board_facts(selected: &Selected, subject: Subject) -> BoardFacts {
    let snapshot = &selected.snapshot;
    let id = subject.board();
    let board = snapshot.design.board(id);
    BoardFacts {
        name: board.name.clone(),
        project: snapshot.project.to_string(),
        is_linked: id.index() >= snapshot.own_boards,
        tool: board.source.tool.clone(),
        version: board.source.version.clone(),
        files: board.source.files.clone(),
        revision: board.sheets.first().and_then(|s| s.rev.clone()),
        sheets: board.sheets.len(),
        parts: board.view(None).components().count(),
        nets: board.nets.len(),
    }
}

/// A circuit of a selected project
#[derive(Clone, Copy)]
struct Place<'s> {
    selected: &'s Selected,
    circuit: &'s Circuit,
}

impl Place<'_> {
    fn item(&self, subject: Subject) -> Option<ItemRef> {
        self.selected.snapshot.item(self.circuit.origin(subject))
    }

    /// Every voltage stated for a net of the circuit, the one berc goes by first
    fn statements(&self, net: NetId) -> Vec<Statement> {
        let Some(facts) = self.circuit.analyses.power_tree.voltages.get(&net) else {
            return Vec::new();
        };
        let used = facts.resolve();
        let mut out: Vec<Statement> = facts
            .iter()
            .map(|fact| {
                let (span, by) = fact.value;
                let (by, item) = self.by(by);
                Statement {
                    span,
                    by,
                    item,
                    source: Source::of(fact),
                    is_used: used.is_some_and(|u| std::ptr::eq(u, fact)),
                }
            })
            .collect();
        out.sort_by_key(|s| !s.is_used);
        out
    }

    fn used(&self, net: NetId) -> Option<Statement> {
        self.statements(net).into_iter().find(|s| s.is_used)
    }

    fn by(&self, by: VoltageBy) -> (&'static str, Option<Named>) {
        let board = self.circuit.on();
        let part = |id| {
            let item = self.item(Subject::Part(self.circuit.board, id))?;
            let name = board.part(id).designator.clone();
            Some(Named { item, name })
        };
        match by {
            VoltageBy::Project => ("the project file", None),
            VoltageBy::Name => ("the net's name", None),
            VoltageBy::FixedOutput(id) => ("the output of", part(id)),
            VoltageBy::Divider(id) => ("the feedback divider of", part(id)),
            VoltageBy::Passed(net) => {
                let item = self.item(Subject::Net(self.circuit.board, net));
                let name = board.net(net).name.clone();
                ("the rail", item.map(|item| Named { item, name }))
            }
        }
    }

    fn part_more(&self, subject: Subject) -> Option<PartMore> {
        let Subject::Part(on, own) = subject else {
            return None;
        };
        let id = self.circuit.part(on, own)?;
        let view = self.circuit.view();
        let board = self.circuit.on();
        let source = |field: &str| view.field_fact(id, field).map(Source::of);
        let codes = mpn_entries(view, id).into_iter().map(|entry| OrderCode {
            code: entry.mpn.to_owned(),
            maker: entry.maker.map(|(_, name)| name.to_owned()),
            source: source(entry.field),
        });
        let fields = board.part(id).fields.iter().filter_map(|field| {
            let fact = view.field_fact(id, &field.name)?;
            Some(FieldFact {
                name: field.name.clone(),
                value: fact.value.clone(),
                source: Source::of(fact),
            })
        });
        let volts = board.part(id).pins.iter().filter_map(|pin| {
            let item = self.item(Subject::Pin(self.circuit.board, *pin))?;
            Some((item, self.used(board.pin(*pin).net?)?))
        });
        Some(PartMore {
            class_from: Some(Source::of(self.circuit.analyses.classes.fact(id))),
            order_codes: codes.collect(),
            fields: fields.collect(),
            volts: volts.collect(),
        })
    }
}
