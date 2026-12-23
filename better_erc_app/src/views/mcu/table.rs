//! The drawing: the controllers, what conflicts, and the table of the shown one's pins.

use super::panel::{McuFilter, gone};
use super::query::{
    Conflict, Controller, FarEnd, Group, Mcus, PinFilter, PinFinding, PinRow, Told,
};
use crate::draw::{self, Filtered, Shown};
use crate::session::{Focus, Request};
use better_erc::Severity;
use egui::{Align, ComboBox, Label, Layout, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder};
use egui_extras::{Column, TableBody, TableBuilder, TableRow};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_theme::props::filter_field;
use ve_theme::{EmptyAction, EmptyState, Tone, UiExt};

/// A line of text in a row; a row has as many as its longest cell
const LINE_HEIGHT: f32 = 20.0;
const ROW_PADDING: f32 = 2.0;
const HEADER_HEIGHT: f32 = 22.0;
const FILTER_WIDTH: f32 = 200.0;
/// The table scrolls sideways in a narrower tile
const TABLE_WIDTH: f32 = 1180.0;
/// The most of the view's height that the conflicts take; they scroll beyond
const CONFLICTS_SHARE: f32 = 0.3;
/// What fits in the column of the findings
const BADGES_PER_LINE: usize = 2;
const CLEAR: &str = "clear";
const ANY_INTERFACE: &str = "Any interface";

/// Title, what it means, and the width
const COLUMNS: [(&str, &str, f32); 12] = [
    ("Pin", "The number of the pin", 36.0),
    ("Port", "The pin's name in the symbol", 78.0),
    ("Net", "The net the pin is on", 120.0),
    (
        "Function",
        "What the pin is used for: chosen in the schematic, or with a ? when only names tell it",
        104.0,
    ),
    (
        "Direction",
        "Which way the signal goes, seen from the controller",
        60.0,
    ),
    (
        "At reset",
        "The level from power-up until the firmware sets the pin, and what the hardware reads there",
        96.0,
    ),
    (
        "ROM bootloader",
        "What the bootloader in ROM does with the pin while it looks for a host",
        124.0,
    ),
    (
        "Pull inside",
        "A pull inside the controller that is on without firmware",
        68.0,
    ),
    ("Pull outside", "The resistors that hold the net", 126.0),
    (
        "Supply",
        "The voltage of the supply that the pin's levels refer to",
        64.0,
    ),
    (
        "Connected to",
        "The pins the signal ends at, over the resistors and buffers on its way",
        196.0,
    ),
    ("Findings", "The checks that say something of the pin", 0.0),
];

/// What the table keeps between frames, none of it saved
#[derive(Default)]
pub(super) struct Table {
    shown: Shown<Mcus, (usize, PinFilter)>,
    follow_controller: draw::Follow,
    follow_pin: draw::Follow,
}

/// What of the view is saved with the layout
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Choice {
    pub filter: PinFilter,
    pub folded: BTreeSet<Group>,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice {
            filter: PinFilter::default(),
            folded: BTreeSet::from([Group::Supply]),
        }
    }
}

/// The place of the controller shown: the page's one, or the first when the page has none. `None` when the page's
/// one is gone: the pins of another would show under its name.
pub(super) fn place(mcus: &Mcus, on_page: Option<&McuFilter>) -> Option<usize> {
    let mut controllers = mcus.controllers.iter();
    match on_page {
        Some(filter) => controllers.position(|c| c.part.item == filter.0.item),
        None => controllers.next().map(|_| 0),
    }
}

/// A row of the table
enum Line {
    Heading {
        group: Group,
        pins: usize,
    },
    /// By its place among the controller's pins
    Pin(usize),
}

impl Table {
    /// Shows the controller that was selected, or one of whose pins was, in another view
    pub(super) fn follow(
        &mut self,
        focus: &Focus,
        mcus: &Mcus,
        page: Filtered<'_, McuFilter>,
        out: &mut Vec<Request>,
    ) {
        let is_shown = |c: &Controller| {
            let is_pin = |p: &PinRow| focus.selection.contains(&p.pin.item);
            focus.selection.contains(&c.part.item) || c.pins.iter().any(is_pin)
        };
        let selected = || mcus.controllers.iter().position(is_shown);
        if let Some(at) = self.follow_controller.row(focus, selected)
            && place(mcus, page.current) != Some(at)
        {
            out.push(show_controller(page, &mcus.controllers[at]));
        }
    }

