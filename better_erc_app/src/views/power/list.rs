//! The rails beside the diagram, a line each: voltage, what feeds it, and its switch.

use super::diagram::{Asked, Picture};
use super::query::{Click, PowerMap, Rail, bare};
use super::switch::Menu;
use crate::session::{Focus, Request};
use better_erc::workspace::query::{Named, Supply, SwitchOff};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Response, ScrollArea, Sense, Stroke, TextStyle, Ui, vec2};
use ve_device::{LineShown, Number, PanelLine, State, WordSwitch, sign};
use ve_diagram::Item;
use ve_theme::UiExt;

/// Room for a rail's light, voltage and switch; its name stands before them, where a long one has room
const LINE_WIDTH: f32 = 230.0;
/// The least room for the names
const NAME_WIDTH: f32 = 60.0;

/// Draws the lines; gives the node of the rail that was clicked
pub(super) fn rails(
    ui: &mut Ui,
    maps: &[PowerMap],
    focus: &Focus,
    menu: &mut Menu,
    out: &mut Vec<Request>,
) -> Option<Item> {
    let mut picked = None;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (index, map) in maps.iter().enumerate() {
            let on = map.rails.iter();
            let on = on.filter(|r| r.row.supply == Supply::On).count();
            let title = format!("{}: {on} of {} rails on", map.name, map.rails.len());
            ui.muted_label(title);
            for (at, rail) in map.rails.iter().enumerate() {
                let feeds = map.fed_by(at);
                ui.push_id((index, at), |ui| {
                    let asked = Asked {
                        project: map.project.clone(),
                        rail: rail.row.net.name.clone(),
                        click: click(map, rail),
                        map: index,
                    };
                    if line(ui, rail, &feeds, (focus, &asked), menu, out) {
                        picked = Some(Picture::rail_node(rail));
                    }
                });
            }
        }
    });
    picked
}

/// Draws a rail's line; whether it was clicked
fn line(
    ui: &mut Ui,
    rail: &Rail,
    feeds: &[&Named],
    (focus, asked): (&Focus, &Asked),
    menu: &mut Menu,
    out: &mut Vec<Request>,
) -> bool {
    let row = &rail.row;
    let name = &row.net.name;
    let feeds: Vec<String> = feeds.iter().map(|f| bare(f)).collect();
    let from = match feeds.as_slice() {
        [] => "no feed known".to_owned(),
        feeds => format!("from {}", feeds.join(", ")),
    };
    // A rail of linked boards has a name on each; the first stands for it
    let (short, from) = match rail.places.as_slice() {
        [first, _, ..] => {
            let boards = rail.places.len();
            (first.net.name.as_str(), format!("{from}, {boards} boards"))
        }
        _ => (name.as_str(), from),
    };
    let (is_on, light) = match &row.supply {
        Supply::On => (true, State::Ready),
        Supply::Off { reason, .. } => (false, State::gone(format!("Off: {reason}"))),
        Supply::Unknown { reason, .. } => (
            false,
            State::unread(format!("berc cannot tell whether it is on: {reason}")),
        ),
    };
    let dimmed = matches!(row.supply, Supply::Off { .. })
        .then(|| State::not_now("Its voltage when it is on"));
    let about = match &light {
        State::Ready => format!("{name}: nominal voltage, {from}"),
        state => format!("{name}: {}", state.why().unwrap_or_default()),
    };
    let number = Number::volts(row.volts);
    let mut panel = PanelLine::new(sign::POWER, name, &about, number)
        .lit(is_on)
        .light(light);
    if row.volts.is_none() {
        panel = panel.number_state(State::unread(
            "Neither the net's name nor the project file nor a converter states it",
        ));
    }
    if let Some(dimmed) = dimmed {
        panel = panel.number_state(dimmed);
    }
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let named = name_cell(ui, short, &from).on_hover_text(format!("{name}, {from}"));
        (named, panel_line(ui, panel, asked, &rail.row.supply))
    });
    let (named, shown) = row.inner;
    if shown.inner.wanted.is_some() {
        let at = shown.inner.response.rect.left_bottom();
        // A switch that asks for nothing takes no click
        let _refusal = menu.ask(asked, at, out);
    }
    if focus.selects(&rail.members) || focus.hovers(&rail.members) {
        let t = ui.tokens();
        let stroke = Stroke::new(t.stroke.medium, t.colors.accent);
        let inside = egui::StrokeKind::Inside;
        ui.painter()
            .rect_stroke(row.response.rect, t.radius.s, stroke, inside);
    }
    if row.response.contains_pointer() {
        out.push(Request::Hover(rail.members.clone()));
    }
    let is_clicked = shown.response.clicked() || named.clicked();
    if is_clicked {
        out.push(Request::Select(rail.members.clone()));
    }
    is_clicked
}

/// The light, the voltage and the switch of a rail
fn panel_line(
    ui: &mut Ui,
    panel: PanelLine<'_>,
    asked: &Asked,
    supply: &Supply,
) -> LineShown<ve_device::Asked<bool>> {
    panel.show(ui, |ui| {
        let state = match &asked.click {
            Click::Nothing(why) => State::not_now(why.as_str()),
            _ => State::Ready,
        };
        let is_on = match supply {
            Supply::On => Some(true),
            Supply::Off { .. } => Some(false),
            Supply::Unknown { .. } => None,
        };
        let label = format!("{} supply", asked.rail);
        let does = "Show the design in a power state with this rail off, or with everything on";
        let width = ui.available_width();
        WordSwitch::new(&label, does, is_on)
            .state(state)
            .width(width)
            .show(ui)
    })
}

/// The name of a rail with what feeds it, in the room the line leaves
fn name_cell(ui: &mut Ui, name: &str, from: &str) -> Response {
    let height = ui.spacing().interact_size.y.max(28.0);
    let width = (ui.available_width() - LINE_WIDTH).max(NAME_WIDTH);
    let (rect, cell) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let t = ui.tokens();
    let line = Stroke::new(t.stroke.thin, t.colors.line);
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, line);
    let mut text = LayoutJob::default();
    let font = TextStyle::Body.resolve(ui.style());
    text.append(name, 0.0, TextFormat::simple(font, t.colors.text));
    let font = TextStyle::Small.resolve(ui.style());
    text.append(from, 8.0, TextFormat::simple(font, t.colors.text_muted));
    text.wrap = TextWrapping::truncate_at_width(width - 4.0);
    let galley = ui.painter().layout_job(text);
    let at = rect.left_center() - vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(at, galley, t.colors.text);
    cell
}

fn click(map: &PowerMap, rail: &Rail) -> Click {
    match (&rail.row.supply, &rail.row.switch_off) {
        (Supply::Off { .. }, _) if map.state.is_some() => Click::EverythingOn,
        (_, SwitchOff::Possible { states }) => Click::States(states.clone()),
        (_, SwitchOff::Impossible { reason }) => Click::Nothing(reason.clone()),
    }
}
