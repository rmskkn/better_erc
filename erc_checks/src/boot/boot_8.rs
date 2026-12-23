//! `BOOT-8` Part strapped for a configuration that assumes a controller

use super::boot_pins::{Level, level};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{PartEntry, PinData, StrapLevel, StrapSets};
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Boot8;

static META: CheckMeta = CheckMeta {
    id: "BOOT-8",
    category: "BOOT",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "high_min",
            default: 0.7,
            unit: "",
            doc: "the share of the rail from which a strap divided between two resistors reads high",
            choices: &[],
        },
        Param {
            name: "low_max",
            default: 0.3,
            unit: "",
            doc: "the share of the rail up to which a strap divided between two resistors reads low",
            choices: &[],
        },
    ],
};

impl Check for Boot8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts whose straps, all of them, select the mode in which a controller has to configure the part
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.part_data()
            .entries
            .iter()
            .filter(|(part, _)| cx.fitted(**part))
            .filter_map(|(part, entry)| {
                let straps = host_configured(cx, *part, entry)?;
                Some(finding(cx, *part, &straps))
            })
            .collect()
    }
}

/// A strap read at the level that asks for a controller
struct Strapped<'c> {
    pin: PinId,
    level: StrapLevel,
    data: &'c PinData,
    held: Held,
}

/// What holds a strap
enum Held {
    /// The resistors, none for a pin tied to a rail or a ground
    Outside(BTreeSet<PartId>),
    /// The part's own pull
    Inside,
}

/// The straps of the controller-configured mode when every one of them is read at its level. `None` for a part
/// without that mode, in another one, or with a strap whose pin or level is not known.
fn host_configured<'c>(cx: &Ctx, part: PartId, entry: &'c PartEntry) -> Option<Vec<Strapped<'c>>> {
    let mut out = Vec::new();
    for data in &entry.data.pins {
        let Some(StrapSets::HostConfig(wanted)) = data.strap.as_ref().and_then(|s| s.sets) else {
            continue;
        };
        let [pin] = named_pins(cx.view(), part, &data.names)[..] else {
            return None;
        };
        let (level, held) = read(cx, pin, data)?;
        if level != wanted {
            return None;
        }
        out.push(Strapped {
            pin,
            level,
            data,
            held,
        });
    }
    (!out.is_empty()).then_some(out)
}

/// The level a strap is read at, and what holds it there
fn read(cx: &Ctx, pin: PinId, data: &PinData) -> Option<(StrapLevel, Held)> {
    let inside =
        || -> Option<(StrapLevel, Held)> { Some((data.pull.as_ref()?.side.into(), Held::Inside)) };
    let Some(net) = connected(cx, pin) else {
        return inside();
    };
    let on = level(cx, net);
    // The other parts of an I2C bus only pull it low when they talk
    if !is_bus(cx, net) && on.set_by_part(cx, pin) {
        return None;
    }
    if on.up.is_empty() && on.down.is_empty() {
        return inside();
    }
    let share = on.share()?;
    let read = if share >= cx.param(&META, "high_min") {
        StrapLevel::High
    } else if share <= cx.param(&META, "low_max") {
        StrapLevel::Low
    } else {
        return None;
    };
    let ties = match read {
        StrapLevel::High => &on.up,
        StrapLevel::Low => &on.down,
    };
    let parts = Level::strongest(ties)?.parts.iter().copied().collect();
    Some((read, Held::Outside(parts)))
}

/// The straps of a part that waits for a controller to configure it, and the controllers on its bus. `None` for a
/// part that runs by itself, or whose mode is not known.
pub(super) fn waits_for(cx: &Ctx, part: PartId) -> Option<(Vec<PinId>, BTreeSet<PartId>)> {
    let straps = host_configured(cx, part, cx.part_data().get(part)?)?;
    let controllers = controllers(cx, part, &straps);
    Some((straps.iter().map(|s| s.pin).collect(), controllers))
}

fn is_bus(cx: &Ctx, net: NetId) -> bool {
    cx.i2c().buses.iter().any(|b| b.scl == net || b.sda == net)
}

/// The MCUs, SoCs and FPGAs on the nets of the straps that are lines of an I2C bus
fn controllers(cx: &Ctx, part: PartId, straps: &[Strapped]) -> BTreeSet<PartId> {
    let b = cx.board();
    straps
        .iter()
        .filter_map(|s| connected(cx, s.pin))
        .filter(|net| is_bus(cx, *net))
        .flat_map(|net| net_pins(b, net))
        .map(|p| b.pin(p).part)
        .filter(|p| *p != part && cx.fitted(*p) && cx.classes().get(*p).is_programmable())
        .collect()
}

fn finding(cx: &Ctx, part: PartId, straps: &[Strapped]) -> Finding {
    let who = &cx.board().part(part).designator;
    let controllers = controllers(cx, part, straps);
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_pins(straps.iter().map(|s| s.pin))
        .related_parts(controllers.iter().copied());
    let mut settings = Vec::new();
    for strap in straps {
        let pin = pin_list(cx, &[strap.pin]);
        let level = match strap.level {
            StrapLevel::High => "high",
            StrapLevel::Low => "low",
        };
        let by = match &strap.held {
            Held::Inside => " by its own pull".to_owned(),
            Held::Outside(parts) if parts.is_empty() => String::new(),
            Held::Outside(parts) => {
                f = f.related_parts(parts.iter().copied());
                format!(" by {}", designators(cx, parts.iter().copied()))
            }
        };
        f = f
            .fact(
                format!("{pin} selects configuration by a controller"),
                level,
                Provenance::Datasheet {
                    doc: strap.data.doc.clone(),
                },
            )
            .input(format!("strap.{pin}"), level);
        settings.push(format!("{pin} {level}{by}"));
    }
    let until = if controllers.is_empty() {
        "a controller has written its configuration, and none was found on its bus".to_owned()
    } else {
        format!(
            "{} has written its configuration",
            designators(cx, controllers.iter().copied())
        )
    };
    f.message(format!(
        "{who} is strapped to wait for a controller, with {}: it does nothing until {until}",
        settings.join(", ")
    ))
    .fix("strap the part for its built-in defaults or a configuration memory if it has to work before or without that controller; else note the dependency on the schematic")
    .build()
}

inventory::submit!(Registered(&Boot8));

#[cfg(test)]
mod tests {
    #[test]
    fn hubs_that_wait_for_a_controller() {
        // U1 with SMBUSz to ground and an MCU on the bus, U2 the same with nobody on it. Right: U3 (SMBUSz left to
        // its pull-up), U4 (no pull-ups on the bus: the interface stays off), U5 (another part drives SMBUSz)
        let found = crate::testing::fingerprints(&super::Boot8, "boot-8_waiting_hubs");
        assert_eq!(found, ["BOOT-8:part U1", "BOOT-8:part U2"], "{found:?}");
    }
}
