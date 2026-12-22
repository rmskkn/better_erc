//! `BOOT-5` No way to force the ROM bootloader on a board updated in the field

use super::boot_pins::{level, role_source, with_role};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::designators;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartClass, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Boot5;

/// The project file's statement that the board needs a way in
const KEY: &str = "intent.field_updatable";

static META: CheckMeta = CheckMeta {
    id: "BOOT-5",
    category: "BOOT",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
        Need::Project(KEY),
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Boot5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board the project says is updated in the field: the boot pins, read as delivered, that no button,
    /// jumper, connector, test point or other chip can set
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        if cx.config().intent.field_updatable != Some(true) {
            return Vec::new();
        }
        // An open BOOT0 floats, which is BOOT-1's
        let high = with_role(cx, ResetRole::Boot0).filter(|pin| connected(cx, *pin).is_some());
        let low = with_role(cx, ResetRole::BootLow);
        high.map(|pin| (pin, true))
            .chain(low.map(|pin| (pin, false)))
            .filter_map(|(pin, high)| judge(cx, pin, high))
            .collect()
    }
}

/// A finding for a boot pin with no way to set it to the level that starts the ROM bootloader, `high` or low
fn judge(cx: &Ctx, pin: PinId, high: bool) -> Option<Finding> {
    let b = cx.board();
    let name = shown(b, pin);
    let mut around = BTreeSet::new();
    let mut fixed = None;
    if let Some(net) = connected(cx, pin) {
        if cx.power().is_power_net(net) {
            fixed = Some(net);
        }
        let held = level(cx, net);
        // Held at the bootloader's level, or towards it: BOOT-3's
        if !(if high { &held.up } else { &held.down }).is_empty() {
            return None;
        }
        for net in held.nets {
            for other in net_pins(b, net) {
                let part = b.pin(other).part;
                if part == b.pin(pin).part {
                    continue;
                }
                if is_way(cx, net, other) {
                    return None;
                }
                if cx.fitted(part) {
                    around.insert(part);
                }
            }
        }
    }
    let wanted = if high { "high" } else { "low" };
    let state = match fixed {
        Some(net) => format!("is on {}", b.net(net).name),
        None if around.is_empty() => "is open".to_owned(),
        None => format!("goes only to {}", designators(cx, around.iter().copied())),
    };
    Some(
        cx.finding(&META)
            .pin(pin)
            .related_parts(around)
            .related_nets(fixed)
            .message(format!(
                "{name} {state}: nothing on the board can hold it {wanted} at reset to start the ROM bootloader, so a unit whose update fails in the field needs a debug probe"
            ))
            .fact(
                format!("{name} at reset"),
                format!("{wanted} starts the ROM bootloader"),
                role_source(),
            )
            .fact(
                KEY,
                "true",
                Provenance::ProjectFile {
                    file: cx.config().file.clone().unwrap_or_default(),
                    key: KEY.to_owned(),
                },
            )
            .fix(format!(
                "a button, or a pair of pads, that joins the pin to {} through a resistor of about 1 kΩ",
                if high { "its supply" } else { "ground" }
            ))
            .build(),
    )
}

/// Whether a pin on the boot pin's nets lets a person or another chip set the level. What the model cannot tell
/// counts as a way; so do the pads of a button, connector or jumper that is not fitted.
fn is_way(cx: &Ctx, net: NetId, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if !cx.fitted(part) {
        return class.is_switch()
            || class.is_connector()
            || matches!(class, PartClass::TestPoint | PartClass::Jumper);
    }
    if class.is_capacitor() {
        return false;
    }
    let mut channels = cx
        .conduction()
        .edges_at(net)
        .filter(|e| e.part == part)
        .peekable();
    if class.is_diode() {
        // A clamp to a rail or ground; a diode to another signal may come from a button
        return channels.peek().is_none() || channels.any(|e| !cx.power().is_power_net(e.far(net)));
    }
    if class.is_resistor() || class.is_fuse() || is_winding(class) {
        // The nets behind a channel are looked at themselves; a part without one is not followed
        return channels.peek().is_none();
    }
    if class.is_ic() {
        let selected = matches!(cx.pins().what(pin), Some(PinUse::ChipSelect { .. }));
        return !selected && cx.pins().drive(pin) != Some(Drive::Input);
    }
    true
}

fn is_winding(class: PartClass) -> bool {
    matches!(class, PartClass::Inductor | PartClass::FerriteBead)
}

inventory::submit!(Registered(&Boot5));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with};

    const SCHEMATIC: &str = "boot-5_no_bootloader_entry";

    #[test]
    fn no_way_into_the_rom() {
        // BOOT0 of U1 with a pull-down only, QSPI_SS of U2 on its flash, BOOT0 of U3 on ground. Right or not
        // judged: U4 with a button, U5 with a header behind a resistor, U6 with a test point, U7 driven by U8, whose
        // own boot pin is not read as delivered, U10 pulled to the bootloader's level
        let found = fingerprints(&super::Boot5, SCHEMATIC);
        assert_eq!(
            found,
            ["BOOT-5:pin U1.94", "BOOT-5:pin U2.60", "BOOT-5:pin U3.94"],
            "{found:?}"
        );
    }

    #[test]
    fn only_on_a_board_updated_in_the_field() {
        let mut opts = RunOptions::default();
        let report = report_with(&super::Boot5, SCHEMATIC, &opts);
        assert!(report.findings.is_empty());
        assert_eq!(report.not_run().count(), 1);
        opts.config.file = Some("berc.toml".to_owned());
        opts.config.intent.field_updatable = Some(false);
        assert!(fingerprints_with(&super::Boot5, SCHEMATIC, &opts).is_empty());
    }
}
