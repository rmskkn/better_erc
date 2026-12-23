//! The dialog that writes a power state to the project file: its name, the rails that are off, and the voltages.

use super::ProjectStates;
use crate::session::Request;
use better_erc::analysis::power_states::EVERYTHING_ON;
use better_erc::checks::project_file::edit::Edit;
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::checks::project_file::power_states::PowerStateDef;
use better_erc::workspace::ProjectName;
use egui::{Context, Grid, Key, Modifiers, ScrollArea, Ui};
use ve_theme::props::{TextField, TextFieldResponse};
use ve_theme::{ActionButton, ConfirmButton, Dialog, DialogOutcome, Tone, UiExt};

/// What a state says of the rails it does not name
pub(super) const OTHERS_UNKNOWN: &str =
    "A rail the state does not name is unknown in it, unless the rails it names decide.";

const WIDTH: f32 = 460.0;
const LIST_HEIGHT_MAX: f32 = 360.0;
const VOLTS_WIDTH: f32 = 140.0;

/// A power state as a person writes it, before it is saved
#[derive(Clone, Debug)]
pub(super) struct Draft {
    project: ProjectName,
    name: String,
    /// What the project file said of it when the dialog opened; `None` for a new state
    given: Option<PowerStateDef>,
    rows: Vec<Row>,
    /// Why the net typed last was not taken
    refused: Option<String>,
    /// Tells the fields of this dialog apart from those of the dialogs before it, which may keep a refused text
    opening: u64,
}

/// What the state says of a net: nothing, that it is off, or its voltage
#[derive(Clone, Debug)]
struct Row {
    net: String,
    is_off: bool,
    volts: Option<NetVoltage>,
    /// Why the text in the voltage's field was not taken
    refused: Option<String>,
}

#[derive(Clone, Copy)]
enum Answer {
    Cancel,
    Save,
}

impl Draft {
    /// A state without a name
    pub(super) fn new(known: &ProjectStates) -> Draft {
        let mut draft = Draft::of(known, "", &PowerStateDef::default());
        draft.given = None;
        draft
    }

    /// A state of the project file, to change it
    pub(super) fn of(known: &ProjectStates, name: &str, def: &PowerStateDef) -> Draft {
        let mut nets: Vec<&String> = known.rails.iter().collect();
        for net in def.off.iter().chain(def.voltages.keys()) {
            if !nets.contains(&net) {
                nets.push(net);
            }
        }
        let rows = nets.into_iter().map(|net| Row {
            net: net.clone(),
            is_off: def.off.contains(net),
            volts: def.voltages.get(net).copied(),
            refused: None,
        });
        Draft {
            project: known.project.clone(),
            name: name.to_owned(),
            given: Some(def.clone()),
            rows: rows.collect(),
            refused: None,
            opening: 0,
        }
    }

    /// As the dialog opened the `opening`th time
    pub(super) fn opened(self, opening: u64) -> Draft {
        Draft { opening, ..self }
    }

    pub(super) fn project(&self) -> &ProjectName {
        &self.project
    }

