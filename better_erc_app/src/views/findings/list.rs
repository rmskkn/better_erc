//! The list: groups that fold, and in each its findings with their items.

use super::block;
use super::order::{Group, Line, Order, SEVERITIES};
use super::page;
use super::query::{Findings, Item, Key, Row};
use super::sign::{self, sign};
use crate::draw;
use crate::session::{Focus, Request};
use egui::{Align, Label, Layout, RichText, Sense, Ui};
use egui_extras::{Column, TableBuilder, TableRow};
use ve_theme::{Tone, UiExt};

const GROUP_HEIGHT: f32 = 28.0;
/// Two lines: the message, and its items
const FINDING_HEIGHT: f32 = 46.0;
/// The severity and the check's id, before the message
pub(super) const LEAD_WIDTH: f32 = 96.0;
/// The room kept for the button with the items that do not fit
const REST_WIDTH: f32 = 40.0;

/// What a click in the list asks of the view
pub(super) enum Click {
    Fold(usize),
    Open(Key),
}

/// What every row is drawn with
#[derive(Clone, Copy)]
pub(super) struct Shared<'a> {
    pub focus: &'a Focus,
    pub findings: &'a Findings,
    pub order: &'a Order,
    pub open: Option<&'a Key>,
    /// Name the board of each finding: the scope has several
    pub boards: bool,
}

/// Draws the lines and gives back what was clicked
pub(super) fn show(
    ui: &mut Ui,
    all: Shared<'_>,
    follow: &mut draw::Follow,
    out: &mut Vec<Request>,
) -> Option<Click> {
    let lines = all.order.lines();
    let finding = |line: &Line| all.order.finding(*line).map(|at| &all.findings.rows[at]);
    let place = || {
        // A cause and its consequence can be about the same items: the open one is meant then
        let selected = |line: &Line| {
            let row = finding(line).filter(|r| all.focus.selects(&r.members))?;
            Some(all.open == Some(&row.key()))
        };
        let open = lines.iter().position(|l| selected(l) == Some(true));
        open.or_else(|| lines.iter().position(|l| selected(l).is_some()))
    };
    let mut table = TableBuilder::new(ui)
        .striped(false)
        .auto_shrink(false)
        .sense(Sense::click())
        .cell_layout(Layout::top_down(Align::Min))
        .column(Column::remainder().clip(true));
    if let Some(row) = follow.row(all.focus, place) {
        table = table.scroll_to_row(row, None);
    }
    let mut click = None;
    let heights = lines.iter().map(|line| match line {
        Line::Group(_) => GROUP_HEIGHT,
        Line::Finding(_) | Line::Block(..) => FINDING_HEIGHT,
        Line::Member(..) | Line::Consequence(_) => block::LINE_HEIGHT,
    });
    table.body(|body| {
        body.heterogeneous_rows(heights, |mut row| {
            let of = |group: usize, nth: usize| &all.order.groups[group].blocks[nth];
            let opened = match lines[row.index()] {
                Line::Group(at) => {
                    let group = &all.order.groups[at];
                    if group_line(&mut row, group, all.order.is_folded(group)) {
                        click = Some(Click::Fold(at));
                    }
                    None
                }
                Line::Finding(at) => {
                    let finding = &all.findings.rows[at];
                    finding_line(&mut row, all, finding, out).then_some(finding)
                }
                Line::Block(group, nth) => block::head(&mut row, all, of(group, nth)),
                Line::Member(group, nth, member) => {
                    block::member(&mut row, all, (of(group, nth), member), out)
                }
                Line::Consequence(at) => block::consequence(&mut row, all, &all.findings.rows[at]),
            };
            click = opened.map(|r| Click::Open(r.key())).or(click.take());
        });
    });
    click
}

fn group_line(row: &mut TableRow<'_, '_>, group: &Group, is_folded: bool) -> bool {
    row.col(|ui| {
        let t = ui.tokens();
        ui.painter()
            .rect_filled(ui.max_rect(), t.radius.s, t.colors.surface_raised);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(t.space.s);
            for (severity, count) in SEVERITIES.into_iter().zip(group.counts).rev() {
                if count > 0 {
                    ui.label(count.to_string());
                    sign(ui, severity);
                    ui.add_space(t.space.xs);
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let size = egui::vec2(sign::SIZE, sign::SIZE);
                let (_, arrow) = ui.allocate_exact_size(size, Sense::hover());
                let openness = if is_folded { 0.0 } else { 1.0 };
                egui::collapsing_header::paint_default_icon(ui, openness, &arrow);
                let name = page::inline(ui, &group.name, Some(t.colors.title));
                ui.add(Label::new(name).truncate());
            });
        });
    });
    let response = row.response().on_hover_ui(|ui| {
        ui.label(&group.name);
        for (severity, count) in SEVERITIES.into_iter().zip(group.counts) {
            if count > 0 {
                ui.muted_label(format!("{count} {}", severity.name()));
            }
        }
        ui.muted_label(match is_folded {
            true => "Click: show its findings",
            false => "Click: fold its findings away",
        });
    });
    response.clicked()
}

