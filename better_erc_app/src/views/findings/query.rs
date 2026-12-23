//! What the view asks: every finding of the scope, waived or not. Which of them show, and in which groups, is the
//! view's own matter ([`super::order`]), so a letter typed in the filter asks nothing again.

use better_erc::checks::project::today;
use better_erc::checks::project_file::edit::Edit;
use better_erc::checks::project_file::waiver::{self, Accepted, FindingWaiver, WaiverStatus};
use better_erc::model::Subject;
use better_erc::workspace::query::Selected;
use better_erc::workspace::query::{FindingFilter, FindingRow, GroupBy, Named, Waived, arrange};
use better_erc::workspace::{ItemRef, ProjectName, Selection, Snapshot};
use better_erc::{BaselineState, Confidence, Finding, Severity, SubjectRef};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use crate::draw::source;
use crate::session::Query;

/// Asks for the findings and for what was checked
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FindingsQuery;

/// The findings of a scope
#[derive(Clone, Debug, Default)]
pub struct Findings {
    /// Worst first
    pub rows: Vec<Row>,
    pub not_checked: Vec<NotChecked>,
    pub checked: Vec<Checked>,
}

impl Findings {
    /// How many there are, without the consequences that stand under their cause
    pub fn count(&self) -> usize {
        self.rows.iter().filter(|r| r.cause.is_none()).count()
    }

    /// Joins each consequence to its cause, where the scope has both
    fn join(&mut self) {
        let found: Vec<&FindingRow> = self.rows.iter().map(|r| &r.found).collect();
        let blocks = arrange(&found);
        for member in blocks.into_iter().flat_map(|b| b.members) {
            for at in &member.consequences {
                self.rows[*at].cause = Some(member.row);
            }
            self.rows[member.row].leads_to = member.consequences;
        }
    }
}

/// A project whose checks could not run
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotChecked {
    pub project: ProjectName,
    pub reason: String,
}

/// How much of the catalogue a project was checked with
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub project: ProjectName,
    pub ran: usize,
    /// Checks that lack data on this design
    pub not_run: usize,
}

/// A finding and what it rests on
#[derive(Clone, Debug)]
pub struct Row {
    pub found: FindingRow,
    /// Which load of the project it is of
    pub generation: u64,
    /// The place in [`Findings::rows`] of the finding that names its cause
    pub cause: Option<usize>,
    /// The places of its consequences
    pub leads_to: Vec<usize>,
    /// What it is about, a net with its members on every board
    pub subjects: Vec<Item>,
    pub related: Vec<Item>,
    /// Every item of `subjects`: what a click on the finding selects
    pub members: Vec<ItemRef>,
    /// The sheets its subjects are on; a net's only when it names nothing else
    pub sheets: Vec<ItemRef>,
    pub facts: Vec<Figure>,
    /// Checks whose findings this one stands for too
    pub also: Vec<String>,
    pub variant: Option<String>,
    /// `power.kicad_sch:120, symbol R1`
    pub places: Vec<String>,
    pub waiver: Option<Waiver>,
    /// A waiver of it by the user git names, without a reason: what the form starts from. `who` is empty when git
    /// names nobody.
    pub to_accept: waiver::Waiver,
    /// Takes its waiver out of the project file; `None` without one
    pub take_back: Option<Edit>,
    /// Takes its waiver out when a new one replaces it: it is out of date, and no other finding rests on it
    pub outdated: Option<Edit>,
}

/// An item a finding names
#[derive(Clone, Debug)]
pub struct Item {
    /// `net`, `part`, …
    pub kind: String,
    pub named: Named,
    pub members: Vec<ItemRef>,
}

/// A figure the verdict rests on
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Figure {
    pub name: String,
    pub value: String,
    /// Where it comes from, in words
    pub source: String,
    /// It was assumed, or read from how a drawing looks
    pub is_estimate: bool,
}

/// The project file's waiver of a finding
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiver {
    pub state: WaiverState,
    pub who: String,
    pub date: String,
    pub reason: String,
    pub expires: Option<String>,
}

/// What a waiver does to its finding
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaiverState {
    Applied,
    /// What the check judged has changed since
    Stale,
    Expired,
}

/// Tells a finding from the others, also after a reload
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    project: ProjectName,
    board: String,
    fingerprint: String,
    power_state: Option<String>,
}

impl Key {
    fn of(found: &FindingRow) -> Key {
        Key {
            project: found.project.clone(),
            board: found.board.clone(),
            fingerprint: found.fingerprint.clone(),
            power_state: found.power_state.clone(),
        }
    }
}

/// A finding of a report, with what else its row needs
struct Source<'s> {
    selected: &'s Selected,
    finding: &'s Finding,
    /// Whom git names in the project's directory; empty for nobody
    user: Arc<str>,
}

