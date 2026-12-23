//! The right panel: what is selected, with its pins, nets and findings, and what each value comes from.

use super::{count, counts_in_words};
use crate::draw;
use crate::session::{Focus, Query, Reply, Request, Session};
use better_erc::checks::Severity;
use better_erc::workspace::query::{
    FindingRow, Named, NetDetail, NetPin, PartDetail, PartPin, Supply,
};
use better_erc::workspace::{FindingFilter, GroupBy, Item, ItemRef, Scope, Selection};
use egui::{Grid, Ui};
use std::sync::Arc;
use ve_theme::loading::SkeletonRows;
use ve_theme::props::notice;
use ve_theme::{EmptyState, Tone, UiExt};

const SKELETON_ROWS: usize = 6;
const NOT_WRITTEN: &str = "The design does not say";

/// The details of the selected items
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DetailQuery(Vec<ItemRef>);

#[derive(Debug)]
struct Detail {
    item: ItemRef,
    what: What,
    findings: Vec<FindingRow>,
}

#[derive(Debug)]
enum What {
    Net(NetDetail),
    Part(PartDetail),
    Pin(PartPin, Named),
    /// An item without details of its own, by its name
    Other(String),
    /// The design has it no more
    Gone,
}

impl Query for DetailQuery {
    type Answer = Vec<Detail>;

    fn run(&self, on: &Selection) -> Vec<Detail> {
        let mut out: Vec<Detail> = Vec::new();
        for item in &self.0 {
            // A net is selected with its members on every board, and shows once
            let has_it = |d: &Detail| match &d.what {
                What::Net(net) => net.row.members.contains(item),
                _ => false,
            };
            if out.iter().any(has_it) {
                continue;
            }
            let filter = FindingFilter {
                item: Some(item.clone()),
                ..FindingFilter::default()
            };
            let groups = on.findings(&filter, GroupBy::Severity);
            out.push(Detail {
                item: item.clone(),
                what: what(on, item),
                findings: groups.into_iter().flat_map(|g| g.findings).collect(),
            });
        }
        out
    }
}

fn what(on: &Selection, item: &ItemRef) -> What {
    let is_there = |s: &better_erc::workspace::query::Selected| {
        s.snapshot.project == item.project && s.snapshot.resolve(item).is_some()
    };
    let found = match &item.item {
        Item::Net(_) => on.net(item).map(What::Net),
        Item::Part(_) => on.part(item).map(What::Part),
        Item::Pin { part, .. } => {
            let part = ItemRef {
                item: Item::Part(part.clone()),
                ..item.clone()
            };
            on.part(&part).and_then(|detail| {
                let pin = detail.pins.into_iter().find(|p| p.item == *item)?;
                Some(What::Pin(pin, detail.row.part))
            })
        }
        _ if on.projects.iter().any(is_there) => Some(What::Other(item.to_string())),
        _ => None,
    };
    found.unwrap_or(What::Gone)
}

/// The right panel
#[derive(Debug, Default)]
pub(crate) struct Inspector {
    last: Option<Arc<Vec<Detail>>>,
}

impl Inspector {
    pub(crate) fn show(&mut self, ui: &mut Ui, session: &Session) {
        let focus = session.focus();
        if focus.selection.is_empty() {
            self.last = None;
            let _nothing_to_click = EmptyState::new("Nothing is selected")
                .text("Click the name of a part, a pin or a net in any view.")
                .show(ui);
            return;
        }
        let query = DetailQuery(focus.selection.iter().cloned().collect());
        let details = session
            .ask(&Scope::Workspace, &query)
            .or_last(&mut self.last);
        let mut out = Vec::new();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| show_details(ui, &focus, &details, &mut out));
        session.apply(out);
    }
}

