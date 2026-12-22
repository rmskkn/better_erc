//! `HS-5` Series resistors on USB D+ and D- that the transceiver does not ask for, or without the one it asks for

use super::pair_links::{MAX_HOPS, UsbLine, UsbPort, usb_ports};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::names::Half;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Hs5;

static META: CheckMeta = CheckMeta {
    id: "HS-5",
    category: "HS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        MAX_HOPS,
        Param {
            name: "negligible",
            default: 5.0,
            unit: "ohm",
            doc: "the series resistance of a line that still counts as none",
            choices: &[],
        },
        Param {
            name: "tolerance",
            default: 0.3,
            unit: "",
            doc: "how far the series resistance may be from the value the datasheet asks for, as a fraction of it",
            choices: &[],
        },
    ],
};

impl Check for Hs5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The resistance in each data line between a transceiver and a USB connector or another transceiver, against
    /// the series resistor its part data asks for. Resistors at a transceiver that needs none may be there for the
    /// one at the other end, so its part data has to agree.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut judged: BTreeSet<PinId> = BTreeSet::new();
        let mut out = Vec::new();
        for port in usb_ports(cx, cx.param(&META, "max_hops") as usize) {
            if port.lines.iter().any(|l| judged.contains(&l.pin)) {
                continue;
            }
            let finding = unasked(cx, &port);
            // What is right to a connector is right for a second transceiver on the same line
            if finding.is_some() || cx.classes().get(port.far).is_connector() {
                judged.extend(port.lines.iter().map(|l| l.pin));
            }
            out.extend(finding);
        }
        out
    }
}

/// The series resistor a transceiver asks for, 0 for none
fn asked<'a>(cx: &'a Ctx, part: PartId) -> Option<(f64, &'a Figure)> {
    let figure = cx
        .part_data()
        .get(part)?
        .data
        .figures
        .get("usb_series_resistor")?;
    Some((figure.typ?, figure))
}

/// Whether a line's resistance is what a transceiver asks for
fn fits(cx: &Ctx, asked: f64, ohms: f64) -> bool {
    if asked == 0.0 {
        ohms <= cx.param(&META, "negligible")
    } else {
        (ohms - asked).abs() <= cx.param(&META, "tolerance") * asked
    }
}

fn unasked(cx: &Ctx, port: &UsbPort) -> Option<Finding> {
    let b = cx.board();
    let (wanted, figure) = asked(cx, port.phy)?;
    let ohms: Vec<(Half, f64)> = port
        .lines
        .iter()
        .map(|l| Some((l.half, l.path.ohms?)))
        .collect::<Option<_>>()?;
    let all_fit = |wanted: f64| ohms.iter().all(|(_, o)| fits(cx, wanted, *o));
    if all_fit(wanted) {
        return None;
    }
    // Between two transceivers the resistors may be there for the other one, or for both
    if !cx.classes().get(port.far).is_connector() {
        let (far, _) = asked(cx, port.far)?;
        if (far > 0.0 && all_fit(far)) || all_fit(wanted + far) {
            return None;
        }
    }
    let resistors: BTreeSet<PartId> = port.lines.iter().flat_map(|l| resistors(cx, l)).collect();
    let phy = &b.part(port.phy).designator;
    let far = &b.part(port.far).designator;
    let value = shown(&ohms);
    let (asks, message, fix) = if wanted == 0.0 {
        (
            "none needed".to_owned(),
            format!(
                "{phy} needs no series resistors on USB D+ and D-, but {} put {value} in the lines to {far}",
                designators(cx, resistors.iter().copied())
            ),
            "0 Ω in their place, or none: they add to the driver's own matched impedance",
        )
    } else {
        let asks = format_si(wanted, Unit::Ohm);
        let has = if resistors.is_empty() {
            "none".to_owned()
        } else {
            format!("{value} ({})", designators(cx, resistors.iter().copied()))
        };
        (
            asks.clone(),
            format!(
                "{phy} asks for {asks} in series with USB D+ and D-, but the lines to {far} have {has}"
            ),
            "the resistor the datasheet gives in each line, close to the transceiver",
        )
    };
    let mut finding = cx
        .finding(&META)
        .part(port.phy)
        .parts(resistors)
        .nets(port.lines.iter().map(|l| l.net))
        .related_parts([port.far])
        .message(message)
        .fact(
            format!("{phy} series resistor"),
            asks,
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        )
        .input("usb_series_resistor", wanted);
    for (line, (_, ohms)) in port.lines.iter().zip(&ohms) {
        finding = finding.input(format!("{}.ohms", b.pin_name(line.pin)), ohms);
    }
    Some(finding.fix(fix).build())
}

/// The resistors in a line, 0 Ω links left out
fn resistors<'a>(cx: &'a Ctx, line: &'a UsbLine) -> impl Iterator<Item = PartId> + 'a {
    line.path
        .edges
        .iter()
        .map(move |i| &cx.conduction().edges[*i])
        .filter(|e| matches!(e.element, Element::Resistor(Some(ohms)) if ohms > 0.0))
        .map(|e| e.part)
}

/// `22 Ω`, or `22 Ω (D+) and 33 Ω (D-)` where the lines differ
fn shown(ohms: &[(Half, f64)]) -> String {
    let of = |half: Half| -> Vec<String> {
        let mut values: Vec<String> = ohms
            .iter()
            .filter(|(h, _)| *h == half)
            .map(|(_, o)| format_si(*o, Unit::Ohm))
            .collect();
        values.sort();
        values.dedup();
        values
    };
    let (plus, minus) = (of(Half::Pos).join(" and "), of(Half::Neg).join(" and "));
    if plus == minus {
        plus
    } else {
        format!("{plus} (D+) and {minus} (D-)")
    }
}

inventory::submit!(Registered(&Hs5));

#[cfg(test)]
mod tests {
    #[test]
    fn resistors_against_the_datasheet() {
        // U1 needs none and has 22 Ω, U3 asks for 22 Ω and has none, U4 asks for 22 Ω and has 100 Ω. Right: U2
        // with 0 Ω links, U5 with its 22 Ω, U6 without part data
        let found = crate::testing::fingerprints(&super::Hs5, "hs-5_usb_series_resistors");
        assert_eq!(
            found,
            [
                "HS-5:net /U1_DM|net /U1_DP|part R1|part R2|part U1",
                "HS-5:net /U3_DM|net /U3_DP|part U3",
                "HS-5:net /U4_DM|net /U4_DP|part R5|part R6|part U4",
            ],
            "{found:?}"
        );
    }
}
