//! Power: whether something has its supply, and its voltage.

use better_erc::lookup::NetPower;
use better_erc::workspace::query::{NetRow, Supply};
use egui::{Align2, FontId, Response, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2};
use ve_dash::{Status, StatusLight, Theme};
use ve_device::{Number, State, Value};
use ve_theme::UiExt;

const HEIGHT: f32 = 20.0;
const LIGHT: f32 = 8.0;
/// The room of the sign, before the word
const SIGN: f32 = 18.0;
/// The room of the word, the widest one's
const WORD: f32 = 24.0;
/// The room for `-12.75`, so that the units of a column stand under each other
const DIGITS: f32 = 44.0;

const NO_VOLTAGE: &str = "Neither the net's name nor the project file nor a converter states it.";

/// Whether something has its supply in the chosen power state, with the reason on hover: a green light with `on`, an
/// open switch with `off`, a dash when berc cannot tell. `None`, for what no power reaches, draws nothing.
pub fn supply(ui: &mut Ui, supply: Option<&Supply>) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(SIGN + WORD, HEIGHT), Sense::hover());
    let Some(supply) = supply else {
        return response.on_hover_text("No supply: ground, or a signal no power reaches");
    };
    let t = ui.tokens();
    let (word, ink) = match supply {
        Supply::On => ("on", t.colors.good),
        Supply::Off { .. } => ("off", t.colors.text_muted),
        Supply::Unknown { .. } => ("—", t.colors.text_muted),
    };
    if ui.is_rect_visible(rect) {
        let sign = pos2(rect.left() + SIGN / 2.0, rect.center().y);
        match supply {
            Supply::On => StatusLight::dot_only(Status::Good)
                .diameter(LIGHT)
                .theme(Theme::from_tokens(&t))
                .paint_at(ui.painter(), sign),
            Supply::Off { .. } => {
                // The contact stands off the wire
                let wire = Stroke::new(t.stroke.medium, ink);
                let at = |x: f32, y: f32| pos2(sign.x + x, sign.y + y);
                ui.painter()
                    .line_segment([at(-7.0, 2.0), at(-4.0, 2.0)], wire);
                ui.painter()
                    .line_segment([at(-4.0, 2.0), at(3.0, -4.0)], wire);
                ui.painter()
                    .line_segment([at(4.0, 2.0), at(7.0, 2.0)], wire);
            }
            Supply::Unknown { .. } => {}
        }
        ui.painter().text(
            pos2(rect.left() + SIGN, rect.center().y),
            Align2::LEFT_CENTER,
            word,
            FontId::monospace(t.type_scale.caption.size),
            ink,
        );
    }
    let said = match supply {
        Supply::On => "Has its supply in the chosen power state".to_owned(),
        Supply::Off { reason, .. } => format!("Off in the chosen power state: {reason}"),
        Supply::Unknown { reason, .. } => format!("berc cannot tell whether it is on: {reason}"),
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, format!("supply {word}")));
    response.on_hover_text(said)
}

/// A voltage in a column of them, or a dash that says on hover what is missing; `name` says whose it is
pub fn volts(ui: &mut Ui, name: &str, volts: Option<f64>, why_none: &str) -> Response {
    let state = match volts {
        Some(_) => State::Ready,
        None => State::unread(why_none),
    };
    let value = Value::new(name, "Nominal voltage", Number::volts(volts));
    ui.add(value.state(state).quiet().digits_width(DIGITS))
}

/// A net's voltage: a rail's, 0 V for ground, nothing for a signal
pub fn net_volts(ui: &mut Ui, row: &NetRow) -> Option<Response> {
    let value = match row.power {
        NetPower::Rail { volts } => volts,
        NetPower::Ground => Some(0.0),
        NetPower::Signal => return None,
    };
    let name = format!("{} voltage", row.net.name);
    Some(volts(ui, &name, value, NO_VOLTAGE))
}
