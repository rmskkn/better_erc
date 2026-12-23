//! The panel of the Power page (VIEW-46): the rails with their voltage and state. A click selects one and brings it into
//! sight; the others stay. The pattern is the panel of the Parts page (`views/parts/panel.rs`).

use super::WHAT;
use super::query::{PowerMap, PowerQuery, Rail};
use crate::draw::{Filtered, content};
use crate::session::{GroupFilter, Request, Session};
use better_erc::workspace::query::{Named, Supply};
use egui::{
    CornerRadius, Galley, Rect, Response, RichText, Sense, TextStyle, TextWrapMode, Ui, WidgetInfo,
    WidgetText, WidgetType, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use ve_device::Number;
use ve_theme::icons::{IconImage, ph};
use ve_theme::{EmptyState, UiExt};

/// The height of a rail's row, points: that of a group's row in the other panels
const ROW_HEIGHT: f32 = 24.0;
/// The side of a row's icon, points
const ICON: f32 = 16.0;
/// The widest state, which gives the column its width
const WIDEST_STATE: &str = "off";
const NO_VOLTAGE: &str = "Neither the net's name nor the project file nor a converter states it";

/// The rail the page goes to, by its net: the view selects it and brings it into sight, the others stay
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerFilter(pub Named);

impl GroupFilter for PowerFilter {
    fn label(&self) -> String {
        self.0.name.clone()
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).power;
    let page = Filtered {
        scope: &scope,
        current: filter.as_ref(),
    };
    let maps = session.ask(&scope, &PowerQuery);
    content(
        ui,
        (&projects, &scope),
        (WHAT, &maps),
        out,
        |ui, maps, out| show(ui, page, maps, out),
    );
}

fn show(ui: &mut Ui, page: Filtered<'_, PowerFilter>, maps: &[PowerMap], out: &mut Vec<Request>) {
    let is_rail = |f: &&PowerFilter| maps.iter().any(|m| m.find_rail(&f.0.item).is_some());
    if let Some(gone) = page.current.filter(|f| !is_rail(f)) {
        let row = Row::gone(&gone.0.name);
        if row.show(ui, true).clicked() {
            page.clear(out);
        }
    }
    if maps.iter().all(|m| m.rails.is_empty()) {
        let _nothing_to_click = EmptyState::new("No rails")
            .text(
                "No connector, battery, converter or named rail was found on the boards in scope.",
            )
            .show(ui);
        return;
    }
    for map in maps.iter().filter(|m| !m.rails.is_empty()) {
        let on = map.rails.iter().filter(|r| r.row.supply == Supply::On);
        let heading = format!("{}: {} of {} on", map.name, on.count(), map.rails.len());
        ui.muted_label(heading).on_hover_text(match &map.state {
            Some(state) => format!("The rails that are on in the power state \"{state}\""),
            None => "The rails that are on with every source in and every switch closed".to_owned(),
        });
        for rail in &map.rails {
            let current = page.current;
            let is_current = current.is_some_and(|f| rail.members.contains(&f.0.item));
            if !Row::of(rail).show(ui, is_current).clicked() {
                continue;
            }
            if is_current {
                page.clear(out);
            } else {
                let filter = PowerFilter(rail.row.net.clone());
                out.push(Request::Filter(page.scope.clone(), filter.into()));
            }
        }
    }
}

/// What the row of a rail says
struct Row<'a> {
    name: &'a str,
    /// With the name on each linked board
    full_name: &'a str,
    /// `3.300 V`, or a dash
    volts: String,
    /// `on`, `off`, or a dash
    state: &'static str,
    is_on: bool,
    /// The voltage and the state for the hover, with the reason for what is not known
    about: [String; 2],
    /// The voltage and the state for a screen reader
    said: String,
}

