//! What a click on a switch does: it asks for a power state, from a menu when there are several.

use super::diagram::Asked;
use super::query::{Click, PowerMap};
use crate::session::Request;
use egui::{Id, Pos2, Ui};
use ve_theme::UiExt;

/// The menu of the states a switch can ask for
#[derive(Debug, Default)]
pub(super) struct Menu {
    open: Option<(Asked, Pos2)>,
}

impl Menu {
    /// Asks for the state of a click at `at`, or opens the menu there; why not when the switch asks for nothing
    pub(super) fn ask(
        &mut self,
        asked: &Asked,
        at: Pos2,
        out: &mut Vec<Request>,
    ) -> Option<String> {
        let state = match &asked.click {
            Click::EverythingOn => None,
            Click::States(states) => match states.as_slice() {
                [one] => Some(one.clone()),
                _ => {
                    self.open = Some((asked.clone(), at));
                    return None;
                }
            },
            Click::Nothing(why) => {
                return Some(format!("{} cannot be switched off: {why}", asked.rail));
            }
        };
        out.push(Request::PowerState {
            project: asked.project.clone(),
            state,
        });
        None
    }

    pub(super) fn show(&mut self, ui: &mut Ui, maps: &[PowerMap], out: &mut Vec<Request>) {
        let Some((asked, at)) = &self.open else {
            return;
        };
        let Click::States(states) = &asked.click else {
            return;
        };
        let known = maps.get(asked.map).map_or(&[][..], |m| m.states.as_slice());
        let mut is_open = true;
        let id = Id::new(("power switch menu", &asked.rail));
        egui::Popup::new(id, ui.ctx().clone(), *at, ui.layer_id())
            .open_bool(&mut is_open)
            .show(|ui| {
                ui.muted_label(format!("Show {} off", asked.rail));
                for state in states {
                    let row = ui.selectable_label(false, state);
                    let known = known.iter().find(|s| s.name == *state);
                    let row = match known {
                        Some(known) => row.on_hover_text(format!("Off: {}", known.off.join(", "))),
                        None => row,
                    };
                    if row.clicked() {
                        out.push(Request::PowerState {
                            project: asked.project.clone(),
                            state: Some(state.clone()),
                        });
                        ui.close();
                    }
                }
            });
        if !is_open {
            self.open = None;
        }
    }
}
