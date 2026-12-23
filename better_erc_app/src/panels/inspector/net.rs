//! The details of a net.

use super::parts::{
    NO_NAME, NOT_WRITTEN, facts, gap, list, muted_cut, row, span_words, stated_by, supply, title,
};
use super::query::{NetMore, Statement};
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::checks::project_file::edit::Edit;
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::lookup::NetPower;
use better_erc::workspace::query::{Named, NetDetail, NetPin};
use better_erc::workspace::{Item, ItemRef};
use egui::Ui;
use ve_theme::props::TextField;
use ve_theme::{Tone, UiExt};

pub(super) fn show(
    ui: &mut Ui,
    focus: &Focus,
    net: &NetDetail,
    more: &NetMore,
    out: &mut Vec<Request>,
) {
    let stated = more.stated.as_slice();
    let row = &net.row;
    let role = match row.power {
        NetPower::Ground => "ground",
        NetPower::Rail { .. } => "rail",
        NetPower::Signal => "signal",
    };
    title(ui, &row.net.name, "net", role);
    facts(ui, |f| {
        f.row("Voltage", |ui| voltage(ui, focus, net, stated, out));
        f.row("Project file", |ui| in_file(ui, net, more, out));
        f.row("Supply", |ui| {
            let why = match row.power {
                NetPower::Ground => "Ground needs no supply",
                _ => "berc knows of no power that reaches this signal",
            };
            supply(ui, focus, row.supply.as_ref(), why, out);
        });
        f.row("Net class", |ui| {
            draw::text_or_dash(ui, row.class.as_deref(), NOT_WRITTEN);
        });
        if row.members.len() > 1 {
            f.row("Runs over", |ui| {
                ui.vertical(|ui| {
                    for member in &row.members {
                        let named = Named {
                            item: member.clone(),
                            name: member_name(member),
                        };
                        draw::name(ui, focus, &named, &row.members, out);
                    }
                })
            });
        }
    });
    gap(ui);
    if stated.len() > 1 {
        let help = "Everything that states the net's voltage; berc goes by the first";
        list("Stated voltages", stated.len(), help).show(ui, |ui| {
            for (i, statement) in stated.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    ui.label(span_words(statement.span));
                    if statement.is_used {
                        ui.badge("used", Tone::Neutral, "berc goes by this one");
                    }
                });
                stated_by(ui, focus, statement, out);
            }
        });
    }
    list("Pins", net.pins.len(), "The pins on the net").show(ui, |ui| {
        for pin in &net.pins {
            net_pin(ui, focus, pin, out);
        }
    });
}

fn member_name(member: &ItemRef) -> String {
    match &member.item {
        Item::Net(net) => format!("{} on {}", net.name, member.board.name),
        _ => member.to_string(),
    }
}

fn voltage(
    ui: &mut Ui,
    focus: &Focus,
    net: &NetDetail,
    stated: &[Statement],
    out: &mut Vec<Request>,
) {
    let why = match net.row.power {
        NetPower::Ground => {
            ui.label("0 V")
                .on_hover_text("Ground: voltages are against it");
            return;
        }
        NetPower::Signal => "A signal has no nominal voltage",
        NetPower::Rail { .. } => {
            "Neither the net's name nor the project file nor a converter states it"
        }
    };
    let Some(used) = stated.iter().find(|s| s.is_used) else {
        draw::text_or_dash(ui, None, why);
        return;
    };
    ui.vertical(|ui| {
        ui.label(span_words(used.span))
            .on_hover_text("Nominal voltage, with the lowest and highest it can be");
        stated_by(ui, focus, used, out);
    });
}

/// The voltage the project file states for the net, to change it there
fn in_file(ui: &mut Ui, net: &NetDetail, more: &NetMore, out: &mut Vec<Request>) {
    let (name, now, why_off) = match &more.in_file {
        Ok(file) => (file.net.as_str(), file.voltage, None),
        Err(why) => (net.row.net.name.as_str(), None, Some(why.as_str())),
    };
    let text = now.map(|v| v.to_string()).unwrap_or_default();
    let field = TextField::new(&text)
        .id_salt(&net.row.net.item)
        .label(format!("Voltage of {name} in the project file"))
        .hint("not stated")
        .tooltip(
            "The voltage the project file states, which goes before every other: 3.3, 3 to 4.2, or 3.7 (3 to 4.2). \
             An empty text takes it back.",
        )
        .disabled_because(why_off)
        .trim()
        .show(ui);
    let Some(typed) = &field.committed else {
        return;
    };
    let voltage = match typed.as_str() {
        "" => None,
        typed => match typed.parse::<NetVoltage>() {
            Ok(v) => Some(v),
            Err(e) => {
                field.refuse(ui.ctx());
                out.push(Request::Refuse(format!("Voltage of {name}: {e}")));
                return;
            }
        },
    };
    let edit = Edit::NetVoltage {
        net: name.to_owned(),
        voltage,
    };
    out.push(Request::Edit(net.row.net.item.project.clone(), vec![edit]));
}

fn net_pin(ui: &mut Ui, focus: &Focus, pin: &NetPin, out: &mut Vec<Request>) {
    let about = [pin.class.as_deref(), pin.value.as_deref()];
    let about: Vec<&str> = about.into_iter().flatten().collect();
    row(
        ui,
        2,
        |ui| {
            draw::name(ui, focus, &pin.pin, &[], out);
            muted_cut(ui, &about.join(" ")).on_hover_text("The part's class and value");
        },
        |ui| {
            draw::text_or_dash(ui, pin.function.as_deref(), NO_NAME);
            if !pin.fitted {
                ui.muted_label("not fitted")
                    .on_hover_text("The checked variant leaves the part out");
            }
        },
    );
}