fn finding_line(
    row: &mut TableRow<'_, '_>,
    all: Shared<'_>,
    finding: &Row,
    out: &mut Vec<Request>,
) -> bool {
    set_state(row, all, finding);
    row.col(|ui| {
        let t = ui.tokens();
        selected_mark(ui, all, finding);
        ui.add_space(t.space.xs);
        ui.horizontal_top(|ui| {
            ui.add_space(t.space.m);
            lead(ui, finding);
            ui.vertical(|ui| {
                let message = RichText::new(&finding.found.message).color(t.colors.text);
                // The open row's own text colour is the accent, which reads as an error here
                let message = Label::new(message).truncate();
                ui.add(message.show_tooltip_when_elided(false))
                    .on_hover_ui(|ui| {
                        ui.label(&finding.found.message);
                        ui.muted_label("Click: open it and select its items in every view");
                    });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    tail(ui, all, finding);
                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                        let items: Vec<&Item> = finding.subjects.iter().collect();
                        items_in_a_line(ui, all.focus, &items, out);
                    });
                });
            });
        });
    });
    row.response().clicked()
}

/// Shows on a row whether its finding is open, and whether the pointer is on its items in another view
pub(super) fn set_state(row: &mut TableRow<'_, '_>, all: Shared<'_>, finding: &Row) {
    row.set_selected(all.open == Some(&finding.key()));
    row.set_hovered(all.focus.hovers(&finding.members));
}

/// Marks a row whose items are selected at its left edge
pub(super) fn selected_mark(ui: &mut Ui, all: Shared<'_>, finding: &Row) {
    if all.focus.selects(&finding.members) {
        let t = ui.tokens();
        let mut mark = ui.max_rect();
        mark.set_width(t.stroke.thick);
        ui.painter().rect_filled(mark, 0.0, t.colors.accent);
    }
}

/// The board and the marks of a finding, from the right edge on
pub(super) fn tail(ui: &mut Ui, all: Shared<'_>, finding: &Row) {
    let space = ui.tokens().space.s;
    ui.add_space(space);
    if all.boards {
        ui.muted_label(&finding.found.board)
            .on_hover_text(format!("Board, of {}", finding.found.project));
    }
    for (word, help) in finding.marks() {
        ui.badge(word, Tone::Neutral, help);
    }
}

/// The severity over the check's id
pub(super) fn lead(ui: &mut Ui, finding: &Row) {
    let found = &finding.found;
    ui.allocate_ui_with_layout(
        egui::vec2(LEAD_WIDTH, FINDING_HEIGHT),
        Layout::top_down(Align::Min),
        |ui| {
            ui.set_min_width(LEAD_WIDTH);
            let severity = found.severity;
            let row = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = ui.tokens().space.s;
                sign(ui, severity);
                let t = ui.tokens();
                let ink = t.legible(sign::tone(severity).ink(&t), ui.visuals().panel_fill);
                ui.colored_label(ink, severity.name());
            });
            row.response.on_hover_text(sign::help(severity));
            ui.muted_label(RichText::new(&found.check).monospace())
                .on_hover_text(&found.title);
        },
    );
}

/// The names that fit, and a button that opens the others
pub(super) fn items_in_a_line(ui: &mut Ui, focus: &Focus, items: &[&Item], out: &mut Vec<Request>) {
    let mut left = items.iter().enumerate();
    let mut rest = None;
    for (at, item) in left.by_ref() {
        let is_last = at + 1 == items.len();
        let room = ui.available_width() - if is_last { 0.0 } else { REST_WIDTH };
        if at > 0 && draw::name_width(ui, &item.shown().name) > room {
            rest = Some(at);
            break;
        }
        name(ui, focus, item, out);
    }
    let Some(rest) = rest.map(|at| &items[at..]) else {
        return;
    };
    let names: Vec<String> = rest.iter().map(|i| i.shown().name).collect();
    let button = ui.menu_button(format!("+{}", rest.len()), |ui| {
        for item in rest {
            name(ui, focus, item, out);
        }
    });
    button
        .response
        .on_hover_text(format!("Also about {}", names.join(", ")));
}

/// The names of items over as many lines as they take
pub(super) fn items_wrapped(ui: &mut Ui, focus: &Focus, items: &[Item], out: &mut Vec<Request>) {
    let shown: Vec<_> = items.iter().map(Item::shown).collect();
    let members = items.iter().map(|i| i.members.as_slice());
    draw::names(ui, focus, shown.iter().zip(members), out);
}

pub(super) fn name(ui: &mut Ui, focus: &Focus, item: &Item, out: &mut Vec<Request>) {
    draw::name(ui, focus, &item.shown(), &item.members, out);
}
