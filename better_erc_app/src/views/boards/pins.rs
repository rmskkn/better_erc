//! The pins of one link: the ways to plug it, and which pin meets which.

use super::pins_clash;
use super::query::{Carries, End, Link, Net, Pin, PinRow, Verdict, Way};
use crate::draw::{self, Follow};
use crate::session::{Focus, Request};
use better_erc::lookup::NetPower;
use egui::{Align, Label, Layout, RichText, ScrollArea, Ui};
use egui_extras::{Column, TableBuilder, TableRow};
use ve_device::{BandTone, Choice, Kind, PlugContact, PlugFront};
use ve_theme::{Tone, UiExt};

const ROW_HEIGHT: f32 = 22.0;
/// Before the person drags the column's edge
const NET_WIDTH: f32 = 140.0;
/// Below this the table scrolls sideways
const TABLE_WIDTH_MIN: f32 = 1040.0;
/// The room of the plug's picture
const PLUG_WIDTH: f32 = 364.0;
/// Below this the plug stands under the facts, not beside them
const FACTS_WIDTH_MIN: f32 = 420.0;
/// What KiCad starts the net of an unconnected pin with
const UNCONNECTED: &str = "unconnected-(";
const JOINED_WITH_GROUND: &str =
    "The link joins the net with ground, so it has no supply of its own.";
const NOT_NAMED: &str = "The symbol gives the pin no name";
const NO_VOLTAGE: &str = "Neither the net's name nor the project file nor a converter states it.";

const COLUMNS: [(&str, &str); 9] = [
    (
        "Pin",
        "The pin on the board on the left of the diagram; pins that clash come first",
    ),
    ("Function", "The pin's name in its symbol"),
    ("Net", "The net on the pin's own board"),
    (
        "Carries",
        "What the net carries on its own board; a supply shows whether it is on in the chosen power state",
    ),
    ("Meets", "The pin of the other board that touches it"),
    ("Function", "The other pin's name in its symbol"),
    ("Net", "The other pin's net on its own board"),
    ("Carries", "What that net carries on its own board"),
    (
        "Clash",
        "Why the two must not meet: a supply on ground, on a signal or on another voltage",
    ),
];

/// The names of the USB-C contacts 1 to 12 of row A, then of row B
const CONTACTS: [[&str; 12]; 2] = [
    [
        "GND", "TX1+", "TX1-", "VBUS", "CC1", "D+", "D-", "SBU1", "VBUS", "RX2-", "RX2+", "GND",
    ],
    [
        "GND", "TX2+", "TX2-", "VBUS", "CC2", "D+", "D-", "SBU2", "VBUS", "RX1-", "RX1+", "GND",
    ],
];

/// The connectors, how they are plugged and what clashes; the way to plug them that was picked
pub(super) fn head(ui: &mut Ui, link: &Link, picked: usize) -> Option<usize> {
    let beside = ui.available_width() - PLUG_WIDTH;
    if !link.is_usb_c {
        return facts(ui, link, picked);
    }
    if beside < FACTS_WIDTH_MIN {
        let wanted = facts(ui, link, picked);
        plug(ui, link, picked);
        return wanted;
    }
    ui.horizontal_top(|ui| {
        let facts = ui.vertical(|ui| {
            ui.set_width(beside);
            facts(ui, link, picked)
        });
        plug(ui, link, picked);
        facts.inner
    })
    .inner
}

fn facts(ui: &mut Ui, link: &Link, picked: usize) -> Option<usize> {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("{} – {}", place(&link.host), place(&link.far)))
            .on_hover_text("The two connectors that are plugged into each other");
        ui.muted_label(&link.pairing)
            .on_hover_text("How the pins pair, from the project file");
        let (word, tone) = match link.ways[picked].clashes {
            0 => ("no clash".to_owned(), Tone::Neutral),
            n => (pins_clash(n), Tone::Crit),
        };
        ui.badge(word, tone, "Of the pins that meet as plugged below");
    });
    if link.ways.len() < 2 {
        return None;
    }
    let labels: Vec<(String, String)> = link.ways.iter().map(label).collect();
    let about = "The ways the two connectors fit together";
    let mut choice = Choice::new("Plugged in", about, Some(picked));
    for (label, about) in &labels {
        choice = choice.item(label, about);
    }
    choice.show(ui).wanted
}