    /// Draws the dialog over the window; `None` once it is answered. `is_pending`: `known` is of the project before
    /// its last reload.
    pub(super) fn show(
        mut self,
        ctx: &Context,
        (known, is_pending): (&ProjectStates, bool),
        out: &mut Vec<Request>,
    ) -> Option<Draft> {
        let title = if self.given.is_some() {
            format!("Power state {} of {}", self.name, self.project)
        } else {
            format!("New power state of {}", self.project)
        };
        let mut is_removed = false;
        let stale = self.stale(known).or_else(|| {
            is_pending.then(|| "The project is being read again: wait for it to end".to_owned())
        });
        let dialog = Dialog::new(("power-state", self.opening), title).width(WIDTH);
        let asked = dialog.show(ctx, |ui, answers| {
            let mut is_taken_back = self.name_field(ui, known);
            ui.add_space(8.0);
            ui.muted_label(OTHERS_UNKNOWN);
            ui.add_space(8.0);
            is_taken_back |= self.list(ui, known);
            ui.add_space(8.0);
            is_taken_back |= self.net_field(ui, known);
            if is_taken_back {
                // The dialog would close on the Escape that took a text back
                ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            }
            for why in self.refusals() {
                ui.badge(
                    "not taken",
                    Tone::Warn,
                    "The text in the field is not in the state",
                );
                ui.label(why);
            }
            if let Some(why) = self.stale(known) {
                ui.badge(
                    "changed",
                    Tone::Warn,
                    "The project file was read again meanwhile",
                );
                ui.label(why);
            }
            if self.given.is_some() {
                ui.add_space(8.0);
                is_removed = self.remove_button(ui, stale.as_deref());
            }
            let cancel = ActionButton::new("Cancel", "Leaves the project file as it is");
            answers.button(cancel, Answer::Cancel);
            let save = ActionButton::new("Save", "Writes the state to the project file");
            // Not primary: Enter sets a field, and would save with it, also without a voltage it just refused
            let save = save.disabled_because(stale.or_else(|| self.problem(known)));
            answers.button(save, Answer::Save);
        });
        let state = match asked {
            _ if is_removed => None,
            None => return Some(self),
            Some(DialogOutcome::Answer(Answer::Save)) => Some(self.def()),
            Some(DialogOutcome::Answer(Answer::Cancel) | DialogOutcome::Dismissed) => return None,
        };
        let edit = Edit::PowerState {
            name: self.name,
            state,
        };
        out.push(Request::Edit(self.project, vec![edit]));
        None
    }

    /// What the project file says of the state now, where that is not what the dialog began with
    fn stale(&self, known: &ProjectStates) -> Option<String> {
        let given = self.given.as_ref()?;
        let again = "cancel, and edit it again";
        match known.given.get(&self.name) {
            Some(now) if now == given => None,
            Some(_) => Some(format!(
                "The project file says something else of {} now: {again}",
                self.name
            )),
            None => Some(format!("The project file has no state {} now", self.name)),
        }
    }

    /// Why each text that still shows in a field was not taken
    fn refusals(&self) -> impl Iterator<Item = &String> {
        let rows = self.rows.iter().filter_map(|r| r.refused.as_ref());
        rows.chain(&self.refused)
    }

    /// Draws the field of the name; whether Escape took its text back
    fn name_field(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        let fixed = "A state keeps its name: remove it and name a new one";
        let field = TextField::new(&self.name)
            .id_salt("power state name")
            .label("Name of the power state")
            .hint("sleep")
            .tooltip("What the picker calls the state")
            .disabled_because(self.given.is_some().then_some(fixed))
            .trim()
            .show(ui);
        if let Some(name) = field.committed {
            self.name = name;
        }
        if self.given.is_none()
            && !self.name.is_empty()
            && let Some(why) = name_problem(&self.name, known)
        {
            ui.label(why);
        }
        field.taken_back
    }

    /// Every rail, with what the state says of it; whether Escape took a text back
    fn list(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        if self.rows.is_empty() {
            ui.muted_label("The design has no rail: name a net below.");
            return false;
        }
        let mut is_taken_back = false;
        let scroll = ScrollArea::vertical().max_height(LIST_HEIGHT_MAX);
        scroll.show(ui, |ui| {
            Grid::new("power state rails")
                .num_columns(3)
                .show(ui, |ui| {
                    for row in &mut self.rows {
                        is_taken_back |= row.show(ui, known);
                        ui.end_row();
                    }
                });
        });
        is_taken_back
    }

    /// Takes a net that is no rail into the list; whether Escape took the text back
    fn net_field(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        let field = TextField::new("")
            .id_salt("power state net")
            .label("Another net for the power state")
            .hint("another net")
            .tooltip("The full name of a net that is not in the list")
            .trim()
            .show(ui);
        if is_touched(&field) {
            self.refused = None;
        }
        let Some(net) = &field.committed else {
            return field.taken_back;
        };
        self.refused = if self.rows.iter().any(|r| r.net == *net) {
            Some(format!("{net} is in the list already"))
        } else if !known.nets.contains(net) {
            Some(format!("The project's boards have no net {net}"))
        } else {
            self.rows.push(Row {
                net: net.clone(),
                is_off: false,
                volts: None,
                refused: None,
            });
            None
        };
        if self.refused.is_some() {
            field.refuse(ui.ctx());
        }
        false
    }

