//! The pins of each controller (VIEW-42) and the report a firmware programmer needs of them (RPT-13).

mod circuit;
pub(crate) mod panel;
mod query;
mod report;
mod rom;
mod table;

pub use panel::McuFilter;
pub use query::McuQuery;

use crate::draw::{self, Filtered};
use crate::session::{Session, ViewScope};
use crate::task;
use panel::gone;
use query::Controller;
use table::{Choice, Table, place, toolbar};
use ve_app::prelude::*;
use ve_dash::Message;
use ve_theme::{ActionButton, Tone};

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "MCU pins";

/// The pins of the controllers on the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct McuView {
    scope: ViewScope,
    choice: Choice,
    #[serde(skip)]
    table: Table,
}

#[typetag::serde(name = "mcu")]
impl Widget for McuView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "MCU pins"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let mcus = session.ask(&scope, &McuQuery);

        let filter = session.filters(&scope).mcu;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            let answer = mcus.value.as_deref();
            if let Some(mcus) = answer {
                self.table.follow(&focus, mcus, page, &mut out);
            }
            let shown = answer.and_then(|m| Some(&m.controllers[place(m, page.current)?]));
            toolbar(ui, &mut self.choice, shown, |ui| {
                page.chip(ui, &mut out);
                draw::scope_picker(ui, &mut self.scope, &session);
                let why_off = match page.current {
                    Some(filter) if answer.is_some() => gone(filter),
                    _ => "No controller is shown".to_owned(),
                };
                report_buttons(ui, &session, shown.ok_or(why_off));
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &mcus),
                &mut out,
                |ui, mcus, out| {
                    self.table
                        .show(ui, (&focus, page), mcus, &mut self.choice, out);
                },
            );
        });
        self.table.own(&out);
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The pins of each controller: function, direction, levels before the firmware runs, pulls and \
                    what is at the far end, conflicts first. Gives the same as a report for a firmware programmer."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "MCU pins",
    group_path: "",
    tags: &["mcu", "pin", "gpio", "boot", "firmware", "report"],
    spawn_fn: || Box::<McuView>::default(),
});

/// The report on the shown controller, to the clipboard or to a file
fn report_buttons(ui: &mut Ui, session: &Session, shown: Result<&Controller, String>) {
    let why_off = shown.as_ref().err().map(String::as_str);
    let copy = ActionButton::new(
        "Copy as Markdown",
        "Copy the report on this controller for a firmware programmer: every pin, whatever the filter",
    );
    if ui.add(copy.disabled_because(why_off)).clicked()
        && let Ok(controller) = shown
    {
        ui.ctx().copy_text(report::markdown(controller));
    }
    let save = ActionButton::new(
        "Save as Markdown…",
        "Save the report on this controller in a file",
    );
    if ui.add(save.disabled_because(why_off)).clicked()
        && let Ok(controller) = shown
    {
        save_report(session, controller);
    }
}

/// Asks for the file on a thread: the system's dialog blocks until the person is done
fn save_report(session: &Session, controller: &Controller) {
    let asked = rfd::AsyncFileDialog::new()
        .set_title("Save the report")
        .set_file_name(report::file_name(controller))
        .add_filter("Markdown", &["md"])
        .save_file();
    let text = report::markdown(controller);
    let speaker = session.speaker();
    let started = task::spawn("berc-report", move || {
        if let Some(file) = pollster::block_on(asked) {
            speaker.say(match report::write(file.path(), &text) {
                Ok(()) => Message::new(Tone::Good, format!("Saved {}", file.path().display())),
                Err(e) => Message::new(Tone::Crit, e),
            });
        }
    });
    if let Err(e) = started {
        let text = format!("The file dialog does not open: {e}");
        session.say(Message::new(Tone::Crit, text));
    }
}