fn place(end: &End) -> String {
    format!("{} {}", end.board_name, end.port)
}

fn label(way: &Way) -> (String, String) {
    let name = way.name.as_deref().unwrap_or("as drawn");
    match way.clashes {
        0 => (
            format!("{name}, no clash"),
            format!("Show which pins meet: {name}"),
        ),
        n => (
            format!("{name}, {n} clash"),
            format!("Show which pins meet: {name}; {}", pins_clash(n)),
        ),
    }
}

/// The far connector as a plug, seen from the front, turned as it is picked
fn plug(ui: &mut Ui, link: &Link, picked: usize) {
    let way = &link.ways[picked];
    let texts = CONTACTS.map(|row| row.map(str::to_owned));
    let abouts: [[(String, Look); 12]; 2] =
        ["A", "B"].map(|row| std::array::from_fn(|i| contact(way, &format!("{row}{}", i + 1))));
    let row =
        |r: usize| std::array::from_fn(|i| abouts[r][i].1.draw(&texts[r][i], &abouts[r][i].0));
    let name = format!("Plug of {}", link.far.board_name);
    let about =
        "The plug from the front: a coloured contact carries a supply or a signal, red ones clash.";
    PlugFront::new(&name, about, row(0), row(1))
        .turned(picked == 1)
        .show(ui);
}

/// How a contact of the plug looks
#[derive(Clone, Copy)]
enum Look {
    Unwired,
    Ground,
    Carries(BandTone),
}

impl Look {
    fn draw<'a>(self, name: &'a str, about: &'a str) -> PlugContact<'a> {
        match self {
            Look::Unwired => PlugContact::unwired(name, about),
            Look::Ground => PlugContact::ground(name, about),
            Look::Carries(tone) => PlugContact::new(name, about).carries(tone),
        }
    }
}

fn contact(way: &Way, number: &str) -> (String, Look) {
    let is_it = |r: &&PinRow| r.far.as_ref().is_some_and(|p| p.number == number);
    let Some((row, pin)) = way
        .rows
        .iter()
        .find(is_it)
        .and_then(|r| Some((r, r.far.as_ref()?)))
    else {
        return (
            "The connector has no such contact".to_owned(),
            Look::Unwired,
        );
    };
    let net = pin.net.as_ref().map_or("no net", |n| n.net.name.as_str());
    let meets = row.host.as_ref().map_or("meets no pin".to_owned(), |h| {
        let net = h.net.as_ref().map_or("no net", |n| n.net.name.as_str());
        format!("meets {} ({net})", h.pin.name)
    });
    let look = match (&row.verdict, pin.carries) {
        (Verdict::Clash(_), _) => Look::Carries(BandTone::Trouble),
        (_, Carries::Power(NetPower::Ground)) => Look::Ground,
        (_, Carries::Power(NetPower::Rail { .. })) => Look::Carries(BandTone::Kind(Kind::Voltage)),
        (_, Carries::Power(NetPower::Signal)) => Look::Carries(BandTone::Kind(Kind::Data)),
        (_, Carries::Unknown) => Look::Carries(BandTone::Off),
        (_, Carries::Nothing) => Look::Unwired,
    };
    (format!("{number}, {net}: {meets}"), look)
}