impl Row {
    /// What the view remembers the open finding by
    pub fn key(&self) -> Key {
        Key::of(&self.found)
    }

    /// Words that set it apart from a plain finding, each with what it means
    pub fn marks(&self) -> Vec<(&'static str, &'static str)> {
        let confidence = match self.found.confidence {
            Confidence::Certain => None,
            Confidence::Estimate => Some((
                "estimate",
                "It rests on an assumed figure: the open finding says which",
            )),
            Confidence::Candidate => Some((
                "to judge",
                "Not a rule: the check lists what a person should look at",
            )),
        };
        let waiver = self.waiver.as_ref().map(|w| match w.state {
            WaiverState::Applied => ("waived", "Accepted in the project file"),
            WaiverState::Stale => (
                "waiver out of date",
                "Its waiver no longer applies: what the check judged has changed",
            ),
            WaiverState::Expired => ("waiver expired", "Its waiver is past its last day"),
        });
        let baseline = (self.found.baseline == Some(BaselineState::New))
            .then_some(("new", "Not in the baseline report"));
        let raised = self.found.own_severity.map(|own| {
            let word = match own {
                Severity::Error => "error by itself",
                Severity::Warning => "warning by itself",
                Severity::Suggestion => "suggestion by itself",
                Severity::Info => "info by itself",
            };
            (word, "What it leads to is more severe, and raised it")
        });
        [confidence, raised, waiver, baseline]
            .into_iter()
            .flatten()
            .collect()
    }
}

impl Query for FindingsQuery {
    type Answer = Findings;

    fn run(&self, on: &Selection) -> Findings {
        let every = FindingFilter {
            waived: Waived::Show,
            ..FindingFilter::default()
        };
        let mut sources: BTreeMap<Key, VecDeque<Source<'_>>> = BTreeMap::new();
        let mut checked = Vec::new();
        for selected in &on.projects {
            let project = &selected.snapshot.project;
            let Ok(run) = &selected.snapshot.run else {
                continue;
            };
            checked.push(Checked {
                project: project.clone(),
                ran: run.report.summary.ran,
                not_run: run.report.summary.not_run,
            });
            let user = waiver::git_user(&selected.snapshot.dir).unwrap_or_default();
            let user: Arc<str> = user.into();
            for f in run.report.findings.iter().chain(&run.report.candidates) {
                let key = Key {
                    project: project.clone(),
                    board: f.board.clone(),
                    fingerprint: f.fingerprint.clone(),
                    power_state: f.state.clone(),
                };
                sources.entry(key).or_default().push_back(Source {
                    selected,
                    finding: f,
                    user: user.clone(),
                });
            }
        }
        let groups = on.findings(&every, GroupBy::Severity);
        let rows = groups.into_iter().flat_map(|g| g.findings);
        let mut findings = Findings {
            rows: rows
                .filter_map(|found| {
                    let source = sources.get_mut(&Key::of(&found))?.pop_front()?;
                    Some(Row::of(found, &source))
                })
                .collect(),
            not_checked: on
                .not_checked()
                .into_iter()
                .map(|(project, error)| NotChecked {
                    project,
                    reason: error.to_string(),
                })
                .collect(),
            checked,
        };
        findings.join();
        findings
    }
}

impl Row {
    /// The row of the workspace query with what it leaves out
    fn of(found: FindingRow, source_of: &Source<'_>) -> Row {
        let f = source_of.finding;
        let snapshot = &*source_of.selected.snapshot;
        let items = |of: &[SubjectRef]| -> Vec<Item> {
            of.iter().filter_map(|s| Item::of(snapshot, s)).collect()
        };
        let subjects = items(&f.subjects);
        let members = subjects.iter().flat_map(|s| s.members.iter().cloned());
        let figure = |fact: &better_erc::checks::FindingFact| Figure {
            name: fact.name.clone(),
            value: fact.value.clone(),
            source: source(&fact.source),
            is_estimate: fact.source.is_estimate(),
        };
        let mut places = Vec::new();
        for place in &f.locations {
            let line = place.line.map(|l| format!(":{l}")).unwrap_or_default();
            let text = format!("{}{line}, {}", place.file, place.what);
            if !places.contains(&text) {
                places.push(text);
            }
        }
        let accepted = Accepted {
            who: source_of.user.to_string(),
            reason: String::new(),
            date: today(),
            expires: None,
        };
        let take_back = take_back(snapshot, f);
        let is_in_use = take_back.is_some()
            && snapshot.run.as_ref().is_ok_and(|run| {
                let report = &run.report;
                let mut all = report.findings.iter().chain(&report.candidates);
                all.any(|other| {
                    other.fingerprint == f.fingerprint
                        && other.waiver.as_ref().is_some_and(FindingWaiver::applied)
                })
            });
        Row {
            generation: snapshot.generation,
            members: members.collect(),
            subjects,
            related: items(&f.related),
            sheets: sheets(snapshot, &f.subjects),
            facts: f.facts.iter().map(figure).collect(),
            also: f.also.clone(),
            variant: f.variant.clone(),
            places,
            waiver: f.waiver.as_ref().map(Waiver::of),
            // A linked board's finding can have the fingerprint of one on the project's own
            to_accept: waiver::Waiver::of(f, snapshot.design.boards.len(), &accepted),
            outdated: take_back.clone().filter(|_| !is_in_use),
            take_back,
            cause: None,
            leads_to: Vec::new(),
            found,
        }
    }
}