    /// Stays where it is after a click of its own ([`draw::Follow::own`])
    pub(super) fn own(&mut self, requests: &[Request]) {
        self.follow_controller.own(requests);
        self.follow_pin.own(requests);
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (focus, page): (&Focus, Filtered<'_, McuFilter>),
        mcus: &Arc<Mcus>,
        choice: &mut Choice,
        out: &mut Vec<Request>,
    ) {
        for note in &mcus.notes {
            ve_theme::props::notice(ui, Tone::Warn, note);
        }
        let place = place(mcus, page.current);
        if let (None, Some(filter)) = (place, page.current) {
            controllers(ui, (focus, page), mcus, None, out);
            let clear = EmptyAction::new(CLEAR, "Clear the filter", "Show the first controller");
            let shown = EmptyState::new(gone(filter)).action(clear).show(ui);
            if shown.clicked.is_some() {
                page.clear(out);
            }
            return;
        }
        let Some(place) = place else {
            let _nothing_to_click = EmptyState::new("No controllers")
                .text("The boards in scope have no fitted MCU, SoC or FPGA.")
                .show(ui);
            return;
        };
        controllers(ui, (focus, page), mcus, Some(place), out);
        let controller = &mcus.controllers[place];
        conflicts(ui, focus, controller, out);
        let key = (place, choice.filter.clone());
        let shown = self.shown.rows(mcus, &key, |mcus, (place, filter)| {
            filter.rows(&mcus.controllers[*place].pins)
        });
        if shown.is_empty() {
            return none_left(ui, &mut choice.filter);
        }
        let is_filtered = choice.filter != PinFilter::default();
        let lines = lines(&controller.pins, shown, &choice.folded, is_filtered);
        let at = || {
            lines.iter().position(|line| match line {
                Line::Pin(i) => focus.selects(&controller.pins[*i].items()),
                Line::Heading { .. } => false,
            })
        };
        let scroll_to = self.follow_pin.row(focus, at);
        let mut folds = Vec::new();
        ScrollArea::horizontal().show(ui, |ui| {
            ui.set_min_width(TABLE_WIDTH.max(ui.available_width()));
            // The column lines would cross the headings of the groups; under the pointer they show
            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::NONE;
            let mut table = TableBuilder::new(ui)
                .striped(true)
                .auto_shrink(false)
                .cell_layout(Layout::left_to_right(Align::Min));
            for (_, _, width) in COLUMNS {
                table = table.column(match width {
                    0.0 => Column::remainder().at_least(64.0).clip(true),
                    _ => Column::initial(width)
                        .at_least(36.0)
                        .clip(true)
                        .resizable(true),
                });
            }
            if let Some(row) = scroll_to {
                table = table.scroll_to_row(row, None);
            }
            table
                .header(HEADER_HEIGHT, |mut header| {
                    for (title, help, _) in COLUMNS {
                        header.col(|ui| {
                            ui.muted_label(title).on_hover_text(help);
                        });
                    }
                })
                .body(|body| {
                    let heights: Vec<f32> = lines
                        .iter()
                        .map(|line| height(line, &controller.pins))
                        .collect();
                    rows(body, &heights, |row| match &lines[row.index()] {
                        Line::Heading { group, pins } => {
                            let is_open = is_filtered || !choice.folded.contains(group);
                            if heading(row, *group, *pins, is_open) && !is_filtered {
                                folds.push(*group);
                            }
                        }
                        Line::Pin(i) => pin_row(row, focus, &controller.pins[*i], out),
                    });
                });
        });
        for group in folds {
            if !choice.folded.remove(&group) {
                choice.folded.insert(group);
            }
        }
    }
}

/// The filters and, from `right`, what stands after them; `shown` is the controller shown
pub(super) fn toolbar(
    ui: &mut Ui,
    choice: &mut Choice,
    shown: Option<&Controller>,
    right: impl FnOnce(&mut Ui),
) {
    ui.horizontal_wrapped(|ui| {
        let size = egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y);
        ui.allocate_ui(size, |ui| {
            filter_field(ui, &mut choice.filter.text, "Filter by pin, net or part");
        });
        ui.check(&mut choice.filter.free_only, "Free pins")
            .on_hover_text("Show the pins with nothing connected");
        let why_none = match shown {
            Some(_) => "No pin is known to be used by an interface",
            None => "No controller is shown",
        };
        let interfaces = shown.map_or(&[][..], |c| c.interfaces.as_slice());
        let interface = &mut choice.filter.interface;
        // Another controller may not have the interface: then every pin shows, not none
        if shown.is_some() && interface.as_ref().is_some_and(|i| !interfaces.contains(i)) {
            *interface = None;
        }
        ui.add_enabled_ui(!interfaces.is_empty(), |ui| {
            let text = interface.as_deref().unwrap_or(ANY_INTERFACE).to_owned();
            let combo = ComboBox::from_id_salt("interface").selected_text(text);
            let shown = combo.show_ui(ui, |ui| {
                ui.selectable_value(interface, None, ANY_INTERFACE);
                for name in interfaces {
                    ui.selectable_value(interface, Some(name.clone()), name);
                }
            });
            shown
                .response
                .on_hover_text("Show the pins of one interface")
                .on_disabled_hover_text(why_none);
        });
        right(ui);
    });
}

