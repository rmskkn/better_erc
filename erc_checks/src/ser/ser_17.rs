//! `SER-17` Transceiver logic side on a different rail than the MCU pins it talks to

use crate::lvl::level_links::{Driver, Fault, Limit, Link, Relief, links, too_high, too_low};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ser17;

static META: CheckMeta = CheckMeta {
    id: "SER-17",
    category: "SER",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "voltage_tolerance",
            default: 0.1,
            unit: "",
            doc: "how far the two supplies, or a level and the supply of the pin it reaches, may differ and still count as one voltage, as a fraction",
            choices: &[],
        },
        Param {
            name: "ttl_high",
            default: 2.0,
            unit: "V",
            doc: "the high threshold of an input with TTL levels: the most a part without data is taken to need",
            choices: &[],
        },
        Param {
            name: "own_clamp_current",
            default: 1e-3,
            unit: "A",
            doc: "the current through a series resistor or divider that an input's own clamp diode takes without a finding",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 100.0,
            unit: "ohm",
            doc: "the least series resistance in front of a clamp diode on the board",
            choices: &[],
        },
    ],
};

/// The transceiver and the MCU of a finding
type Pair = (PartId, PartId);

impl Check for Ser17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lines between a transceiver and an MCU on supplies of different voltages where a high level is too low
    /// for the input or too high for it. An input that takes the level is no fault: TTL thresholds, a pin the part
    /// data gives a higher limit, a divider.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut judged: BTreeMap<Pair, Vec<(Link, Limit)>> = BTreeMap::new();
        for link in links(cx) {
            let Some(pair) = link.transceiver_side(cx) else {
                continue;
            };
            if let Some(limit) = wrong(cx, &link) {
                judged.entry(pair).or_default().push((link, limit));
            }
        }
        judged
            .into_iter()
            .filter_map(|(pair, links)| finding(cx, pair, links))
            .collect()
    }
}

/// The limit of the input that the level of a line between two supplies breaks
fn wrong(cx: &Ctx, link: &Link) -> Option<Limit> {
    let tolerance = cx.param(&META, "voltage_tolerance");
    let Driver::Pin { rail: from, .. } = &link.driver else {
        return None;
    };
    let to = link.receiver_rail.as_ref()?;
    if (from.volts - to.volts).abs() <= tolerance * from.volts.max(to.volts) {
        return None;
    }
    if let Some(limit) = too_low(cx, link, cx.param(&META, "ttl_high")) {
        return Some(limit);
    }
    let relief = Relief {
        own_clamp: cx.param(&META, "own_clamp_current"),
        clamp_ohms: cx.param(&META, "clamp_resistor"),
    };
    if cx.pins().get(link.receiver)?.abs_max.is_some() {
        return too_high(cx, link, relief);
    }
    // Without the pin's limit: over its supply by more than the tolerance, and nothing that limits the current
    let over = link.volts - to.volts;
    let limited = over <= relief.own_clamp * link.ohms;
    (over > tolerance * to.volts && !limited).then(|| Limit {
        volts: to.volts,
        source: Provenance::Assumed {
            rule: "an input without part data takes no more than its supply".to_owned(),
        },
    })
}

fn finding(cx: &Ctx, (transceiver, mcu): Pair, links: Vec<(Link, Limit)>) -> Option<Finding> {
    let b = cx.board();
    let supply = |part: PartId| -> Option<(NetId, f64)> {
        links.iter().find_map(|(link, _)| {
            let Driver::Pin { pin, rail } = &link.driver else {
                return None;
            };
            let rail = if b.pin(*pin).part == part {
                rail
            } else {
                link.receiver_rail.as_ref()?
            };
            Some((rail.net, rail.volts))
        })
    };
    let text = |(net, volts): (NetId, f64)| {
        format!("{} ({})", b.net(net).name, format_si(volts, Unit::Volt))
    };
    let (own, other) = (text(supply(transceiver)?), text(supply(mcu)?));
    // Both directions of the pair are one fault, described by its worst line
    let fault = Fault::of(links);
    let (link, limit) = fault.links.first()?;
    let receiver = b.pin_name(link.receiver);
    let (level, most) = (
        format_si(link.volts, Unit::Volt),
        format_si(limit.volts, Unit::Volt),
    );
    let (effect, name) = if link.volts < limit.volts {
        (
            format!("{receiver} gets {level} and reads a high from {most}"),
            "high threshold",
        )
    } else {
        (
            format!("{receiver} gets {level} and takes {most}"),
            "highest level",
        )
    };
    let message = format!(
        "The logic side of {} is on {own}, the pins of {} on {other}: {effect}",
        designators(cx, [transceiver]),
        designators(cx, [mcu])
    );
    Some(
        fault
            .describe(cx, cx.finding(&META), name)
            .message(message)
            .fix("the transceiver's logic supply (VIO) from the MCU's I/O rail; a transceiver with a VIO pin where it has none")
            .build(),
    )
}

inventory::submit!(Registered(&Ser17));

#[cfg(test)]
mod tests {
    #[test]
    fn logic_supplies_of_transceivers() {
        // Each MCU is on 3.3 V. U2 has VIO on 5 V, U6 no VIO at all and 5 V on RXD, U10 VIO on 1.8 V. Right: U4 with
        // VIO on 3.3 V, U8 with a divider on RXD.
        let found = crate::testing::fingerprints(&super::Ser17, "ser-17_logic_supply");
        assert_eq!(
            found,
            [
                "SER-17:net /CAN1_RX|net /CAN1_TX|part U1|part U2",
                "SER-17:net /CAN3_RX|part U5|part U6",
                "SER-17:net /CAN5_RX|part U10|part U9"
            ],
            "{found:?}"
        );
    }
}
