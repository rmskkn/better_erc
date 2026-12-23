//! The pieces the details of every kind of item are drawn from.

use super::query::Statement;
use super::source::Source;
use crate::draw;
use crate::session::{Focus, Request};
use crate::summary::{count, counts_in_words};
use better_erc::analysis::power_tree::Span;
use better_erc::checks::{Confidence, Severity};
use better_erc::workspace::query::{FindingRow, Named, Supply};
use egui::{Align, Label, Layout, Rect, Response, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ve_theme::props::{Facts, FactsUi, SubPane, notice};
use ve_theme::{Tone, UiExt};

pub(super) const NOT_WRITTEN: &str = "The design does not say";
pub(super) const NO_NAME: &str = "The symbol gives the pin no name";
/// The room at the right of a row for a supply or a voltage
const RIGHT: f32 = 74.0;
const LINE: f32 = 20.0;

/// The name of the item, and what kind of item it is
pub(super) fn title(ui: &mut Ui, name: &str, kind: &str, about: &str) {
    ui.section_header(name, format!("The selected {kind}"));
    if about.is_empty() {
        ui.muted_label(kind);
    } else {
        ui.muted_label(format!("{kind} · {about}"));
    }
}

/// A box with a list in it, its title with how many there are
pub(super) fn list(title: &str, count: usize, help: &str) -> SubPane<'static> {
    SubPane::new(format!("{title} ({count})"))
        .id_salt(title.to_owned())
        .tooltip(help.to_owned())
}

/// The facts of the item, each beside its name
pub(super) fn facts(ui: &mut Ui, add: impl FnOnce(&mut FactsUi<'_>)) {
    Facts::new("facts").show(ui, add);
}

/// A text with where it comes from after it, or a dash with the reason
pub(super) fn text_from(ui: &mut Ui, text: Option<&str>, why_none: &str, from: Option<&Source>) {
    ui.vertical(|ui| {
        draw::text_or_dash(ui, text, why_none);
        if let (Some(_), Some(from)) = (text, from) {
            source(ui, from);
        }
    });
}

/// Where a value comes from
pub(super) fn source(ui: &mut Ui, source: &Source) {
    let is_read_back = source.is_estimate && source.words.starts_with("from");
    let text = match is_read_back {
        true => format!("{}, an estimate", source.words),
        false => source.words.clone(),
    };
    ui.muted_label(text)
        .on_hover_text(match source.detail.as_str() {
            "" => "Where the value comes from",
            detail => detail,
        });
}

/// A span of volts: `3.3 V`, or `3.2 to 3.4 V` around it
pub(super) fn span_words(span: Span) -> String {
    let nominal = volts_words(span.nominal);
    let is_exact = short(span.min) == short(span.max);
    match is_exact {
        true => nominal,
        false => format!("{nominal} ({} to {} V)", short(span.min), short(span.max)),
    }
}

pub(super) fn volts_words(volts: f64) -> String {
    format!("{} V", short(volts))
}

fn short(volts: f64) -> String {
    let text = format!("{volts:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// What states a voltage, with the part or rail it is about
pub(super) fn stated_by(ui: &mut Ui, focus: &Focus, s: &Statement, out: &mut Vec<Request>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ui.tokens().space.s;
        let mut text = format!("from {}", s.by);
        if s.source.is_estimate {
            text.push_str(", an estimate");
        }
        let hover = match s.source.detail.as_str() {
            "" => "What states the voltage",
            detail => detail,
        };
        ui.muted_label(text).on_hover_text(hover);
        if let Some(item) = &s.item {
            draw::name(ui, focus, item, &[], out);
        }
    });
}

/// The hover text of a voltage: what states it
pub(super) fn said_by(s: &Statement) -> String {
    let item = s.item.as_ref().map_or("", |i| i.name.as_str());
    format!("{} from {} {item}", span_words(s.span), s.by)
        .trim_end()
        .to_owned()
}

/// Whether it has its supply, with the reason and the items it comes from
pub(super) fn supply(
    ui: &mut Ui,
    focus: &Focus,
    supply: Option<&Supply>,
    why_none: &str,
    out: &mut Vec<Request>,
) {
    if supply.is_none() {
        draw::text_or_dash(ui, None, why_none);
        return;
    }
    ui.vertical(|ui| {
        draw::supply(ui, supply);
        if let Some(Supply::Off { reason, causes } | Supply::Unknown { reason, causes }) = supply {
            ui.add(Label::new(reason).wrap());
            for cause in causes {
                draw::name(ui, focus, cause, &[], out);
            }
        }
    });
}

/// A row of `lines` lines in a list: `left` in the room that `right` leaves. One out of sight takes its room only.
pub(super) fn row(
    ui: &mut Ui,
    lines: usize,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui),
) {
    let height = LINE * lines as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let split = (rect.right() - RIGHT).max(rect.left());
    let at_right = Rect::from_min_max(pos2(split, rect.top()), rect.max);
    let at_left = Rect::from_min_max(rect.min, pos2(split, rect.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(at_right));
    child.spacing_mut().item_spacing.y = 0.0;
    child.with_layout(Layout::top_down(Align::Max), right);
    let mut child = ui.new_child(UiBuilder::new().max_rect(at_left));
    child.spacing_mut().item_spacing.y = 0.0;
    left(&mut child);
}

/// The findings about the item, worst first
pub(super) fn findings(
    ui: &mut Ui,
    focus: &Focus,
    found: &Result<Vec<FindingRow>, String>,
    out: &mut Vec<Request>,
) {
    let rows = match found {
        Ok(rows) => rows,
        Err(error) => {
            notice(ui, Tone::Warn, format!("The checks could not run: {error}"));
            return;
        }
    };
    let help = "What the checks found about it, without what is waived";
    let mut pane = list("Findings", rows.len(), help);
    if !rows.is_empty() {
        pane = pane.summary(counts_in_words(&count(rows)));
    }
    pane.show(ui, |ui| {
        if rows.is_empty() {
            ui.muted_label("The checks found nothing about it.");
        }
        for (i, row) in rows.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            finding(ui, focus, row, out);
        }
    });
}

