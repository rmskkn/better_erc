//! All I2C buses in a table: a line for each bus and, under it, one for each part on it.

use super::panel::BusesFilter;
use super::query::{Bus, BusPart, BusTree, Buses, Clash, CrossingKind};
use super::words;
use crate::draw::{self, Shown};
use crate::session::{Focus, Request};
use better_erc::Severity;
use better_erc::workspace::query::Named;
use egui::{Align, Layout, Ui};
use egui_extras::{Column, TableBuilder, TableRow};
use std::sync::Arc;
use ve_theme::{Tone, UiExt};

const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 18.0;

const COLUMNS: [(&str, &str); 6] = [
    (
        "Bus and its parts",
        "A bus, then what is on it; click a name to select it and to see its bus above",
    ),
    (
        "Address",
        "The 7-bit address of a device, or those that its straps leave possible",
    ),
    (
        "Pull-ups, or the part",
        "A bus's pull-up resistors with their value and rail; a part's value or class",
    ),
    ("Voltage", "The nominal voltage of the pull-ups' rail"),
    (
        "Supply",
        "Whether the pull-ups' rail, or the part, has its supply in the chosen power state",
    ),
    ("Board", "The boards of the bus, or the board of the part"),
];

/// A line of the table
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    tree: usize,
    bus: usize,
    line: Of,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    Bus,
    Part(usize),
    /// A connector that a link plugs into another board: the plug and the end
    Plug(usize, usize),
}

/// What the table keeps between frames, none of it saved
#[derive(Default)]
pub(super) struct Table {
    shown: ShownPlaces,
    follow: draw::Follow,
}

/// [`Shown`] gives places of rows; the lines here are made of nested ones
#[derive(Default)]
struct ShownPlaces {
    rows: Shown<Buses, (String, Option<BusesFilter>)>,
    lines: Vec<Place>,
    of: Option<Arc<Buses>>,
}

impl Table {
    /// Stays where it is after a click of its own ([`draw::Follow::own`])
    pub(super) fn own(&mut self, requests: &[Request]) {
        self.follow.own(requests);
    }

