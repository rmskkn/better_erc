//! The open item: its verdict to give, its interfaces, its findings and its pins.

use super::Act;
use super::form::{Draft, Form};
use super::interface::InterfaceDetail;
use super::query::{Finding, ItemDetail, What};
use crate::draw;
use crate::session::{Focus, Reply, Request};
use crate::summary::{count, counts_in_words};
use better_erc::checks::Severity;
use better_erc::workspace::query::{NetDetail, NetPin, PartDetail, PartPin};
use egui::{Align, Label, Layout, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use ve_theme::loading::SkeletonRows;
use ve_theme::props::{Facts, SubPane, notice};
use ve_theme::{Tone, UiExt};

const LINE: f32 = 20.0;
const SKELETON_ROWS: usize = 6;
/// Where the second and third column of the pins start, as shares of the width
const PIN_COLUMNS: [f32; 2] = [0.25, 0.6];

/// Draws the item and gives back what was clicked
pub(super) fn show(
    ui: &mut Ui,
    focus: &Focus,
    (form, detail): (Form<'_>, &Reply<ItemDetail>),
    draft: &mut Draft,
    out: &mut Vec<Request>,
) -> Option<Act> {
    let item = &form.row.item;
    let mut act = None;
    egui::ScrollArea::vertical()
        .id_salt(&item.item)
        .auto_shrink(false)
        .show(ui, |ui| {
            let t = ui.tokens();
            egui::Frame::new().inner_margin(t.space.m).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = t.space.s;
                ui.horizontal(|ui| {
                    let step = form.steps(ui);
                    act = act.or(step);
                    let help = format!("The {} to review", form.what.one());
                    ui.section_header(item.name.as_str(), help);
                });
                let given = form.show(ui, draft);
                act = act.or(given);
                ui.separator();
                match (&detail.value, &detail.error) {
                    (Some(detail), _) => about(ui, focus, detail, out),
                    (None, Some(error)) => {
                        notice(ui, Tone::Crit, format!("It cannot be shown: {error}"));
                    }
                    (None, None) => {
                        let waiting = format!("Loading {}", item.name);
                        ui.add(SkeletonRows::new(SKELETON_ROWS).waiting_for(waiting));
                    }
                }
            });
        });
    act
}

fn about(ui: &mut Ui, focus: &Focus, detail: &ItemDetail, out: &mut Vec<Request>) {
    match &detail.what {
        What::Net(net) => net_facts(ui, net),
        What::Part(part) => part_facts(ui, part),
        What::Gone => {
            notice(ui, Tone::Warn, "The design has it no more");
            return;
        }
    }
    interfaces(ui, focus, &detail.interfaces, out);
    findings(ui, focus, &detail.findings, out);
    match &detail.what {
        What::Net(net) => {
            let help = "The pins on the net, on every board it runs over";
            pins(ui, &net.pins, help, |cells, pin| {
                net_pin(cells, focus, pin, out);
            });
        }
        What::Part(part) => {
            let help = "The pins of the part with the net of each";
            pins(ui, &part.pins, help, |cells, pin| {
                part_pin(cells, focus, pin, out);
            });
        }
        What::Gone => {}
    }
}

fn net_facts(ui: &mut Ui, net: &NetDetail) {
    Facts::new("facts").show(ui, |f| {
        f.row("Voltage", |ui| {
            if draw::net_volts(ui, &net.row).is_none() {
                draw::text_or_dash(ui, None, "It is a signal, not a rail");
            }
        });
        f.row("Net class", |ui| {
            let why = "The design gives the net no class";
            draw::text_or_dash(ui, net.row.class.as_deref(), why);
        });
    });
}

fn part_facts(ui: &mut Ui, part: &PartDetail) {
    let row = &part.row;
    let facts = [
        ("Value", &row.value, "The schematic gives no value"),
        ("Class", &row.class, "berc does not know what it is"),
        (
            "Order code",
            &row.mpn,
            "No field of the part holds a manufacturer part number",
        ),
        (
            "Footprint",
            &row.footprint,
            "The schematic names no footprint",
        ),
    ];
    Facts::new("facts").show(ui, |f| {
        for (name, value, why) in facts {
            f.row(name, |ui| draw::text_or_dash(ui, value.as_deref(), why));
        }
        if !row.fitted {
            let help = "Left out in the checked variant";
            f.fact_tone("Fitted", "no", Tone::Off, help);
        }
    });
}

/// A box with a list in it, its title with how many there are
fn list(title: &str, count: usize, help: &str) -> SubPane<'static> {
    SubPane::new(format!("{title} ({count})"))
        .id_salt(title.to_owned())
        .tooltip(help.to_owned())
}

fn interfaces(ui: &mut Ui, focus: &Focus, all: &[InterfaceDetail], out: &mut Vec<Request>) {
    let help = "The buses it is on, with their lines, parts and pull-ups or termination";
    list("Interfaces", all.len(), help).show(ui, |ui| {
        if all.is_empty() {
            ui.muted_label("No interface was recognised on it.");
        }
        for (at, one) in all.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            interface(ui, focus, one, out);
        }
    });
}