/// Asks for the pins of `controller`, in every view of the page
fn show_controller(page: Filtered<'_, McuFilter>, controller: &Controller) -> Request {
    let filter = McuFilter(controller.part.clone());
    Request::Filter(page.scope.clone(), filter.into())
}

/// The controllers side by side; a click shows and selects one
fn controllers(
    ui: &mut Ui,
    (focus, page): (&Focus, Filtered<'_, McuFilter>),
    mcus: &Mcus,
    place: Option<usize>,
    out: &mut Vec<Request>,
) {
    ui.horizontal_wrapped(|ui| {
        for (i, c) in mcus.controllers.iter().enumerate() {
            let value = c.value.as_deref().unwrap_or("no value");
            let text = format!("{} {value}", c.part.name);
            let is_shown = place == Some(i);
            let text = match is_shown {
                true => RichText::new(text).strong(),
                false => RichText::new(text),
            };
            let response = ui.selectable_label(is_shown, text).on_hover_text(format!(
                "Show the pins of {} in {}",
                c.part.name, c.part.item.project
            ));
            let items = std::slice::from_ref(&c.part.item);
            if focus.hovers(items) {
                response.clone().highlight();
            }
            if response.hovered() {
                out.push(Request::Hover(items.to_vec()));
            }
            if response.clicked() {
                out.push(show_controller(page, c));
                out.push(Request::Select(items.to_vec()));
            }
        }
    });
}

/// What stops a pin from doing its job, over the table
fn conflicts(ui: &mut Ui, focus: &Focus, c: &Controller, out: &mut Vec<Request>) {
    if let Some(why) = &c.not_known {
        let text = match c.conflicts.is_empty() {
            true => "Conflicts are not known",
            false => "There may be more conflicts",
        };
        ui.muted_label(text).on_hover_text(why);
    } else if c.conflicts.is_empty() {
        ui.muted_label("No conflicts")
            .on_hover_text("The checks of boot pins and pin functions found nothing wrong");
    }
    if c.conflicts.is_empty() {
        return;
    }
    let height = ui.available_height() * CONFLICTS_SHARE;
    ScrollArea::vertical()
        .id_salt("conflicts")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for conflict in &c.conflicts {
                conflict_line(ui, focus, conflict, out);
            }
        });
    ui.add_space(4.0);
}

fn conflict_line(ui: &mut Ui, focus: &Focus, conflict: &Conflict, out: &mut Vec<Request>) {
    ui.horizontal_top(|ui| {
        finding_badge(ui, &[&conflict.finding]);
        for pin in &conflict.pins {
            draw::name(ui, focus, pin, &[], out);
        }
        let text = Label::new(&conflict.finding.message).wrap();
        let response = ui.add(text);
        if let Some(fix) = &conflict.finding.fix {
            response.on_hover_text(fix);
        }
    });
}

/// The findings of each check, one badge for all of a check
fn by_check(findings: &[PinFinding]) -> Vec<Vec<&PinFinding>> {
    let mut out: Vec<Vec<&PinFinding>> = Vec::new();
    for finding in findings {
        match out.iter_mut().find(|same| same[0].check == finding.check) {
            Some(same) => same.push(finding),
            None => out.push(vec![finding]),
        }
    }
    out.sort_by_key(|same| same[0].severity);
    out
}

/// The badge of findings of one check, with what each says on hover
fn finding_badge(ui: &mut Ui, findings: &[&PinFinding]) {
    let Some(first) = findings.first() else {
        return;
    };
    let tone = match first.severity {
        Severity::Error => Tone::Crit,
        Severity::Warning => Tone::Warn,
        Severity::Suggestion | Severity::Info => Tone::Neutral,
    };
    let texts = findings.iter().map(|f| match &f.fix {
        Some(fix) => format!("{}\n{fix}", f.message),
        None => f.message.clone(),
    });
    ui.badge(&first.check, tone, texts.collect::<Vec<_>>().join("\n\n"));
}