    /// The lines that show under the text and the page's filter; `false` when none is left
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        focus: &Focus,
        buses: &Arc<Buses>,
        (text, on_page): (&str, Option<&BusesFilter>),
        out: &mut Vec<Request>,
    ) -> bool {
        if !self
            .shown
            .of
            .as_ref()
            .is_some_and(|b| Arc::ptr_eq(b, buses))
        {
            self.shown.lines = lines(buses);
            self.shown.of = Some(buses.clone());
        }
        let all = &self.shown.lines;
        let key = (text.trim().to_lowercase(), on_page.cloned());
        let shown = (self.shown.rows).rows(buses, &key, |buses, (text, on_page)| {
            let bus = |i: &usize| &buses.trees[all[*i].tree].buses[all[*i].bus];
            let mut lines = matching(buses, all, text);
            lines.retain(|i| on_page.as_ref().is_none_or(|f| f.shows_bus(bus(i))));
            lines
        });
        if shown.is_empty() {
            return false;
        }
        let place = || {
            let is_selected = |i: &usize| is_selected(buses, all[*i], focus);
            shown.iter().position(is_selected)
        };
        let name = Column::initial(220.0).at_least(100.0).clip(true);
        let mut table = TableBuilder::new(ui)
            .striped(true)
            .auto_shrink(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(name.resizable(true))
            .column(
                Column::initial(230.0)
                    .at_least(80.0)
                    .clip(true)
                    .resizable(true),
            )
            .column(
                Column::initial(300.0)
                    .at_least(80.0)
                    .clip(true)
                    .resizable(true),
            )
            .column(Column::exact(80.0));
        table = match buses.is_linked() {
            true => table.column(Column::exact(56.0)),
            false => table.column(Column::remainder().at_least(56.0)),
        };
        // On one board the column would say the same in each line
        let columns = match buses.is_linked() {
            true => &COLUMNS[..],
            false => &COLUMNS[..COLUMNS.len() - 1],
        };
        if buses.is_linked() {
            table = table.column(Column::remainder().at_least(60.0).clip(true));
        }
        if let Some(row) = self.follow.row(focus, place) {
            table = table.scroll_to_row(row, None);
        }
        table
            .header(ROW_HEIGHT, |mut header| {
                for &(title, help) in columns {
                    header.col(|ui| {
                        ui.muted_label(title).on_hover_text(help);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, shown.len(), |mut row| {
                    let at = all[shown[row.index()]];
                    row.set_selected(is_selected(buses, at, focus));
                    let bus = &buses.trees[at.tree].buses[at.bus];
                    match at.line {
                        Of::Bus => bus_line(&mut row, focus, bus, out),
                        Of::Part(i) => {
                            let tree = &buses.trees[at.tree];
                            part_line(&mut row, focus, (tree, at, &bus.parts[i]), out);
                        }
                        Of::Plug(i, end) => plug_line(&mut row, focus, bus, (i, end), out),
                    }
                    if buses.is_linked() {
                        let board = match at.line {
                            Of::Bus => bus.boards.join(", "),
                            Of::Part(i) => bus.parts[i].board.clone(),
                            Of::Plug(i, end) => bus.plugs[i].ends[end].board.clone(),
                        };
                        row.col(|ui| {
                            draw::text_or_dash(ui, Some(&board), "");
                        });
                    }
                });
            });
        true
    }
}

fn lines(buses: &Buses) -> Vec<Place> {
    let mut out = Vec::new();
    for (tree, t) in buses.trees.iter().enumerate() {
        for (bus, b) in t.buses.iter().enumerate() {
            let mut add = |line| out.push(Place { tree, bus, line });
            add(Of::Bus);
            (0..b.parts.len()).for_each(|i| add(Of::Part(i)));
            for i in 0..b.plugs.len() {
                add(Of::Plug(i, 0));
                add(Of::Plug(i, 1));
            }
        }
    }
    out
}

/// The places in `lines` that show: a bus whose name has the text with all its parts, else the parts that have it
/// under their bus
fn matching(buses: &Buses, lines: &[Place], text: &str) -> Vec<usize> {
    let has = |t: &str| t.to_lowercase().contains(text);
    let mut out = Vec::new();
    let mut bus_line = 0;
    let mut is_whole = false;
    for (i, at) in lines.iter().enumerate() {
        let bus = &buses.trees[at.tree].buses[at.bus];
        let shows = match at.line {
            Of::Bus => {
                bus_line = i;
                let row = &bus.row;
                is_whole = has(&row.name) || has(&row.scl.name) || has(&row.sda.name);
                is_whole
            }
            Of::Part(p) => {
                let part = &bus.parts[p];
                let address = part.node.device.as_ref().and_then(words::address);
                is_whole
                    || part.node.parts.iter().any(|n| has(&n.name))
                    || [&part.value, &part.class, &address]
                        .into_iter()
                        .flatten()
                        .any(|t| has(t))
            }
            Of::Plug(p, end) => is_whole || has(&bus.plugs[p].ends[end].part.name),
        };
        if shows {
            if at.line != Of::Bus && out.last().is_none_or(|last| *last < bus_line) {
                out.push(bus_line);
            }
            out.push(i);
        }
    }
    out
}

fn is_selected(buses: &Buses, at: Place, focus: &Focus) -> bool {
    let bus = &buses.trees[at.tree].buses[at.bus];
    match at.line {
        Of::Bus => focus.selects(&bus.lines),
        Of::Part(i) => {
            let mut parts = bus.parts[i].node.parts.iter();
            parts.any(|p| focus.selects(std::slice::from_ref(&p.item)))
        }
        Of::Plug(i, end) => focus.selects(std::slice::from_ref(&bus.plugs[i].ends[end].part.item)),
    }
}

fn bus_line(row: &mut TableRow<'_, '_>, focus: &Focus, bus: &Bus, out: &mut Vec<Request>) {
    row.col(|ui| {
        let named = Named {
            item: bus.row.scl.item.clone(),
            name: bus.row.name.clone(),
        };
        draw::name(ui, focus, &named, &bus.lines, out)
            .on_hover_text(format!("{}, {}", bus.row.scl.name, bus.row.sda.name));
    });
    row.col(|ui| {
        let devices = bus
            .parts
            .iter()
            .filter(|p| words::role(p).is_none() || words::is_addressed_switch(p))
            .count();
        ui.muted_label(match devices {
            1 => "1 device".to_owned(),
            n => format!("{n} devices"),
        });
        let clashes = bus.parts.iter().filter_map(|p| p.clash.as_ref());
        // An error before a warning
        if let Some(worst) = clashes.min_by_key(|c| c.severity != Severity::Error) {
            clash_badge(ui, worst);
        }
    });
    let pull_up = bus.row.pull_up.as_ref();
    row.col(|ui| {
        let Some(p) = pull_up else {
            draw::text_or_dash(ui, None, &words::no_pull_up(&bus.row));
            return;
        };
        let value = words::pull_up_value(p);
        draw::text_or_dash(ui, value.as_deref(), "The resistors have no value.");
        draw::name(ui, focus, &p.scl, &[], out);
        draw::name(ui, focus, &p.sda, &[], out);
        ui.muted_label("to");
        // Of a joined rail the name on its own board; all of them on hover
        let rail = Named {
            name: words::own_name(&p.rail).to_owned(),
            ..p.rail.clone()
        };
        draw::name(ui, focus, &rail, &[], out).on_hover_text(p.rail.name.as_str());
    });
    row.col(|ui| {
        if let Some(p) = pull_up {
            let why = "Neither the rail's name nor the project file nor a converter states it.";
            draw::volts(ui, &p.rail.name, p.volts, why);
        }
    });
    row.col(|ui| {
        if let Some(p) = pull_up {
            draw::supply(ui, p.supply.as_ref());
        }
    });
}

/// The buses that a part leads to from bus `here`, by name
fn others<'a>(tree: &'a BusTree, part: &'a BusPart, here: usize) -> Vec<&'a str> {
    let Some(crossing) = part.crossing.map(|i| &tree.crossings[i]) else {
        // Its other bus may be on no board in scope
        return part.node.other_side.as_deref().into_iter().collect();
    };
    // From a channel of a multiplexer it is the way back that counts, not the other channels
    let count = match (crossing.kind, crossing.sides.first()) {
        (CrossingKind::Multiplexer, Some(before)) if before.bus != here => 1,
        _ => crossing.sides.len(),
    };
    let sides = crossing.sides.iter().take(count).filter(|s| s.bus != here);
    sides.map(|s| tree.buses[s.bus].row.name.as_str()).collect()
}

fn part_line(
    row: &mut TableRow<'_, '_>,
    focus: &Focus,
    (tree, at, part): (&BusTree, Place, &BusPart),
    out: &mut Vec<Request>,
) {
    row.col(|ui| {
        ui.add_space(INDENT);
        for named in &part.node.parts {
            draw::name(ui, focus, named, &[], out);
        }
    });
    row.col(|ui| {
        match (words::role(part), &part.node.device) {
            (_, Some(device)) if words::address(device).is_some() => {
                let text = words::address(device).unwrap_or_default();
                ui.monospace(text)
                    .on_hover_text(words::address_help(device));
                if let Some(role) = words::role(part) {
                    ui.muted_label(role);
                }
            }
            (None, _) => {
                draw::text_or_dash(ui, None, words::NO_ADDRESS);
            }
            (Some(role), _) => {
                let others = others(tree, part, at.bus);
                let said = match &others[..] {
                    [] => role.to_owned(),
                    others => format!("{role}, to {}", others.join(", ")),
                };
                draw::text_or_dash(ui, Some(&said), "");
            }
        }
        if let Some(clash) = &part.clash {
            clash_badge(ui, clash);
        }
    });
    row.col(|ui| {
        let what = part.value.as_deref().or(part.class.as_deref());
        draw::text_or_dash(ui, what, "The schematic gives it no value.");
    });
    row.col(|_| {});
    row.col(|ui| {
        // Connectors, resistors and test points have no supply
        let is_powered =
            part.node.device.is_some() || words::role(part).is_none() || part.is_controller;
        if is_powered || part.supply.is_some() {
            match &part.supply {
                Some(supply) => draw::supply(ui, Some(supply)),
                None => draw::text_or_dash(ui, None, words::NO_SUPPLY),
            };
        }
    });
}

fn plug_line(
    row: &mut TableRow<'_, '_>,
    focus: &Focus,
    bus: &Bus,
    (plug, end): (usize, usize),
    out: &mut Vec<Request>,
) {
    let ends = &bus.plugs[plug].ends;
    let (here, far) = (&ends[end], &ends[1 - end]);
    row.col(|ui| {
        ui.add_space(INDENT);
        draw::name(ui, focus, &here.part, &[], out);
    });
    row.col(|ui| {
        draw::text_or_dash(ui, Some("connector"), "");
    });
    row.col(|ui| {
        ui.muted_label("plugged into");
        draw::name(ui, focus, &far.part, &[], out);
    });
    row.col(|_| {});
    row.col(|_| {});
}

fn clash_badge(ui: &mut Ui, clash: &Clash) {
    let tone = match clash.severity {
        Severity::Error => Tone::Crit,
        _ => Tone::Warn,
    };
    ui.badge("same address", tone, clash.message.as_str());
}