/// Every pin of the link in the way that is picked
pub(super) fn table(
    ui: &mut Ui,
    focus: &Focus,
    (way, follow): (&Way, &mut Follow),
    out: &mut Vec<Request>,
) {
    let selected = || {
        way.rows
            .iter()
            .position(|r| pins(r).any(|p| focus.selection.contains(&p.pin.item)))
    };
    let scroll_to = follow.row(focus, selected);
    ScrollArea::horizontal().show(ui, |ui| {
        ui.set_min_width(TABLE_WIDTH_MIN.max(ui.available_width()));
        let net = || {
            Column::initial(NET_WIDTH)
                .at_least(60.0)
                .clip(true)
                .resizable(true)
        };
        let mut table = TableBuilder::new(ui)
            .striped(true)
            .auto_shrink(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(60.0).clip(true))
            .column(Column::exact(72.0).clip(true))
            .column(net())
            .column(Column::exact(120.0).clip(true))
            .column(Column::exact(108.0).clip(true))
            .column(Column::exact(72.0).clip(true))
            .column(net())
            .column(Column::exact(120.0).clip(true))
            .column(Column::remainder().at_least(140.0).clip(true));
        if let Some(row) = scroll_to {
            table = table.scroll_to_row(row, None);
        }
        table
            .header(ROW_HEIGHT, |mut header| {
                for (title, help) in COLUMNS {
                    header.col(|ui| {
                        ui.muted_label(title).on_hover_text(help);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, way.rows.len(), |mut row| {
                    let pins = &way.rows[row.index()];
                    pin_row(&mut row, focus, pins, out);
                });
            });
    });
}

fn pins(row: &PinRow) -> impl Iterator<Item = &Pin> {
    row.host.iter().chain(&row.far)
}

fn pin_row(row: &mut TableRow<'_, '_>, focus: &Focus, of: &PinRow, out: &mut Vec<Request>) {
    row.set_selected(pins(of).any(|p| focus.selection.contains(&p.pin.item)));
    row.set_hovered(pins(of).any(|p| focus.hover.contains(&p.pin.item)));
    pin_cells(row, focus, of.host.as_ref(), out);
    pin_cells(row, focus, of.far.as_ref(), out);
    row.col(|ui| match &of.verdict {
        Verdict::Clash(why) => {
            let ink = ui.tokens().colors.crit;
            ui.label(RichText::new("×").color(ink).strong());
            ui.add(Label::new(RichText::new(why).color(ink)).truncate());
        }
        Verdict::Unknown(why) => {
            draw::text_or_dash(ui, None, why);
        }
        Verdict::Fits | Verdict::Alone => {}
    });
}

/// The four cells of one side
fn pin_cells(row: &mut TableRow<'_, '_>, focus: &Focus, pin: Option<&Pin>, out: &mut Vec<Request>) {
    let Some(pin) = pin else {
        row.col(|ui| {
            ui.muted_label("no pin")
                .on_hover_text("Nothing on the other board touches it");
        });
        for _ in 0..3 {
            row.col(|_| {});
        }
        return;
    };
    row.col(|ui| {
        draw::name(ui, focus, &pin.pin, &[], out);
    });
    row.col(|ui| {
        draw::text_or_dash(ui, pin.function.as_deref(), NOT_NAMED);
    });
    row.col(|ui| match &pin.net {
        Some(Net { net, .. }) if net.name.starts_with(UNCONNECTED) => {
            ui.muted_label("not connected").on_hover_text(&net.name);
        }
        Some(Net { net, members, .. }) => {
            draw::name(ui, focus, net, members, out);
        }
        None => {
            ui.muted_label("no net")
                .on_hover_text("Nothing is wired to the pin");
        }
    });
    row.col(|ui| carries(ui, pin));
}

fn carries(ui: &mut Ui, pin: &Pin) {
    match pin.carries {
        Carries::Power(NetPower::Rail { volts }) => {
            draw::volts(ui, &format!("{} voltage", pin.pin.name), volts, NO_VOLTAGE);
            match pin.net.as_ref().and_then(|n| n.supply.as_ref()) {
                Some(supply) => draw::supply(ui, Some(supply)),
                None => draw::text_or_dash(ui, None, JOINED_WITH_GROUND),
            };
        }
        Carries::Power(NetPower::Ground) => {
            ui.label("ground");
        }
        Carries::Power(NetPower::Signal) => {
            ui.label("signal");
        }
        Carries::Nothing => {
            ui.muted_label("nothing")
                .on_hover_text("Nothing else is on the net");
        }
        Carries::Unknown => {
            draw::text_or_dash(
                ui,
                None,
                "The net only joins connectors, so what it carries is not known",
            );
        }
    }
}