fn show_details(ui: &mut Ui, focus: &Focus, details: &Reply<Vec<Detail>>, out: &mut Vec<Request>) {
    if let Some(error) = &details.error {
        notice(ui, Tone::Crit, error.as_str());
    }
    let Some(shown) = &details.value else {
        if details.pending {
            ui.add(SkeletonRows::new(SKELETON_ROWS).waiting_for("Reading the selected items"));
        }
        return;
    };
    for detail in shown.iter() {
        ui.push_id(&detail.item, |ui| match &detail.what {
            What::Net(net) => net_detail(ui, focus, net, out),
            What::Part(part) => part_detail(ui, focus, part, out),
            What::Pin(pin, part) => pin_detail(ui, focus, pin, part, out),
            What::Other(name) => {
                ui.section_header(name.as_str(), "The selected item");
            }
            What::Gone => {
                ui.section_header(detail.item.to_string(), "The selected item");
                ui.muted_label("The design has this item no more.");
            }
        });
        if !matches!(detail.what, What::Gone) {
            findings(ui, focus, &detail.findings, out);
        }
    }
}

fn net_detail(ui: &mut Ui, focus: &Focus, net: &NetDetail, out: &mut Vec<Request>) {
    let row = &net.row;
    ui.section_header(row.net.name.as_str(), "The selected net");
    Grid::new("facts").num_columns(2).show(ui, |ui| {
        fact(ui, "Voltage", |ui| {
            if draw::net_volts(ui, row).is_none() {
                draw::text_or_dash(ui, None, "A signal has no nominal voltage");
            }
            if let Some(from) = &row.volts_from {
                ui.muted_label(format!("from {from}")).on_hover_text(
                    "What states the voltage: the schematic, the project file or a converter",
                );
            }
        });
        supply_fact(ui, focus, row.supply.as_ref(), out);
        fact(ui, "Class", |ui| {
            draw::text_or_dash(ui, row.class.as_deref(), NOT_WRITTEN);
        });
    });
    ui.section_header(format!("Pins ({})", net.pins.len()), "The pins on the net");
    Grid::new("pins")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for pin in &net.pins {
                net_pin(ui, focus, pin, out);
                ui.end_row();
            }
        });
}

fn net_pin(ui: &mut Ui, focus: &Focus, pin: &NetPin, out: &mut Vec<Request>) {
    draw::name(ui, focus, &pin.pin, &[], out);
    draw::text_or_dash(
        ui,
        pin.function.as_deref(),
        "The symbol gives the pin no name",
    );
    let about = [pin.class.as_deref(), pin.value.as_deref()];
    let about: Vec<&str> = about.into_iter().flatten().collect();
    let text = match pin.fitted {
        true => about.join(" "),
        false => format!("{} (not fitted)", about.join(" ")),
    };
    ui.muted_label(text)
        .on_hover_text("The part's class and value");
}

fn part_detail(ui: &mut Ui, focus: &Focus, part: &PartDetail, out: &mut Vec<Request>) {
    let row = &part.row;
    ui.section_header(row.part.name.as_str(), "The selected part");
    if !row.fitted {
        ui.badge(
            "not fitted",
            Tone::Neutral,
            "The checked variant leaves it out",
        );
    }
    Grid::new("facts").num_columns(2).show(ui, |ui| {
        fact(ui, "Value", |ui| {
            draw::text_or_dash(ui, row.value.as_deref(), NOT_WRITTEN);
        });
        fact(ui, "Class", |ui| {
            draw::text_or_dash(ui, row.class.as_deref(), "berc does not know what it is");
            ui.muted_label(format!("from {}", part.class_from))
                .on_hover_text("What says the class");
        });
        fact(ui, "Part number", |ui| {
            draw::text_or_dash(ui, row.mpn.as_deref(), NOT_WRITTEN);
        });
        fact(ui, "Footprint", |ui| {
            draw::text_or_dash(ui, row.footprint.as_deref(), NOT_WRITTEN);
        });
        fact(ui, "Symbol", |ui| {
            draw::text_or_dash(ui, Some(&part.symbol), NOT_WRITTEN);
        });
        supply_fact(ui, focus, row.supply.as_ref(), out);
        fact(ui, "Rails", |ui| {
            if row.rails.is_empty() {
                draw::text_or_dash(ui, None, "No rail that supplies it is known");
            }
            for rail in &row.rails {
                draw::name(ui, focus, rail, &[], out);
            }
        });
    });
    ui.section_header(
        format!("Pins ({})", part.pins.len()),
        "The part's pins and their nets",
    );
    Grid::new("pins")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for pin in &part.pins {
                draw::name(ui, focus, &named_pin(pin), &[], out);
                draw::text_or_dash(ui, pin.name.as_deref(), "The symbol gives the pin no name");
                pin_net(ui, focus, pin, out);
                ui.end_row();
            }
        });
}

