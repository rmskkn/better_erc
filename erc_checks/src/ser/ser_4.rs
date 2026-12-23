//! `SER-4` LVDS without terminators

use super::bus_termination::{Ohms, Way, is_connector, unfitted, unread, ways};
use super::bus_transceiver::wired;
use super::line_resistance::{Current, between};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::{LvdsInput, PartEntry};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser4;

static META: CheckMeta = CheckMeta {
    id: "SER-4",
    category: "SER",
    severity: Severity::Error,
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
        Param {
            name: "tolerance",
            default: 0.2,
            unit: "",
            doc: "how far outside the datasheet's range a resistance still counts as a termination, as a fraction",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 47.0,
            unit: "ohm",
            doc: "the largest resistor in series with a line that the line is followed through",
            choices: &[],
        },
    ],
};

/// The input of an LVDS receiver
struct Receiver {
    part: PartId,
    /// The two pins, the one the data describes first
    pins: [PinId; 2],
    /// The resistance the datasheet asks for between them, lowest and highest; `None` when it is inside the part
    asked: Option<(f64, f64)>,
    source: Provenance,
}

/// The nets of the two lines of a pair, over the parts in series with them
type Pair = [BTreeSet<NetId>; 2];

impl Check for Ser4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pairs at the inputs of LVDS receivers, by their data: no receiver on the pair with a termination inside, and
    /// no resistor of the datasheet's range from one line to the other. An input that nothing drives is left alone, and
    /// a pair that enters and leaves by two connectors, which may end on another board.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let series_max = cx.param(&META, "max_series");
        let mut pairs: BTreeMap<Pair, Vec<Receiver>> = BTreeMap::new();
        for (part, entry) in &cx.part_data().entries {
            for data in &entry.data.pins {
                let Some(input) = &data.lvds_input else {
                    continue;
                };
                let Some(receiver) = receiver(cx, *part, entry, &data.names, input) else {
                    continue;
                };
                if let Some(pair) = pair(cx, &receiver, series_max) {
                    pairs.entry(pair).or_default().push(receiver);
                }
            }
        }
        pairs
            .iter()
            .filter_map(|(pair, receivers)| judge(cx, pair, receivers, series_max))
            .collect()
    }
}