impl<'a> Row<'a> {
    fn of(rail: &'a Rail) -> Row<'a> {
        let row = &rail.row;
        let full_name = row.net.name.as_str();
        // A rail of linked boards has a name on each; the first stands for it
        let name = match rail.places.as_slice() {
            [first, _, ..] => first.net.name.as_str(),
            _ => full_name,
        };
        let known = row.volts.map(|v| Number::volts(Some(v)).to_string());
        let (state, said, about) = match &row.supply {
            Supply::On => ("on", "on", "On in the chosen power state".to_owned()),
            Supply::Off { reason, .. } => (
                "off",
                "off",
                format!("Off in the chosen power state: {reason}"),
            ),
            Supply::Unknown { reason, .. } => (
                "—",
                "on or off not known",
                format!("berc cannot tell whether it is on: {reason}"),
            ),
        };
        let volts_about = match &known {
            Some(volts) => format!("Nominal voltage: {volts}"),
            None => format!("Its voltage is not known: {NO_VOLTAGE}"),
        };
        let volts_said = known.as_deref().unwrap_or("voltage not known");
        Row {
            name,
            full_name,
            said: format!("{volts_said}, {said}"),
            volts: known.unwrap_or_else(|| "—".to_owned()),
            state,
            is_on: row.supply == Supply::On,
            about: [volts_about, about],
        }
    }

    /// The rail the page is still filtered by after the design lost it
    fn gone(name: &'a str) -> Row<'a> {
        Row {
            name,
            full_name: name,
            volts: "—".to_owned(),
            state: "—",
            is_on: false,
            about: [
                "The boards in scope have no such rail now".to_owned(),
                "It was renamed or removed, or it is on another board".to_owned(),
            ],
            said: "no such rail now".to_owned(),
        }
    }

    fn show(&self, ui: &mut Ui, is_current: bool) -> Response {
        let size = vec2(ui.available_width(), ROW_HEIGHT);
        let response = ui.allocate_response(size, Sense::click());
        response.widget_info(|| {
            let label = format!("{}: {}", self.name, self.said);
            WidgetInfo::selected(WidgetType::SelectableLabel, true, is_current, label)
        });
        if ui.is_rect_visible(response.rect) {
            self.paint(ui, &response, is_current);
        }
        response.on_hover_ui(|ui| {
            ui.strong(self.full_name);
            for line in &self.about {
                ui.label(line);
            }
            ui.muted_label(match is_current {
                true => "Click: let go of this rail",
                false => "Click: select it and bring it into sight",
            });
        })
    }

    /// The icon, the name cut to the room it has, then the columns of the voltage and the state
    fn paint(&self, ui: &Ui, response: &Response, is_current: bool) {
        let t = ve_theme::Tokens::of_ui(ui);
        let rect = response.rect;
        let radius = CornerRadius::same(t.radius.s);
        if is_current {
            ui.painter().rect_filled(rect, radius, t.colors.selection);
            let end = pos2(rect.left() + t.stroke.thick, rect.bottom());
            let bar = Rect::from_min_max(rect.min, end);
            ui.painter().rect_filled(bar, radius, t.colors.primary);
        } else if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, radius, t.colors.hover);
        }
        // Every ink has to read on the fill of the current row too
        let ink = |color| match is_current {
            true => t.legible(color, t.colors.selection),
            false => color,
        };
        let (text, muted) = (ink(t.colors.text), ink(t.colors.text_muted));
        let state_ink = match self.is_on {
            true => ink(t.colors.good),
            false => muted,
        };
        let middle = rect.center().y;
        let draw = |left: f32, galley: Arc<Galley>, ink| {
            let at = pos2(left, middle - galley.size().y / 2.0);
            ui.painter().galley(at, galley, ink);
        };
        let small = |text: &str, ink| {
            let text = WidgetText::from(RichText::new(text).color(ink));
            let extend = Some(TextWrapMode::Extend);
            text.into_galley(ui, extend, f32::INFINITY, TextStyle::Small)
        };

        let place = pos2(rect.left() + t.space.m, middle - ICON / 2.0);
        let place = Rect::from_min_size(place, vec2(ICON, ICON));
        IconImage::new(ph::LIGHTNING)
            .size(ICON)
            .ink(text)
            .paint(ui.painter(), &t, place);

        let states = rect.right() - t.space.m - small(WIDEST_STATE, muted).size().x;
        draw(states, small(self.state, state_ink), state_ink);
        let volts = small(&self.volts, muted);
        let left = states - t.space.m - volts.size().x;
        draw(left, volts, muted);

        let from = place.right() + t.space.m;
        let room = (left - t.space.m - from).max(0.0);
        let name = WidgetText::from(RichText::new(self.name).color(text));
        let name = name.into_galley(ui, Some(TextWrapMode::Truncate), room, TextStyle::Body);
        draw(from, name, text);
    }
}
