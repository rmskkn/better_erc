//! `USB-19` Type-C receptacle variant without the pins the design needs

use super::type_c;
use crate::meta::*;
use crate::project_file::intent::UsbUse;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::connector::{TypeCPin, type_c_pin};
use erc_analysis::interface::{is_high_speed_lane, usb_data};
use erc_analysis::names::Half;
use erc_model::{PartId, PinInst, Provenance};

pub struct Usb19;

static META: CheckMeta = CheckMeta {
    id: "USB-19",
    category: "USB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Project("connectors.usb_uses"),
    ],
    overlaps: &[],
    params: &[],
};

/// A group of contacts that the reduced receptacles leave out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Contacts {
    Data,
    SuperSpeed,
    Sbu,
}

impl Contacts {
    const ALL: [Contacts; 3] = [Contacts::Data, Contacts::SuperSpeed, Contacts::Sbu];

    fn name(self) -> &'static str {
        match self {
            Contacts::Data => "D+ and D-",
            Contacts::SuperSpeed => "TX and RX pairs",
            Contacts::Sbu => "SBU1 and SBU2",
        }
    }

    fn needed_for(self, usage: UsbUse) -> bool {
        match self {
            Contacts::Data => usage == UsbUse::Usb2,
            Contacts::SuperSpeed => matches!(usage, UsbUse::Usb3 | UsbUse::AlternateMode),
            Contacts::Sbu => matches!(usage, UsbUse::AlternateMode | UsbUse::Sideband),
        }
    }

    /// Whether the connector has the group: by the contact's number, else by its name
    fn on(self, cx: &Ctx, connector: PartId) -> bool {
        let b = cx.board();
        let any = |test: &dyn Fn(&PinInst) -> bool| {
            b.part(connector).pins.iter().any(|p| test(b.pin(*p)))
        };
        let half = |wanted: Half| {
            any(&|p| match type_c_pin(p) {
                Some(TypeCPin::Dp { .. }) => wanted == Half::Pos,
                Some(TypeCPin::Dn { .. }) => wanted == Half::Neg,
                _ => usb_data(&p.name) == Some(wanted),
            })
        };
        match self {
            Contacts::Data => half(Half::Pos) && half(Half::Neg),
            Contacts::SuperSpeed => {
                any(&|p| type_c_pin(p) == Some(TypeCPin::SuperSpeed) || is_high_speed_lane(&p.name))
            }
            Contacts::Sbu => any(&|p| {
                matches!(type_c_pin(p), Some(TypeCPin::Sbu { .. }))
                    || p.name.to_uppercase().starts_with("SBU")
            }),
        }
    }
}

impl Check for Usb19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each Type-C receptacle whose uses the project file lists: a use that needs contacts the symbol does not have
    /// is a finding, one per receptacle
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for connector in type_c(cx, false) {
            let reference = &b.part(connector).designator;
            let Some(uses) = cx
                .config()
                .connectors
                .get(reference)
                .and_then(|facts| facts.usb_uses.as_ref())
            else {
                continue;
            };
            let missing: Vec<String> = Contacts::ALL
                .into_iter()
                .filter_map(|group| {
                    let needing: Vec<&str> = uses
                        .iter()
                        .filter(|usage| group.needed_for(**usage))
                        .map(|usage| usage.name())
                        .collect();
                    (!needing.is_empty() && !group.on(cx, connector))
                        .then(|| format!("no {} for {}", group.name(), and_list(&needing)))
                })
                .collect();
            if missing.is_empty() {
                continue;
            }
            let listed: Vec<&str> = uses.iter().map(|usage| usage.name()).collect();
            let listed = listed.join(", ");
            let source = Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("connectors.{reference}.usb_uses"),
            };
            out.push(
                cx.finding(&META)
                    .part(connector)
                    .message(format!(
                        "Type-C receptacle {reference} has {}, which the project file lists as its uses: the \
                         contacts are not there to wire",
                        and_list(&missing)
                    ))
                    .fact("uses", &listed, source)
                    .input("usb_uses", &listed)
                    .fix("a receptacle with these contacts: 24 pins for SuperSpeed or an alternate mode, 16 pins for USB 2.0 and SBU")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Usb19));

#[cfg(test)]
mod tests {
    #[test]
    fn reduced_receptacles() {
        // J1 (6 pins, USB 2.0), J2 (16 pins, USB 3) and J3 (16 pins, an alternate mode); J4 (16 pins, a sideband on
        // SBU), J5 (24 pins) and J6 (6 pins, no uses stated) quiet
        let found = crate::testing::fingerprints(&super::Usb19, "usb-19_receptacle_variant");
        assert_eq!(
            found,
            ["USB-19:part J1", "USB-19:part J2", "USB-19:part J3"],
            "{found:?}"
        );
    }
}
