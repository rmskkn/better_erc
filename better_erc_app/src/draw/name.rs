//! The name of an item: a click selects it, and the pointer on it lights it in every view.

use crate::session::{Focus, Request};
use better_erc::workspace::query::{Named, NetRow};
use better_erc::workspace::{Item, ItemRef};
use egui::{
    CursorIcon, Label, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, TextWrapMode, Ui,
    WidgetText,
};
use ve_theme::UiExt;

/// A part, pin, net or board by its name, cut to the room it has.
///
/// `members` are the items it stands for: a net's on every board it runs over ([`net_name`]), `&[]` for an item that
/// is alone.
pub fn name(
    ui: &mut Ui,
    focus: &Focus,
    named: &Named,
    members: &[ItemRef],
    out: &mut Vec<Request>,
) -> Response {
    let items = match members {
        [] => std::slice::from_ref(&named.item),
        members => members,
    };
    let t = ui.tokens();
    let mut text = RichText::new(&named.name).color(t.colors.text);
    if focus.selects(items) {
        text = text.background_color(t.colors.selection);
    }
    let label = Label::new(text)
        .truncate()
        .show_tooltip_when_elided(false)
        .sense(Sense::click());
    let response = ui.add(label).on_hover_cursor(CursorIcon::PointingHand);
    if focus.hovers(items) {
        let stroke = Stroke::new(t.stroke.medium, t.colors.accent);
        let rect = response.rect.expand(t.stroke.medium);
        ui.painter()
            .rect_stroke(rect, t.radius.s, stroke, StrokeKind::Outside);
    }
    if response.hovered() {
        out.push(Request::Hover(items.to_vec()));
    }
    if response.clicked() {
        let adds = ui.input(|i| i.modifiers.command);
        out.push(match adds {
            true => Request::Toggle(items.to_vec()),
            false => Request::Select(items.to_vec()),
        });
    }
    response.context_menu(|ui| {
        let copies = [
            ("Copy the name", named.name.clone(), "As it is shown"),
            (
                "Copy the reference",
                named.item.to_string(),
                "With its project and board, for a command line or a message",
            ),
        ];
        for (label, text, help) in copies {
            if ui.button(label).on_hover_text(help).clicked() {
                ui.ctx().copy_text(text);
                ui.close();
            }
        }
    });
    response.on_hover_ui(|ui| {
        ui.label(&named.name);
        ui.muted_label(about(named, items));
        ui.muted_label("Click: select. Ctrl+click: add to the selection or take out.");
    })
}

/// The names of items over as many lines as they take, each with its members
pub fn names<'a>(
    ui: &mut Ui,
    focus: &Focus,
    items: impl IntoIterator<Item = (&'a Named, &'a [ItemRef])>,
    out: &mut Vec<Request>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = ui.tokens().space.m;
        for (at, (named, members)) in items.into_iter().enumerate() {
            // A name that does not fit starts a line: the label would be cut instead
            if at > 0 && name_width(ui, &named.name) > ui.available_size_before_wrap().x {
                ui.end_row();
            }
            name(ui, focus, named, members, out);
        }
    });
}

/// The width of a name that is not cut
pub fn name_width(ui: &Ui, text: &str) -> f32 {
    let text = WidgetText::from(text);
    let galley = text.into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    galley.size().x
}

/// A net by its name, for all its members
pub fn net_name(ui: &mut Ui, focus: &Focus, row: &NetRow, out: &mut Vec<Request>) -> Response {
    name(ui, focus, &row.net, &row.members, out)
}

fn about(named: &Named, items: &[ItemRef]) -> String {
    let kind = match named.item.item {
        Item::Board => "Board",
        Item::Part(_) => "Part",
        Item::Pin { .. } => "Pin",
        Item::Net(_) => "Net",
        Item::Sheet(_) => "Sheet",
        Item::Label { .. } => "Label",
        Item::Pad { .. } => "Pad",
    };
    let boards: Vec<&str> = items.iter().map(|i| i.board.name.as_str()).collect();
    format!("{kind} of {}, {}", named.item.project, boards.join(" and "))
}