/// The input as the symbol has it; `None` when a name does not give one pin or the data no resistance
fn receiver(
    cx: &Ctx,
    part: PartId,
    entry: &PartEntry,
    names: &[String],
    input: &LvdsInput,
) -> Option<Receiver> {
    let one = |names: &[String]| match named_pins(cx.view(), part, names).as_slice() {
        [pin] => Some(*pin),
        _ => None,
    };
    let asked = match &input.termination {
        Some(figure) => Some((figure.min.or(figure.typ)?, figure.max.or(figure.typ)?)),
        None => None,
    };
    Some(Receiver {
        part,
        pins: [one(names)?, one(std::slice::from_ref(&input.pair))?],
        asked,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// The lines of a receiver; `None` when one is open or on a rail, or the two meet
fn pair(cx: &Ctx, receiver: &Receiver, series_max: f64) -> Option<Pair> {
    let line = |pin: PinId| {
        let net = cx.board().pin(pin).net?;
        (!cx.power().is_power_net(net)).then(|| wired(cx, net, series_max))
    };
    let pair = [line(receiver.pins[0])?, line(receiver.pins[1])?];
    pair[0].is_disjoint(&pair[1]).then_some(pair)
}

fn judge(cx: &Ctx, pair: &Pair, receivers: &[Receiver], series_max: f64) -> Option<Finding> {
    // Every receiver has to ask for a resistor: one with its own terminates the pair
    let asked: Vec<(f64, f64)> = receivers.iter().map(|r| r.asked).collect::<Option<_>>()?;
    let (min, max) = asked
        .into_iter()
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    if !driven(cx, pair, receivers) {
        return None;
    }
    let tolerance = cx.param(&META, "tolerance");
    let ohms = Ohms {
        min: min * (1.0 - tolerance),
        max: max * (1.0 + tolerance),
        series_max,
    };
    if ways(cx, pair, ohms)
        .iter()
        .any(|way| terminates(cx, way, ohms))
        || between(cx, pair, Current::Edge)
            .is_some_and(|all| (ohms.min..=ohms.max).contains(&all.ohms))
    {
        return None;
    }
    let unfitted = unfitted(cx, pair);
    let tail = if unfitted.is_empty() {
        String::new()
    } else {
        format!(
            "; {} between the lines is not fitted",
            designators(cx, unfitted.iter().copied())
        )
    };
    let pins: Vec<PinId> = receivers.iter().flat_map(|r| r.pins).collect();
    let range = format!(
        "{} to {}",
        format_si(min, Unit::Ohm),
        format_si(max, Unit::Ohm)
    );
    let mut finding = cx
        .finding(&META)
        .pins(pins.iter().copied())
        .related_parts(receivers.iter().map(|r| r.part))
        .related_parts(unfitted)
        .related_nets(pair.iter().flatten().copied())
        .message(format!(
            "LVDS input {}: no termination joins the two lines{tail}; without it the driver's current makes no defined voltage at the receiver",
            pin_list(cx, &pins)
        ));
    for r in receivers {
        finding = finding.fact(
            format!("resistor {} needs", designators(cx, [r.part])),
            &range,
            r.source.clone(),
        );
    }
    Some(
        finding
            .fix("100 Ω between the two lines, at the receiver's pins; at the last receiver when several share the pair")
            .build(),
    )
}

/// Whether both lines, also over coupling capacitors, lead to an IC or a connector besides the receivers, and do not
/// just pass through the board from one connector to another
fn driven(cx: &Ctx, pair: &Pair, receivers: &[Receiver]) -> bool {
    let b = cx.board();
    let sources = |line: &BTreeSet<NetId>| -> BTreeSet<PartId> {
        let coupled = line.iter().copied().flat_map(|net| {
            cx.conduction()
                .edges_at(net)
                .filter(|e| matches!(e.element, Element::Capacitor(_)))
                .map(move |e| e.far(net))
                .filter(|n| !cx.power().is_power_net(*n))
        });
        line.iter()
            .copied()
            .chain(coupled)
            .flat_map(|n| net_pins(b, n))
            .map(|p| b.pin(p).part)
            .filter(|p| cx.fitted(*p) && receivers.iter().all(|r| r.part != *p))
            .filter(|p| {
                let class = cx.classes().get(*p);
                class.is_ic() || class.is_programmable() || is_connector(cx, *p)
            })
            .collect()
    };
    let [first, second] = [sources(&pair[0]), sources(&pair[1])];
    let both: Vec<PartId> = first.intersection(&second).copied().collect();
    let connectors = both.iter().filter(|p| is_connector(cx, **p)).count();
    !both.is_empty() && connectors < 2
}

/// Whether a way between the lines is a termination, also one behind a switch or of a value that does not read. A way
/// over a connector or an IC belongs to another pair.
fn terminates(cx: &Ctx, way: &Way, ohms: Ohms) -> bool {
    let foreign = way.parts.iter().any(|p| {
        is_connector(cx, *p) || matches!(cx.classes().get(*p), PartClass::Ic | PartClass::Unknown)
    });
    !foreign && (way.ohms >= ohms.min || unread(cx, &way.parts))
}

inventory::submit!(Registered(&Ser4));

#[cfg(test)]
mod tests {
    #[test]
    fn receiver_inputs() {
        // U1 has no resistor, U4 one that is not fitted, U7 none beside the terminated pair on the same connector.
        // Right: U2 with its resistor, U3 with one inside, U5 beside the self-terminated U6, U8 with an open input,
        // U9 with two 200 Ω in parallel
        let found = crate::testing::fingerprints(&super::Ser4, "ser-4_lvds_termination");
        assert_eq!(
            found,
            [
                "SER-4:pin U1.1|pin U1.2",
                "SER-4:pin U4.3|pin U4.4",
                "SER-4:pin U7.1|pin U7.2",
            ],
            "{found:?}"
        );
    }
}
