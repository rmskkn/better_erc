//! The field that finds a net or a pin by name, with what matches in a list under it.

use super::query::{FindQuery, Found, Start};
use crate::session::{Reply, Session};
use better_erc::workspace::Scope;
use egui::{Id, Key, Modifiers, Popup, PopupCloseBehavior, Response, Ui, vec2};
use std::sync::Arc;
use ve_theme::props::{ListRow, ListView, filter_field};

const HINT: &str = "Find a net or a pin";
const FIELD_WIDTH: f32 = 240.0;
const LIST_WIDTH: f32 = 440.0;
const LIST_HEIGHT: f32 = 360.0;
/// The most characters of a pin's net in the column at the right; the hover text has the whole name
const NET_CHARS_MAX: usize = 28;

/// The search: its text and the open list. Several fields of one view share it.
#[derive(Debug, Default)]
pub(super) struct Finder {
    text: String,
    /// The person asked for every match
    all: bool,
    /// The row that Enter takes, among those that can be taken
    at: usize,
    /// The field whose list is open
    open: Option<Id>,
    /// Enter was pressed, and the answer to the text may still be on its way
    enter: bool,
    last: Option<Arc<Found>>,
}

impl Finder {
    /// The field, and the list under it while the person searches; what they chose
    pub(super) fn show(&mut self, ui: &mut Ui, session: &Session) -> Option<Start> {
        let projects = session.workspace().projects();
        let has_boards = projects.iter().any(|p| p.generation.is_some());
        let step = self.step(ui);
        let size = vec2(FIELD_WIDTH, ui.spacing().interact_size.y);
        let field = ui.allocate_ui(size, |ui| {
            ui.add_enabled_ui(has_boards, |ui| filter_field(ui, &mut self.text, HINT))
                .inner
        });
        let field = field.inner;
        if !has_boards {
            field.on_disabled_hover_text(match projects.is_empty() {
                true => "No project is open. Open one to search it.",
                false => "No open project has loaded its boards.",
            });
            return None;
        }
        self.follow_field(ui, &field);
        if self.open != Some(field.id) {
            field.on_hover_text("By a net's name, a part (U3), a pin (U3.14) or a pin's name");
            return None;
        }

        let query = FindQuery {
            text: self.text.trim().to_owned(),
            all: self.all,
        };
        let found = session
            .ask(&Scope::Workspace, &query)
            .or_last(&mut self.last);
        let list = Popup::from_response(&field)
            .id(field.id.with("found"))
            .open(true)
            .close_behavior(PopupCloseBehavior::IgnoreClicks)
            .width(LIST_WIDTH)
            .show(|ui| self.list(ui, &found, step != 0));
        let list = list?;
        let mut chosen = list.inner;
        if self.enter && !found.pending {
            self.enter = false;
            chosen = chosen.or_else(|| self.entered(found.value.as_deref()));
            if chosen.is_none() {
                field.request_focus();
            }
        }
        if chosen.is_some() {
            *self = Finder::default();
        } else if field.clicked_elsewhere() && list.response.clicked_elsewhere() {
            self.open = None;
        }
        chosen
    }

    /// Moves the row with Up and Down, before the field takes the keys
    fn step(&mut self, ui: &Ui) -> isize {
        let has_keys = |id| ui.memory(|m| m.has_focus(id));
        if !self.open.is_some_and(has_keys) {
            return 0;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let step = isize::from(pressed(Key::ArrowDown)) - isize::from(pressed(Key::ArrowUp));
        let rows = self.last.as_ref().map_or(0, |found| rows(found));
        self.at = self
            .at
            .saturating_add_signed(step)
            .min(rows.saturating_sub(1));
        step
    }

    /// Opens and closes the list as the field is used
    fn follow_field(&mut self, ui: &Ui, field: &Response) {
        if field.changed() {
            self.at = 0;
            self.all = false;
            self.enter = false;
        }
        if field.changed() || field.gained_focus() || field.clicked() {
            self.open = Some(field.id);
        }
        if field.lost_focus() && self.open == Some(field.id) {
            let pressed = |key| ui.input(|i| i.key_pressed(key));
            if pressed(Key::Enter) {
                self.enter = true;
            } else if pressed(Key::Escape) || pressed(Key::Tab) {
                self.open = None;
            }
        }
    }

    /// The matches; the one clicked
    fn list(&mut self, ui: &mut Ui, found: &Reply<Found>, moved: bool) -> Option<Start> {
        let mut chosen = None;
        // The popup would keep the height of its first frame, when the answer was still on its way
        ui.set_max_height(2.0 * LIST_HEIGHT);
        let list = ListView::new("found").max_height(LIST_HEIGHT);
        list.show(ui, |list| {
            let Some(value) = &found.value else {
                list.empty(match &found.error {
                    Some(error) => format!("The search failed. {error}"),
                    None => "Searching…".to_owned(),
                });
                return;
            };
            if value.starts.is_empty() {
                list.empty(format!("No net or pin matches ‘{}’.", self.text.trim()));
            }
            // What cannot be taken comes last, so a row's place is also its place among those that can
            for (at, start) in value.starts.iter().enumerate() {
                let is_at = at == self.at && start.why_not.is_none();
                let row = list.row(row(start).selected(is_at));
                if is_at && moved {
                    row.scroll_to_me(None);
                }
                // The list has the reason for a disabled `Ui` only, and the row is off in an enabled one
                let row = match start.why_not {
                    Some(why) => row.on_hover_text(why),
                    None => row,
                };
                if row.clicked() {
                    chosen = Some(start.clone());
                }
            }
            if value.left > 0 {
                let more = ListRow::new(format!("Show {} more", value.left))
                    .tooltip("List every net and pin that matches");
                if list.row(more).clicked() {
                    self.all = true;
                }
            }
        });
        chosen
    }

    /// The row that Enter takes
    fn entered(&self, found: Option<&Found>) -> Option<Start> {
        let start = found?.starts.get(self.at)?;
        start.why_not.is_none().then(|| start.clone())
    }
}

/// How many rows can be taken
fn rows(found: &Found) -> usize {
    found.starts.iter().filter(|s| s.why_not.is_none()).count()
}

fn row(start: &Start) -> ListRow {
    let net = start
        .net
        .as_ref()
        .map(|net| match net.char_indices().nth(NET_CHARS_MAX) {
            Some((end, _)) => format!("on {}…", &net[..end]),
            None => format!("on {net}"),
        });
    let trail: Vec<String> = net.into_iter().chain(start.board.clone()).collect();
    let mut row = ListRow::new(&start.title).disabled_because(start.why_not);
    if !trail.is_empty() {
        row = row.trail(trail.join(" · "));
    }
    let whole = start.net.iter().map(|net| format!("On {net}"));
    let whole: Vec<String> = whole.chain(start.board.clone()).collect();
    match whole.is_empty() {
        true => row,
        false => row.tooltip(whole.join("\n")),
    }
}
