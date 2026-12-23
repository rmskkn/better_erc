//! `RAIL-25` Input range below the regulator's minimum Vin or UVLO

use super::rail_input::{USB_PARAMS, low_end};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Rail25;

static META: CheckMeta = CheckMeta {
    id: "RAIL-25",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &["RATE-12"],
    params: USB_PARAMS,
};

impl Check for Rail25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The regulators with a lowest input voltage in the part data, against the low end of the rail they convert
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let inputs: BTreeSet<(PartId, NetId)> = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| !matches!(c.kind, ConverterKind::LoadSwitch | ConverterKind::Charger))
            .filter_map(|c| Some((c.part, c.power_input?)))
            .collect();
        inputs
            .into_iter()
            .filter_map(|(part, input)| starved(cx, part, input))
            .collect()
    }
}

/// The finding on a regulator whose input falls below the lowest voltage it is specified for
fn starved(cx: &Ctx, part: PartId, input: NetId) -> Option<Finding> {
    let figure = cx.part_data().get(part)?.data.figures.get("vin")?;
    let lowest = figure.min?;
    let low = low_end(cx, &META, input)?;
    if low.volts >= lowest {
        return None;
    }
    let who = &cx.board().part(part).designator;
    let least = format_si(lowest, Unit::Volt);
    let f = cx.finding(&META).part(part).net(input).message(format!(
        "{who} needs at least {least} at its input but runs from {}",
        low.describe(cx)
    ));
    let f = low
        .state(cx, f)
        .fact(
            format!("{who} minimum input"),
            &least,
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        )
        .input("vin.min", lowest)
        .fix("a regulator with a lower minimum input, a buck-boost, or less drop in front of it");
    Some(f.build())
}

inventory::submit!(Registered(&Rail25));

#[cfg(test)]
mod tests {
    #[test]
    fn inputs_below_the_minimum() {
        // U1 on a battery down to 3 V, U2 on VBUS or +12V behind a diode each. Right: U3 on +12V, U4 with a lower
        // minimum on the battery, U5 on +5V behind a diode
        let found = crate::testing::fingerprints(&super::Rail25, "rail-25_low_input");
        assert_eq!(
            found,
            ["RAIL-25:net VBAT|part U1", "RAIL-25:net VIN_SYS|part U2"],
            "{found:?}"
        );
    }

    /// U3 on a Micro-B port. Right: U1 and U2 on a Type-C port, behind a fuse and behind a load switch
    #[test]
    fn usb_minimum_by_the_connector() {
        let found = crate::testing::fingerprints(&super::Rail25, "rail-25_usb_ports");
        assert_eq!(found, ["RAIL-25:net /VBUS_B|part U3"], "{found:?}");
    }
}
