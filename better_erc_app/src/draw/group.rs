//! A page's panel: the groups a click filters the page by, and the chip that shows the filter in a view's toolbar.

use super::sign::{Side, with_icon};
use crate::session::{GroupFilter, Request};
use better_erc::workspace::Scope;
use egui::{
    Button, CornerRadius, Rect, Response, RichText, Sense, TextStyle, TextWrapMode, Ui, WidgetInfo,
    WidgetText, WidgetType, pos2, vec2,
};
use ve_theme::UiExt;
use ve_theme::icons::{Icon, IconImage, ph};

/// The height of a group's row, points
const ROW_HEIGHT: f32 = 24.0;
/// The side of a group's icon, points
const ICON: f32 = 16.0;

/// The number at the right of a group's row
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupCount {
    /// How many rows of the page the group has: with 0 it takes no click
    Known(usize),
    /// How many of something the row's item holds, such as a controller's conflicts: with 0 the row still takes a click
    Inside(usize),
    /// Something else to say of the row's item, such as a rail's `3.3 V` or `off`; the row takes a click
    Text(String),
    /// Why it is not known
    Unknown(String),
}

/// A group of a page's panel
pub struct Group<'a, F> {
    pub icon: Icon,
    /// What a click shows; its label is the row's name
    pub filter: F,
    pub count: GroupCount,
    /// What the group holds, for the hover
    pub help: &'a str,
}

/// A page and what it is filtered by, for its panel and its views: `scope` is the one the panel counts in or the view
/// shows, `current` the page's filter
pub struct Filtered<'a, F> {
    pub scope: &'a Scope,
    pub current: Option<&'a F>,
}

impl<F> Clone for Filtered<'_, F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for Filtered<'_, F> {}

impl<F: GroupFilter> Filtered<'_, F> {
    /// Draws a group's row. A click filters the page by it, a click on the current one shows everything again. A group
    /// that holds nothing takes no click, unless it is the current one.
    pub fn row(&self, ui: &mut Ui, group: Group<'_, F>, out: &mut Vec<Request>) -> Response {
        let is_current = self.current == Some(&group.filter);
        let is_on = is_current || group.count != GroupCount::Known(0);
        let label = group.filter.label();
        let count = match &group.count {
            GroupCount::Known(count) | GroupCount::Inside(count) => count.to_string(),
            GroupCount::Text(text) => text.clone(),
            GroupCount::Unknown(_) => "—".to_owned(),
        };
        let response = paint(ui, group.icon, (&label, &count), (is_on, is_current));
        if response.clicked() {
            let page = group.filter.clone().into().page();
            out.push(match is_current {
                true => Request::ClearFilter(self.scope.clone(), page),
                false => Request::Filter(self.scope.clone(), group.filter.into()),
            });
        }
        response
            .on_hover_ui(|ui| {
                ui.strong(&label);
                ui.label(group.help);
                if let GroupCount::Unknown(why) = &group.count {
                    ui.label(format!("How many is not known: {why}"));
                }
                ui.muted_label(match is_current {
                    true => "Click: show everything again",
                    false => "Click: show only these",
                });
            })
            .on_disabled_hover_text(format!("{label}: {}\nNone here", group.help))
    }

    /// The filter in a view's toolbar: a chip that clears it; nothing without a filter
    pub fn chip(&self, ui: &mut Ui, out: &mut Vec<Request>) {
        let Some(filter) = self.current else { return };
        let label = filter.label();
        let t = ui.tokens();
        let ink = t.legible(t.colors.text, t.colors.selection);
        let text = with_icon(ui, (Side::After, ph::X), &label, ink);
        let chip = ui
            .add(Button::new(text).fill(t.colors.selection))
            .on_hover_ui(|ui| {
                ui.label(format!("The page is filtered by {label}"));
                ui.muted_label("Click: show everything again");
            });
        let name = format!("Clear the page's filter: {label}");
        chip.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
        if chip.clicked() {
            self.clear(out);
        }
    }

    /// Shows everything on the page again, for the button of a view that has no row left
    pub fn clear(&self, out: &mut Vec<Request>) {
        if let Some(filter) = self.current {
            let page = filter.clone().into().page();
            out.push(Request::ClearFilter(self.scope.clone(), page));
        }
    }
}

/// The row: the icon, the name cut to the room it has, the count at the right
fn paint(
    ui: &mut Ui,
    icon: Icon,
    (label, count): (&str, &str),
    (is_on, is_current): (bool, bool),
) -> Response {
    let sense = match is_on {
        true => Sense::click(),
        false => Sense::hover(),
    };
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let response = ui.add_enabled_ui(is_on, |ui| ui.allocate_response(size, sense));
    let response = response.inner;
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, is_on, is_current, label)
    });
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let t = ui.tokens();
    let radius = CornerRadius::same(t.radius.s);
    if is_current {
        ui.painter().rect_filled(rect, radius, t.colors.selection);
        let end = pos2(rect.left() + t.stroke.thick, rect.bottom());
        let bar = Rect::from_min_max(rect.min, end);
        ui.painter().rect_filled(bar, radius, t.colors.primary);
    } else if is_on && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, radius, t.colors.hover);
    }
    let ink = match (is_on, is_current) {
        (false, _) => t.colors.text_muted,
        (true, true) => t.legible(t.colors.text, t.colors.selection),
        (true, false) => t.colors.text,
    };
    let middle = rect.center().y;
    let left = rect.left() + t.space.m;
    let place = Rect::from_min_size(pos2(left, middle - ICON / 2.0), vec2(ICON, ICON));
    IconImage::new(icon)
        .size(ICON)
        .ink(ink)
        .paint(ui.painter(), &t, place);
    let muted = RichText::new(count).color(t.colors.text_muted);
    let extend = Some(TextWrapMode::Extend);
    let count = WidgetText::from(muted).into_galley(ui, extend, f32::INFINITY, TextStyle::Small);
    let right = rect.right() - t.space.m - count.size().x;
    let at = pos2(right, middle - count.size().y / 2.0);
    ui.painter().galley(at, count, t.colors.text_muted);
    let from = place.right() + t.space.m;
    let room = (right - t.space.m - from).max(0.0);
    let name = WidgetText::from(RichText::new(label).color(ink));
    let name = name.into_galley(ui, Some(TextWrapMode::Truncate), room, TextStyle::Body);
    let at = pos2(from, middle - name.size().y / 2.0);
    ui.painter().galley(at, name, ink);
    response
}
