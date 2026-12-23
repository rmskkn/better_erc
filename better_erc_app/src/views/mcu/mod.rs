//! The pins of each controller (VIEW-42) and the report a firmware programmer needs of them (RPT-13).

mod circuit;
mod query;
mod report;
mod rom;
mod table;

pub use query::McuQuery;

use crate::draw;
use crate::session::{Session, ViewScope};
use crate::task;
use query::Controller;
use table::{Choice, Table, toolbar};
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

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            let answer = mcus.value.as_deref();
            if let Some(mcus) = answer {
                self.table.follow(&focus, mcus, &mut self.choice);
            }
            let place = answer.and_then(|m| self.choice.place(m));
            let shown = answer.zip(place).map(|(m, place)| &m.controllers[place]);
            toolbar(ui, &mut self.choice, answer, |ui| {
                draw::scope_picker(ui, &mut self.scope, &focus.scope, &projects);
                report_buttons(ui, &session, shown);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &mcus),
                &mut out,
                |ui, mcus, out| {
                    self.table.show(ui, &focus, mcus, &mut self.choice, out);
                },
            );
        });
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
fn report_buttons(ui: &mut Ui, session: &Session, shown: Option<&Controller>) {
    let why_off = shown.is_none().then_some("No controller is shown");
    let copy = ActionButton::new(
        "Copy as Markdown",
        "Copy the report on this controller for a firmware programmer: every pin, whatever the filter",
    );
    if ui.add(copy.disabled_because(why_off)).clicked()
        && let Some(controller) = shown
    {
        ui.ctx().copy_text(report::markdown(controller));
    }
    let save = ActionButton::new(
        "Save as Markdown…",
        "Save the report on this controller in a file",
    );
    if ui.add(save.disabled_because(why_off)).clicked()
        && let Some(controller) = shown
    {
        save_report(ui.ctx(), session, controller);
    }
}

/// Asks for the file on a thread: the system's dialog blocks until the person is done
fn save_report(ctx: &egui::Context, session: &Session, controller: &Controller) {
    let asked = rfd::AsyncFileDialog::new()
        .set_title("Save the report")
        .set_file_name(report::file_name(controller))
        .add_filter("Markdown", &["md"])
        .save_file();
    let text = report::markdown(controller);
    let (ctx, says) = (ctx.clone(), session.clone());
    let started = task::spawn("berc-report", move || {
        if let Some(file) = pollster::block_on(asked) {
            says.say(match report::write(file.path(), &text) {
                Ok(()) => Message::new(Tone::Good, format!("Saved {}", file.path().display())),
                Err(e) => Message::new(Tone::Crit, e),
            });
            ctx.request_repaint();
        }
    });
    if let Err(e) = started {
        let text = format!("The file dialog does not open: {e}");
        session.say(Message::new(Tone::Crit, text));
    }
}