fn finding(ui: &mut Ui, focus: &Focus, row: &FindingRow, out: &mut Vec<Request>) {
    let tone = match row.severity {
        Severity::Error => Tone::Crit,
        Severity::Warning => Tone::Warn,
        Severity::Suggestion | Severity::Info => Tone::Neutral,
    };
    ui.horizontal_wrapped(|ui| {
        ui.badge(row.severity.name(), tone, row.title.as_str());
        ui.monospace(&row.check).on_hover_text(&row.title);
        if row.confidence == Confidence::Candidate {
            let help = "The check cannot decide it: a person has to look";
            ui.badge("to judge", Tone::Neutral, help);
        }
    });
    ui.add(Label::new(&row.message).wrap());
    if let Some(fix) = &row.fix {
        ui.muted_label(fix).on_hover_text("What would fix it");
    }
    ui.horizontal_wrapped(|ui| {
        for named in &row.subjects {
            draw::name(ui, focus, named, &[], out);
        }
    });
}

/// A muted text, cut to the room it has
pub(super) fn muted_cut(ui: &mut Ui, text: &str) -> Response {
    let muted = ui.tokens().colors.text_muted;
    ui.add(Label::new(RichText::new(text).color(muted)).truncate())
}

/// The name of an item to click, or a dash with the reason
pub(super) fn name_or_dash(
    ui: &mut Ui,
    focus: &Focus,
    named: Option<&Named>,
    why_none: &str,
    out: &mut Vec<Request>,
) {
    match named {
        Some(named) => draw::name(ui, focus, named, &[], out),
        None => draw::text_or_dash(ui, None, why_none),
    };
}

/// The room between the facts and the lists
pub(super) fn gap(ui: &mut Ui) {
    let room = ui.tokens().space.m;
    ui.add_space(room);
}