fn pin_detail(ui: &mut Ui, focus: &Focus, pin: &PartPin, part: &Named, out: &mut Vec<Request>) {
    ui.section_header(format!("{}.{}", part.name, pin.number), "The selected pin");
    Grid::new("facts").num_columns(2).show(ui, |ui| {
        fact(ui, "Part", |ui| {
            draw::name(ui, focus, part, &[], out);
        });
        fact(ui, "Name", |ui| {
            draw::text_or_dash(ui, pin.name.as_deref(), "The symbol gives the pin no name");
        });
        fact(ui, "Function", |ui| {
            draw::text_or_dash(
                ui,
                pin.alt.as_deref(),
                "The schematic picks no alternate function",
            );
        });
        fact(ui, "Type", |ui| {
            draw::text_or_dash(ui, pin.etype.map(|t| t.name()), NOT_WRITTEN);
        });
        fact(ui, "Net", |ui| pin_net(ui, focus, pin, out));
        supply_fact(ui, focus, pin.supply.as_ref(), out);
    });
}

fn pin_net(ui: &mut Ui, focus: &Focus, pin: &PartPin, out: &mut Vec<Request>) {
    match &pin.net {
        Some(net) => {
            draw::name(ui, focus, net, &[], out);
        }
        None => {
            let why = match pin.no_connect {
                true => "Marked as not connected",
                false => "On no net",
            };
            draw::text_or_dash(ui, None, why);
        }
    }
}

fn named_pin(pin: &PartPin) -> Named {
    Named {
        item: pin.item.clone(),
        name: pin.number.clone(),
    }
}

/// Whether it has its supply, with the reason and the items it comes from
fn supply_fact(ui: &mut Ui, focus: &Focus, supply: Option<&Supply>, out: &mut Vec<Request>) {
    fact(ui, "Supply", |ui| {
        if supply.is_none() {
            draw::text_or_dash(ui, None, "It has no supply of its own to tell of");
        }
        draw::supply(ui, supply);
        if let Some(Supply::Off { reason, causes } | Supply::Unknown { reason, causes }) = supply {
            ui.vertical(|ui| {
                ui.label(reason);
                for cause in causes {
                    draw::name(ui, focus, cause, &[], out);
                }
            });
        }
    });
}

fn findings(ui: &mut Ui, focus: &Focus, rows: &[FindingRow], out: &mut Vec<Request>) {
    let header = format!("Findings: {}", counts_in_words(&count(rows)));
    ui.section_header(
        header,
        "What the checks found about it, without what is waived",
    );
    for row in rows {
        let tone = match row.severity {
            Severity::Error => Tone::Crit,
            Severity::Warning => Tone::Warn,
            Severity::Suggestion | Severity::Info => Tone::Neutral,
        };
        ui.horizontal_wrapped(|ui| {
            ui.badge(row.severity.name(), tone, row.title.as_str());
            ui.monospace(&row.check).on_hover_text(&row.title);
            for named in &row.subjects {
                draw::name(ui, focus, named, &[], out);
            }
        });
        ui.label(&row.message);
        if let Some(fix) = &row.fix {
            ui.muted_label(fix);
        }
        ui.add_space(ui.spacing().item_spacing.y);
    }
}

/// A row of the facts
fn fact(ui: &mut Ui, what: &str, value: impl FnOnce(&mut Ui)) {
    ui.muted_label(what);
    ui.horizontal(value);
    ui.end_row();
}