/// Takes the waiver that `f` met out of the project file, by the board the file gives it
fn take_back(snapshot: &Snapshot, f: &Finding) -> Option<Edit> {
    let met = f.waiver.as_ref()?;
    let is_it = |w: &&waiver::Waiver| {
        w.fingerprint == f.fingerprint
            && w.board.as_ref().is_none_or(|board| *board == f.board)
            && (&w.who, w.date, &w.reason, w.expires)
                == (&met.who, met.date, &met.reason, met.expires)
    };
    let written = snapshot.project_file.as_ref()?.waivers.iter().find(is_it)?;
    Some(Edit::RemoveWaiver {
        fingerprint: written.fingerprint.clone(),
        board: written.board.clone(),
    })
}

impl Waiver {
    fn of(w: &FindingWaiver) -> Waiver {
        Waiver {
            state: match w.status {
                WaiverStatus::Applied => WaiverState::Applied,
                WaiverStatus::Stale { .. } => WaiverState::Stale,
                WaiverStatus::Expired => WaiverState::Expired,
            },
            who: w.who.clone(),
            date: waiver::day(w.date),
            reason: w.reason.clone(),
            expires: w.expires.map(waiver::day),
        }
    }
}

impl Item {
    /// The name as the view shows it: a sheet's and a board's say what they are, a bare `/` tells nobody
    pub fn shown(&self) -> Named {
        let name = match self.kind.as_str() {
            "sheet" | "board" => format!("{} {}", self.kind, self.named.name),
            _ => self.named.name.clone(),
        };
        Named {
            item: self.named.item.clone(),
            name,
        }
    }

    fn of(snapshot: &Snapshot, s: &SubjectRef) -> Option<Item> {
        let item = snapshot.item(s.subject)?;
        Some(Item {
            kind: s.kind.clone(),
            members: members(snapshot, s.subject).unwrap_or_else(|| vec![item.clone()]),
            named: Named {
                item,
                name: s.name.clone(),
            },
        })
    }
}

/// The nets a net is joined to over the links, itself among them; `None` for what is no net
fn members(snapshot: &Snapshot, subject: Subject) -> Option<Vec<ItemRef>> {
    let Subject::Net(board, net) = subject else {
        return None;
    };
    let circuit = snapshot.circuit(board)?;
    let whole = circuit.net(board, net)?;
    let nets = circuit.members(whole).iter();
    Some(
        nets.filter_map(|(b, n)| snapshot.item(Subject::Net(*b, *n)))
            .collect(),
    )
}

/// The sheets of what a finding is about, each once
fn sheets(snapshot: &Snapshot, subjects: &[SubjectRef]) -> Vec<ItemRef> {
    let on = |subject: Subject| {
        let board = snapshot.design.board(subject.board());
        let of_part = |part| board.part(part).sheet;
        match subject {
            Subject::Part(_, part) => vec![of_part(part)],
            Subject::Pin(_, pin) => vec![of_part(board.pin(pin).part)],
            Subject::Sheet(_, sheet) => vec![sheet],
            Subject::Label(_, label) => vec![board.label(label).sheet],
            Subject::Net(_, net) => {
                let pins = board.net(net).pins.iter();
                pins.map(|p| of_part(board.pin(*p).part)).collect()
            }
            Subject::Board(_) | Subject::Pad(..) => Vec::new(),
        }
    };
    let is_net = |s: &&SubjectRef| matches!(s.subject, Subject::Net(..));
    let only_nets = subjects.iter().all(|s| is_net(&s));
    let mut sheets: Vec<ItemRef> = subjects
        .iter()
        .filter(|s| only_nets || !is_net(s))
        .flat_map(|s| on(s.subject).into_iter().map(|id| (s.subject.board(), id)))
        .filter_map(|(board, id)| snapshot.item(Subject::Sheet(board, id)))
        .collect();
    sheets.sort();
    sheets.dedup();
    sheets
}
