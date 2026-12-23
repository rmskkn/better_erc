//! The calculations: on the left what they found, on the right an entry with its figures, tables and curves.
//!
//! The view knows no calculation: it draws what `better_erc::calc` gives, the inputs too. `query.rs` has what is
//! asked and the lines of the list, `list.rs`, `detail.rs`, `curve.rs` and `inputs.rs` the drawing.

mod curve;
mod detail;
mod inputs;
mod list;
mod query;
#[cfg(test)]
mod tests;

pub use query::CalcQuery;

use crate::draw;
use crate::session::{Focus, Request, Session, ViewScope};
use better_erc::calc::{self, Given};
use better_erc::workspace::Scope;
use inputs::Typed;
use list::{Click, Shared};
use query::{Choice, Line, Open, Sections, members};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::props::filter_field;
use ve_theme::split::{Split, SplitState};
use ve_theme::{EmptyAction, EmptyState};

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "calculations";
const CLEAR: &str = "clear";
const FILTER_WIDTH: f32 = 200.0;
/// Narrower than this, the open entry goes below the list
const SIDE_BY_SIDE_WIDTH: f32 = 720.0;
/// The list's share of the view
const LIST_SHARE: f32 = 0.36;

/// The calculations on the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CalcView {
    scope: ViewScope,
    split: SplitState,
    #[serde(skip)]
    choice: Choice,
    #[serde(skip)]
    kept: Kept,
}

/// What the view keeps between frames. The inputs name parts and nets of the open boards, so they are not saved
/// with the layout.
#[derive(Default)]
struct Kept {
    given: BTreeMap<String, Given>,
    typed: Typed,
    lines: Lines,
    follow: draw::Follow,
    open: Option<Open>,
    last: Option<Arc<Sections>>,
}

/// The lines of the list, worked out again when the answer or the choice changes
#[derive(Default)]
struct Lines {
    of: Option<(Arc<Sections>, Choice)>,
    lines: Vec<Line>,
}

impl Lines {
    fn update(&mut self, sections: &Arc<Sections>, choice: &Choice) {
        let is_same = |(of, c): &(Arc<Sections>, Choice)| Arc::ptr_eq(of, sections) && c == choice;
        if !self.of.as_ref().is_some_and(is_same) {
            self.lines = query::lines(sections, choice);
            self.of = Some((sections.clone(), choice.clone()));
        }
    }
}

#[typetag::serde(name = "calc")]
impl Widget for CalcView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Calculations"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let query = CalcQuery {
            given: self.kept.given.clone(),
        };
        let sections = session.ask(&scope, &query).or_last(&mut self.kept.last);

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                let height = ui.spacing().interact_size.y;
                ui.allocate_ui(egui::vec2(FILTER_WIDTH, height), |ui| {
                    filter_field(ui, &mut self.choice.filter, "Filter by part or net");
                });
                draw::scope_picker(ui, &mut self.scope, &session);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &sections),
                &mut out,
                |ui, sections, out| self.show(ui, (&session, &scope, &focus), sections, out),
            );
        });
        self.kept.follow.own(&out);
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "What the circuits of the open designs do in figures, each with its tolerance and where it comes \
                    from. Voltages are those of the power state chosen in the top bar."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl CalcView {
    fn show(
        &mut self,
        ui: &mut Ui,
        (session, scope, focus): (&Session, &Scope, &Focus),
        sections: &Arc<Sections>,
        out: &mut Vec<Request>,
    ) {
        self.kept.lines.update(sections, &self.choice);
        let Kept {
            given,
            typed,
            lines,
            follow,
            open,
            ..
        } = &mut self.kept;
        let lines = &lines.lines;
        if lines.is_empty() {
            return none_left(ui, &mut self.choice);
        }
        let first = lines.iter().find_map(|line| match line {
            Line::Entry(section, at) => Some((*section, Some(*at))),
            _ => None,
        });
        let opened = open.as_ref().and_then(|o| o.find(sections));
        let opened = opened.or(first).unwrap_or((0, None));
        let mut click = None;
        let split = match ui.available_width() < SIDE_BY_SIDE_WIDTH {
            true => Split::vertical("calculations"),
            false => Split::horizontal("calculations"),
        };
        split
            .names("the list", "the open entry")
            .default_ratio(LIST_SHARE)
            .show(
                ui,
                &mut self.split,
                |ui| {
                    let all = Shared {
                        focus,
                        sections,
                        lines,
                        open: Some(opened),
                    };
                    click = list::show(ui, all, follow);
                },
                |ui| {
                    let (section, entry) = (&sections[opened.0], opened.1);
                    match entry {
                        Some(at) => detail::entry(ui, focus, &section.entries[at], out),
                        None => detail::calculation(ui, section, |ui| {
                            let Some(calc) = calc::calculation(&section.name) else {
                                return;
                            };
                            let given = given.entry(section.name.clone()).or_default();
                            inputs::show(ui, calc, given, typed, (session, scope));
                        }),
                    }
                },
            );
        match click {
            Some(Click::Fold(at)) => {
                toggle(&mut self.choice.folded, &sections[at].name);
            }
            Some(Click::Unknowns(at)) => {
                toggle(&mut self.choice.unknowns, &sections[at].name);
            }
            Some(Click::Calculation(at)) => {
                *open = Some(Open::Calculation(sections[at].name.clone()));
            }
            Some(Click::Entry(section, at)) => {
                let section = &sections[section];
                let entry = &section.entries[at];
                out.push(Request::Select(members(entry)));
                *open = Some(Open::entry(section, entry));
            }
            None => {}
        }
    }
}

/// Puts a name in the set, or takes it out
fn toggle(names: &mut BTreeSet<String>, name: &str) {
    if !names.remove(name) {
        names.insert(name.to_owned());
    }
}

/// The filter hides every line
fn none_left(ui: &mut Ui, choice: &mut Choice) {
    let shown = EmptyState::new("No circuit matches the filter")
        .action(EmptyAction::new(
            CLEAR,
            "Clear the filter",
            "Shows every calculation again",
        ))
        .show(ui);
    if shown.clicked.is_some() {
        choice.filter.clear();
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Calculations",
    group_path: "",
    tags: &[
        "calculation",
        "divider",
        "tolerance",
        "filter",
        "figure",
        "curve"
    ],
    spawn_fn: || Box::<CalcView>::default(),
});
