//! The details of a part and of a pin.

use super::parts::{
    NO_NAME, NOT_WRITTEN, facts, gap, list, name_or_dash, row, said_by, source, stated_by, supply,
    text_from, title, volts_words,
};
use super::query::{PartMore, Statement};
use crate::draw;
use crate::session::{Focus, Request};
use crate::views::sheet;
use better_erc::lookup::NetPower;
use better_erc::workspace::query::{Named, PartDetail, PartPin};
use egui::Ui;
use ve_theme::{Tone, UiExt};

const NO_RAIL: &str = "berc knows of no rail that supplies it";
const NO_POWER: &str = "On ground, or on a net no power reaches";

pub(super) fn show(
    ui: &mut Ui,
    focus: &Focus,
    part: &PartDetail,
    more: &PartMore,
    out: &mut Vec<Request>,
) {
    let row = &part.row;
    title(ui, &row.part.name, "part", "");
    if !row.fitted {
        let help = "The checked variant leaves it out";
        ui.badge("not fitted", Tone::Neutral, help);
    }
    let from = |field: &str| more.fields.iter().find(|f| f.name == field);
    facts(ui, |f| {
        f.row("Class", |ui| {
            draw::part_type(ui, row.kind);
            let why = "berc does not know what it is";
            text_from(ui, row.class.as_deref(), why, more.class_from.as_ref());
        });
        f.row("Value", |ui| {
            let source = from("Value").map(|f| &f.source);
            text_from(ui, row.value.as_deref(), NOT_WRITTEN, source);
        });
        f.row("Order code", |ui| order_codes(ui, more));
        f.row("Footprint", |ui| {
            let source = from("Footprint").map(|f| &f.source);
            text_from(ui, row.footprint.as_deref(), NOT_WRITTEN, source);
        });
        f.row("Symbol", |ui| {
            draw::text_or_dash(ui, Some(&part.symbol), NOT_WRITTEN);
        });
        f.row("Sheet", |ui| sheet(ui, &row.sheet));
        f.row("Supply", |ui| {
            supply(ui, focus, row.supply.as_ref(), NO_RAIL, out)
        });
        f.row("Rails", |ui| {
            if row.rails.is_empty() {
                draw::text_or_dash(ui, None, NO_RAIL);
            }
            ui.vertical(|ui| {
                for rail in &row.rails {
                    draw::name(ui, focus, rail, &[], out);
                }
            });
        });
    });
    gap(ui);
    list("Pins", part.pins.len(), "The part's pins and their nets").show(ui, |ui| {
        for pin in &part.pins {
            part_pin(ui, focus, pin, more.volts.get(&pin.item), out);
        }
    });
}

/// Every field of the part as it is written
pub(super) fn fields(ui: &mut Ui, more: &PartMore) {
    let help = "Every field of the symbol, as the checked variant has it";
    list("Fields", more.fields.len(), help)
        .default_open(false)
        .show(ui, |ui| {
            facts(ui, |f| {
                for field in &more.fields {
                    let from = format!("{}\n{}", field.source.words, field.source.detail);
                    match field.value.is_empty() {
                        true => f.row(&field.name, |ui| {
                            draw::text_or_dash(ui, None, "The field is empty");
                        }),
                        false => {
                            f.fact(&field.name, &field.value, from);
                        }
                    }
                }
            });
        });
}

fn order_codes(ui: &mut Ui, more: &PartMore) {
    if more.order_codes.is_empty() {
        draw::text_or_dash(ui, None, "No field of the part names one");
    }
    ui.vertical(|ui| {
        for code in &more.order_codes {
            draw::text_or_dash(ui, Some(&code.code), NOT_WRITTEN);
            if let Some(maker) = &code.maker {
                ui.muted_label(maker).on_hover_text("Its maker");
            }
            if let Some(from) = &code.source {
                source(ui, from);
            }
        }
    });
}

/// `3 SDA (I2C1_SDA)` over the net, with the supply over the voltage
fn part_pin(
    ui: &mut Ui,
    focus: &Focus,
    pin: &PartPin,
    volts: Option<&Statement>,
    out: &mut Vec<Request>,
) {
    let number = Named {
        item: pin.item.clone(),
        name: pin.number.clone(),
    };
    row(
        ui,
        2,
        |ui| {
            ui.horizontal(|ui| {
                draw::name(ui, focus, &number, &[], out);
                let name = match (&pin.name, &pin.alt) {
                    (Some(name), Some(alt)) if name != alt => Some(format!("{name} as {alt}")),
                    (name, alt) => alt.clone().or_else(|| name.clone()),
                };
                draw::text_or_dash(ui, name.as_deref(), NO_NAME);
            });
            name_or_dash(ui, focus, pin.net.as_ref(), why_no_net(pin), out);
        },
        |ui| {
            if pin.supply.is_some() {
                draw::supply(ui, pin.supply.as_ref());
            } else {
                draw::text_or_dash(ui, None, NO_POWER);
            }
            pin_volts(ui, pin, volts);
        },
    );
}

fn pin_volts(ui: &mut Ui, pin: &PartPin, volts: Option<&Statement>) {
    match (volts, pin.power) {
        (_, Some(NetPower::Ground)) => {
            ui.label("0 V").on_hover_text("Ground");
        }
        (Some(volts), Some(NetPower::Rail { .. })) => {
            ui.label(volts_words(volts.span.nominal))
                .on_hover_text(said_by(volts));
        }
        (_, Some(NetPower::Rail { .. })) => {
            draw::text_or_dash(ui, None, "Nothing states the rail's voltage");
        }
        _ => {
            draw::text_or_dash(ui, None, "A signal has no nominal voltage");
        }
    }
}

fn why_no_net(pin: &PartPin) -> &'static str {
    match pin.no_connect {
        true => "Marked as not connected",
        false => "On no net",
    }
}

pub(super) fn show_pin(
    ui: &mut Ui,
    focus: &Focus,
    pin: &PartPin,
    part: &Named,
    volts: Option<&Statement>,
    out: &mut Vec<Request>,
) {
    title(ui, &format!("{}.{}", part.name, pin.number), "pin", "");
    facts(ui, |f| {
        f.row("Part", |ui| {
            draw::name(ui, focus, part, &[], out);
        });
        f.row("Name", |ui| {
            draw::text_or_dash(ui, pin.name.as_deref(), NO_NAME);
        });
        f.row("Function", |ui| {
            let why = "The schematic picks no alternate function";
            draw::text_or_dash(ui, pin.alt.as_deref(), why);
        });
        f.row("Type", |ui| {
            draw::text_or_dash(ui, pin.etype.map(|t| t.name()), NOT_WRITTEN);
        });
        f.row("Net", |ui| {
            name_or_dash(ui, focus, pin.net.as_ref(), why_no_net(pin), out);
        });
        f.row("Voltage", |ui| {
            ui.vertical(|ui| {
                pin_volts(ui, pin, volts);
                if let Some(volts) = volts {
                    stated_by(ui, focus, volts, out);
                }
            })
        });
        f.row("Supply", |ui| {
            supply(ui, focus, pin.supply.as_ref(), NO_POWER, out)
        });
    });
}