/// The rows with a heading over each group; a folded group has only its heading
fn lines(
    pins: &[PinRow],
    shown: &[usize],
    folded: &BTreeSet<Group>,
    is_filtered: bool,
) -> Vec<Line> {
    let mut out = Vec::new();
    for of_group in shown.chunk_by(|a, b| pins[*a].group == pins[*b].group) {
        let group = pins[of_group[0]].group;
        out.push(Line::Heading {
            group,
            pins: of_group.len(),
        });
        if is_filtered || !folded.contains(&group) {
            out.extend(of_group.iter().map(|i| Line::Pin(*i)));
        }
    }
    out
}

fn height(line: &Line, pins: &[PinRow]) -> f32 {
    let count = match line {
        Line::Heading { .. } => 1,
        Line::Pin(i) => {
            let p = &pins[*i];
            let far = p.far.iter().map(|f| 1 + usize::from(!f.through.is_empty()));
            let badges = by_check(&p.findings).len().div_ceil(BADGES_PER_LINE);
            let cells = [far.sum(), p.pulls_outside.len(), badges, 1 + p.roles.len()];
            cells.into_iter().max().unwrap_or(1)
        }
    };
    LINE_HEIGHT * count as f32 + 2.0 * ROW_PADDING
}

fn rows(body: TableBody<'_>, heights: &[f32], mut add: impl FnMut(&mut TableRow<'_, '_>)) {
    body.heterogeneous_rows(heights.iter().copied(), |mut row| add(&mut row));
}

/// The heading of a group over the whole row; whether it was clicked
fn heading(row: &mut TableRow<'_, '_>, group: Group, pins: usize, is_open: bool) -> bool {
    let (title, help) = match group {
        Group::Conflict => ("Conflicts", "Pins that a finding above is about"),
        Group::Reset => (
            "Reset, boot and debug",
            "Pins the hardware reads or drives before the firmware runs",
        ),
        Group::Used => ("In use", "Pins with something connected"),
        Group::Free => ("Free", "Pins with nothing connected"),
        Group::Supply => (
            "Supply",
            "Supplies, grounds and other pins that carry no signal",
        ),
    };
    let arrow = if is_open { "⏷" } else { "⏵" };
    let mut left = None;
    let mut is_clicked = false;
    for i in 0..COLUMNS.len() {
        let (rect, _) = row.col(|ui| {
            left.get_or_insert(ui.max_rect().left());
            if i + 1 < COLUMNS.len() {
                return;
            }
            // Drawn in the last cell, so that no later one paints over it
            let mut whole = ui.max_rect();
            whole.set_left(left.unwrap_or(whole.left()));
            let clip = ui.clip_rect();
            let clip = egui::Rect::from_x_y_ranges(whole.x_range(), clip.y_range());
            ui.scope_builder(UiBuilder::new().max_rect(whole), |ui| {
                ui.set_clip_rect(clip.intersect(ui.ctx().content_rect()));
                ui.horizontal_centered(|ui| {
                    let text = RichText::new(format!("{arrow} {title} ({pins})")).strong();
                    let label = Label::new(text).sense(Sense::click());
                    let response = ui.add(label).on_hover_text(help);
                    is_clicked = response.clicked();
                });
            });
        });
        debug_assert!(rect.is_finite());
    }
    is_clicked
}

fn pin_row(row: &mut TableRow<'_, '_>, focus: &Focus, p: &PinRow, out: &mut Vec<Request>) {
    let items = p.items();
    row.set_selected(focus.selects(&items));
    row.set_hovered(focus.hovers(&items));
    let is_supply = p.group == Group::Supply;
    cell(row, |ui| {
        let mut pin = p.pin.clone();
        pin.name.clone_from(&p.number);
        line(ui, |ui| {
            draw::name(ui, focus, &pin, &[], out);
        });
    });
    cell(row, |ui| line(ui, |ui| port(ui, p)));
    cell(row, |ui| {
        line(ui, |ui| match &p.net {
            Some(net) => {
                draw::name(ui, focus, &net.net, &net.members, out);
            }
            None => {
                ui.muted_label("not connected");
            }
        });
    });
    // A supply pin has no signal to tell of
    let mut of_signal = |add: &dyn Fn(&mut Ui)| {
        cell(row, |ui| {
            if !is_supply {
                add(ui);
            }
        });
    };
    of_signal(&|ui| line(ui, |ui| told(ui, &p.function, |f| f.name.clone())));
    of_signal(&|ui| line(ui, |ui| told(ui, &p.direction, |d| d.name().to_owned())));
    of_signal(&|ui| {
        line(ui, |ui| told(ui, &p.reset, Clone::clone));
        for role in &p.roles {
            line(ui, |ui| {
                ui.add(Label::new(*role).truncate())
                    .on_hover_text("The hardware uses the pin as this before the firmware runs");
            });
        }
    });
    of_signal(&|ui| line(ui, |ui| rom(ui, &p.rom)));
    of_signal(&|ui| line(ui, |ui| told(ui, &p.pull_inside, Clone::clone)));
    cell(row, |ui| pulls_outside(ui, focus, p, out));
    cell(row, |ui| {
        let whose = p.supply_net.as_deref().unwrap_or(&p.port);
        line(ui, |ui| {
            draw::volts(ui, whose, p.volts.value, &p.volts.why);
        });
    });
    cell(row, |ui| {
        if p.far.is_empty() && !is_supply && !p.is_free {
            line(ui, |ui| {
                ui.muted_label("none")
                    .on_hover_text("No IC, connector, LED, switch or transistor is at its end");
            });
        }
        for end in &p.far {
            far_end(ui, focus, end, out);
        }
    });
    cell(row, |ui| {
        for badges in by_check(&p.findings).chunks(BADGES_PER_LINE) {
            line(ui, |ui| {
                for findings in badges {
                    finding_badge(ui, findings);
                }
            });
        }
    });
}