fn interface(ui: &mut Ui, focus: &Focus, one: &InterfaceDetail, out: &mut Vec<Request>) {
    let title = match &one.name {
        Some(name) => format!("{} {name}", one.kind),
        None => one.kind.to_owned(),
    };
    ui.strong(title);
    for (signal, net) in &one.lines {
        ui.horizontal(|ui| {
            ui.muted_label(signal)
                .on_hover_text("What the line carries");
            draw::name(ui, focus, &net.named, &net.members, out);
        });
    }
    for (part, role) in &one.members {
        ui.horizontal(|ui| {
            draw::name(ui, focus, part, &[], out);
            ui.muted_label(*role)
                .on_hover_text("What the part is on the interface");
        });
    }
    let Some(ends) = &one.ends else { return };
    if ends.is_missing {
        notice(ui, Tone::Warn, ends.words.as_str());
        return;
    }
    ui.add(Label::new(&ends.words).wrap());
    let parts = ends.parts.iter();
    draw::names(ui, focus, parts.map(|p| (p, &[][..])), out);
}

fn findings(
    ui: &mut Ui,
    focus: &Focus,
    found: &Result<Vec<Finding>, String>,
    out: &mut Vec<Request>,
) {
    let all = match found {
        Ok(all) => all,
        Err(why) => {
            notice(ui, Tone::Warn, format!("The checks could not run: {why}"));
            return;
        }
    };
    let help = "What the checks found that names it, without what is waived";
    let mut pane = list("Findings", all.len(), help);
    if !all.is_empty() {
        pane = pane.summary(counts_in_words(&count(all.iter().map(|f| &f.row))));
    }
    pane.show(ui, |ui| {
        if all.is_empty() {
            ui.muted_label("The checks that ran found nothing about it.");
        }
        for (at, one) in all.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            finding(ui, focus, one, out);
        }
    });
}

fn finding(ui: &mut Ui, focus: &Focus, one: &Finding, out: &mut Vec<Request>) {
    let row = &one.row;
    let tone = match row.severity {
        Severity::Error => Tone::Crit,
        Severity::Warning => Tone::Warn,
        Severity::Suggestion | Severity::Info => Tone::Neutral,
    };
    ui.horizontal_wrapped(|ui| {
        ui.badge(row.severity.name(), tone, row.title.as_str());
        ui.monospace(&row.check).on_hover_text(&row.title);
        if one.is_to_judge {
            let help = "The check cannot decide it: a person has to look";
            ui.badge("to judge", Tone::Neutral, help);
        }
    });
    ui.add(Label::new(&row.message).wrap());
    if let Some(fix) = &row.fix {
        ui.muted_label(fix).on_hover_text("What would fix it");
    }
    let subjects = row.subjects.iter();
    draw::names(ui, focus, subjects.map(|s| (s, &[][..])), out);
}

fn pins<P>(ui: &mut Ui, all: &[P], help: &str, mut draw_pin: impl FnMut(&mut [Ui; 3], &P)) {
    list("Pins", all.len(), help).show(ui, |ui| {
        if all.is_empty() {
            ui.muted_label("It has no pins.");
        }
        for pin in all {
            if let Some(mut cells) = cells(ui) {
                draw_pin(&mut cells, pin);
            }
        }
    });
}

/// The three cells of a line; `None` for a line out of sight, which takes its room only
fn cells(ui: &mut Ui) -> Option<[Ui; 3]> {
    let size = vec2(ui.available_width(), LINE);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let gap = ui.tokens().space.s;
    let [second, third] = PIN_COLUMNS.map(|share| rect.left() + share * rect.width());
    let spans = [
        (rect.left(), second - gap),
        (second, third - gap),
        (third, rect.right()),
    ];
    Some(spans.map(|(left, right)| {
        let cell = Rect::from_min_max(pos2(left, rect.top()), pos2(right.max(left), rect.bottom()));
        let layout = Layout::left_to_right(Align::Center);
        ui.new_child(UiBuilder::new().max_rect(cell).layout(layout))
    }))
}

fn net_pin(
    [name, function, part]: &mut [Ui; 3],
    focus: &Focus,
    pin: &NetPin,
    out: &mut Vec<Request>,
) {
    draw::name(name, focus, &pin.pin, &[], out);
    let why = "The symbol gives the pin no name";
    draw::text_or_dash(function, pin.function.as_deref(), why);
    if !pin.fitted {
        let help = "The part is left out in the checked variant";
        part.badge("not fitted", Tone::Off, help);
    }
    let known: Vec<&str> = [&pin.class, &pin.value]
        .into_iter()
        .filter_map(|text| text.as_deref())
        .collect();
    let text = (!known.is_empty()).then(|| known.join(" "));
    let why = "The part has no value, and berc does not know what it is";
    draw::text_or_dash(part, text.as_deref(), why);
}

fn part_pin(
    [number, function, net]: &mut [Ui; 3],
    focus: &Focus,
    pin: &PartPin,
    out: &mut Vec<Request>,
) {
    draw::text_or_dash(number, Some(&pin.number), "");
    let name = pin.alt.as_deref().or(pin.name.as_deref());
    let why = "The symbol gives the pin no name";
    draw::text_or_dash(function, name, why);
    match &pin.net {
        Some(named) => draw::name(net, focus, named, &[], out),
        None => {
            let why = match pin.no_connect {
                true => "Marked as not connected",
                false => "On no net",
            };
            draw::text_or_dash(net, None, why)
        }
    };
}