    /// Whether the person confirmed to remove the state; `why_off` tells why it cannot be removed now
    fn remove_button(&self, ui: &mut Ui, why_off: Option<&str>) -> bool {
        let tooltip = "Takes the state out of the project file";
        let question = format!("Remove {}? The project file loses what it says.", self.name);
        let button = ConfirmButton::new("remove power state", "Remove…", tooltip);
        let button = button.question(question).confirm("Remove state", tooltip);
        let button = button.disabled_because(why_off);
        ui.horizontal(|ui| button.show(ui).confirmed).inner
    }

    /// Why the state cannot be saved as it is
    fn problem(&self, known: &ProjectStates) -> Option<String> {
        let name = match self.given {
            Some(_) => None,
            None => name_problem(&self.name, known),
        };
        let says_nothing = self.rows.iter().all(|r| !r.is_off && r.volts.is_none());
        name.or_else(|| self.refusals().next().cloned())
            .or_else(|| {
                says_nothing
                    .then(|| "Say of one rail at least that it is off, or its voltage".to_owned())
            })
    }

    fn def(&self) -> PowerStateDef {
        let off = self.rows.iter().filter(|r| r.is_off);
        let on = self.rows.iter().filter(|r| !r.is_off);
        PowerStateDef {
            off: off.map(|r| r.net.clone()).collect(),
            voltages: on.filter_map(|r| Some((r.net.clone(), r.volts?))).collect(),
        }
    }
}

/// Why a new state cannot have this name
fn name_problem(name: &str, known: &ProjectStates) -> Option<String> {
    if name.is_empty() {
        return Some("The state needs a name".to_owned());
    }
    if name.eq_ignore_ascii_case(EVERYTHING_ON) {
        return Some(format!("{EVERYTHING_ON} is the state every project has"));
    }
    if known.given.contains_key(name) {
        return Some(format!("The project file has a state {name} already"));
    }
    let is_derived = known.states.iter().any(|s| s.name == name);
    is_derived.then(|| format!("The schematic gives a state {name} already"))
}

/// Whether a refused text is no longer what the field shows
fn is_touched(field: &TextFieldResponse) -> bool {
    field.response.changed() || field.taken_back || field.committed.is_some()
}

impl Row {
    /// Draws the net, and what the state says of it; whether Escape took the voltage's text back
    fn show(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        let foreign = known.foreign.get(&self.net).map(|board| {
            format!("{board}, a linked board, has the rail: its own project file states it")
        });
        if known.foreign.contains_key(&self.net) || known.nets.contains(&self.net) {
            ui.label(&self.net);
        } else {
            let why = "The project's boards have no net of this name";
            ui.muted_label(&self.net).on_hover_text(why);
        }
        let check = ui
            .add_enabled_ui(foreign.is_none(), |ui| ui.check(&mut self.is_off, "Off"))
            .inner
            .on_hover_text("The rail has no power in this state");
        ui.ctx().accesskit_node_builder(check.id, |node| {
            node.set_label(format!("{} is off", self.net));
        });
        if let Some(why) = &foreign {
            check.on_disabled_hover_text(why.as_str());
        }
        if self.is_off {
            self.volts = None;
            self.refused = None;
        }
        let off = || {
            self.is_off
                .then(|| "The rail is off in this state".to_owned())
        };
        let text = self.volts.map(|v| v.to_string()).unwrap_or_default();
        let field = TextField::new(&text)
            .id_salt(("power state volts", &self.net))
            .label(format!("Voltage of {}", self.net))
            .hint("not stated")
            .tooltip(
                "The rail is on, at this voltage: 1.8, 3 to 4.2, or 3.7 (3 to 4.2). An empty text takes it back.",
            )
            .disabled_because(foreign.or_else(off))
            .width(VOLTS_WIDTH)
            .trim()
            .show(ui);
        if is_touched(&field) {
            self.refused = None;
        }
        match field.committed.as_deref() {
            None => {}
            Some("") => self.volts = None,
            Some(typed) => match typed.parse::<NetVoltage>() {
                Ok(volts) => self.volts = Some(volts),
                Err(e) => {
                    field.refuse(ui.ctx());
                    self.refused = Some(format!("Voltage of {}: {e}", self.net));
                }
            },
        }
        field.taken_back
    }
}