fn port(ui: &mut Ui, p: &PinRow) {
    let port = ui.add(Label::new(&p.port).truncate());
    if let Some(alternates) = p.alternates.as_ref().filter(|a| !a.is_empty()) {
        port.on_hover_text(format!("Can be {}", alternates.join(", ")));
    }
}

fn cell(row: &mut TableRow<'_, '_>, add: impl FnOnce(&mut Ui)) {
    row.col(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.spacing_mut().interact_size.y = LINE_HEIGHT;
        ui.vertical(add);
    });
}

/// One line of a cell, as high in every column
fn line(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        add(ui);
    });
}

/// A value, with a `?` when it is a guess, or a dash; what says it is on hover
fn told<T>(ui: &mut Ui, told: &Told<T>, show: impl Fn(&T) -> String) {
    match &told.value {
        None => {
            draw::text_or_dash(ui, None, &told.why);
        }
        Some(value) => {
            let text = show(value);
            let (text, help) = match told.is_guess {
                true => (format!("{text}?"), format!("A guess. {}", told.why)),
                false => (text, told.why.clone()),
            };
            ui.add(Label::new(text).truncate().show_tooltip_when_elided(false))
                .on_hover_text(help);
        }
    }
}

fn rom(ui: &mut Ui, use_: &Told<String>) {
    match use_.value.as_deref() {
        Some(super::rom::NOT_USED) => {
            ui.muted_label(super::rom::NOT_USED)
                .on_hover_text(&use_.why);
        }
        _ => told(ui, use_, Clone::clone),
    }
}

fn pulls_outside(ui: &mut Ui, focus: &Focus, p: &PinRow, out: &mut Vec<Request>) {
    if p.group == Group::Supply {
        return;
    }
    if p.pulls_outside.is_empty() {
        line(ui, |ui| {
            ui.muted_label("none")
                .on_hover_text("No resistor holds the net");
        });
    }
    for pull in &p.pulls_outside {
        line(ui, |ui| {
            let ohms = pull.ohms.as_deref().unwrap_or("—");
            ui.label(format!("{} {ohms}", pull.side))
                .on_hover_text(format!("To {}", pull.to));
            draw::name(ui, focus, &pull.part, &[], out);
        });
    }
}

/// The far pin, and under it the parts the signal passes on the way
fn far_end(ui: &mut Ui, focus: &Focus, end: &FarEnd, out: &mut Vec<Request>) {
    let muted = |ui: &mut Ui, text: String| {
        let color = ui.tokens().colors.text_muted;
        ui.add(Label::new(RichText::new(text).color(color)).truncate());
    };
    line(ui, |ui| {
        draw::name(ui, focus, &end.pin, &[], out);
        let part = end.part.as_ref().map(|p| format!("({p})"));
        let about: Vec<String> = end.signal.iter().cloned().chain(part).collect();
        muted(ui, about.join(" "));
    });
    if !end.through.is_empty() {
        line(ui, |ui| {
            muted(ui, format!("through {}", end.through.join(", ")))
        });
    }
}

fn none_left(ui: &mut Ui, filter: &mut PinFilter) {
    let clear = EmptyAction::new(CLEAR, "Clear the filter", "Show every pin again");
    let shown = EmptyState::new("No pin matches the filter")
        .action(clear)
        .show(ui);
    if shown.clicked.is_some() {
        *filter = PinFilter::default();
    }
}
