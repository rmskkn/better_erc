//! `RAIL-26` Asynchronous converter rectifying through a slow diode or a body diode

use crate::losses::datasheet;
use crate::meta::*;
use crate::rate::rate_11_supply::part_number;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::class::DiodeKind;
use erc_model::{NetId, PartClass, PartId, Provenance};

pub struct Rail26;

static META: CheckMeta = CheckMeta {
    id: "RAIL-26",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_recovery",
        default: 100.0,
        unit: "ns",
        doc: "the longest reverse recovery time of a diode that rectifies for a switching converter",
        choices: &[],
    }],
};

/// What a symbol or a part's description calls a diode made for the mains frequency
const SLOW_WORDS: &[&str] = &[
    "general purpose rectifier",
    "general-purpose rectifier",
    "standard recovery",
    "standard rectifier",
];

/// The words that say otherwise
const FAST_WORDS: &[&str] = &["fast", "schottky", "switching"];

impl Check for Rail26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The diodes and transistors that carry the inductor current of each converter while its switch is off: from
    /// ground or the negative output into the switching node of a step-down or inverting one, from the switching node
    /// to the output of a step-up one. Then the converters that need such a diode and have nothing there.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for c in &cx.power_tree().converters {
            let Some(node) = c.switch_node else {
                continue;
            };
            let found = rectifiers(cx, c, node);
            out.extend(found.iter().filter_map(|e| slow_diode(cx, c, node, e)));
            out.extend(found.iter().filter_map(|e| body_diode(cx, c, node, e)));
            if found.is_empty() {
                out.extend(missing(cx, c, node));
            }
        }
        out
    }
}

/// The diodes and body diodes in the place of the rectifier
fn rectifiers<'c>(cx: &'c Ctx, c: &Converter, node: NetId) -> Vec<&'c Edge> {
    cx.conduction()
        .edges_at(node)
        .filter(|e| {
            matches!(e.element, Element::Diode | Element::BodyDiode)
                && !cx.classes().get(e.part).is_led()
                && e.part != c.part
                && match c.kind {
                    ConverterKind::Boost => e.a == node && Some(e.b) == c.output,
                    ConverterKind::Buck | ConverterKind::Switching => {
                        e.b == node && (cx.power().is_ground(e.a) || Some(e.a) == c.output)
                    }
                    _ => false,
                }
        })
        .collect()
}

/// What says that a diode is slow
struct Slow {
    /// `takes 1800 ns to recover`
    how: String,
    fact: (&'static str, String),
    source: Provenance,
}

/// The recovery time in the part data against the limit; without one, what the part is described as
fn slow(cx: &Ctx, part: PartId) -> Option<Slow> {
    let figure = cx
        .part_data()
        .get(part)
        .and_then(|entry| entry.data.figures.get("reverse_recovery"));
    if let Some(figure) = figure {
        let seconds = figure.max.or(figure.typ).or(figure.min)?;
        if seconds <= cx.param(&META, "max_recovery") * 1e-9 {
            return None;
        }
        let text = format!("{} ns", (seconds * 1e9).round());
        return Some(Slow {
            how: format!("takes {text} to recover"),
            fact: ("reverse recovery time", text),
            source: datasheet(figure),
        });
    }
    let schottky = PartClass::Diode {
        kind: Some(DiodeKind::Schottky),
    };
    if cx.classes().get(part) == schottky {
        return None;
    }
    let word = described_slow(cx, part)?;
    Some(Slow {
        how: format!("is a {word} diode"),
        fact: ("description", word.to_owned()),
        source: Provenance::Derived {
            rule: "the symbol's or the part's description".to_owned(),
        },
    })
}

fn described_slow(cx: &Ctx, part: PartId) -> Option<&'static str> {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    let text = [
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ]
    .join(" ")
    .to_lowercase();
    if FAST_WORDS.iter().any(|w| text.contains(w)) {
        return None;
    }
    SLOW_WORDS.iter().copied().find(|w| text.contains(w))
}

fn slow_diode(cx: &Ctx, c: &Converter, node: NetId, edge: &Edge) -> Option<Finding> {
    if edge.element != Element::Diode {
        return None;
    }
    let slow = slow(cx, edge.part)?;
    let b = cx.board();
    let who = &b.part(edge.part).designator;
    let (name, value) = slow.fact;
    Some(
        cx.finding(&META)
            .parts([c.part, edge.part])
            .net(node)
            .message(format!(
                "{who} ({}) rectifies for {} on {} and {}: it still conducts backwards when the switch turns on",
                part_number(cx, edge.part),
                b.part(c.part).designator,
                b.net(node).name,
                slow.how
            ))
            .fact(format!("{who} {name}"), &value, slow.source)
            .input(name, &value)
            .fix("a Schottky diode rated for the output current and the voltage of the switching node, or an ultrafast one")
            .build(),
    )
}

/// The finding on a transistor in the rectifier's place that never turns on: its gate is on its own source
fn body_diode(cx: &Ctx, c: &Converter, node: NetId, edge: &Edge) -> Option<Finding> {
    if edge.element != Element::BodyDiode || !never_on(cx, edge) {
        return None;
    }
    let b = cx.board();
    let who = &b.part(edge.part).designator;
    Some(
        cx.finding(&META)
            .parts([c.part, edge.part])
            .net(node)
            .message(format!(
                "{who} rectifies for {} on {} through its body diode, because its gate is tied to its source: the diode drops more than a Schottky diode and recovers slowly",
                b.part(c.part).designator,
                b.net(node).name
            ))
            .fix("a Schottky diode in its place, or a controller that drives the gate")
            .build(),
    )
}

/// Whether the gate is on the source's net, itself or through a resistor with nothing else on it
fn never_on(cx: &Ctx, edge: &Edge) -> bool {
    let b = cx.board();
    let transistors = cx.pins().transistors(cx.view(), edge.part);
    let [transistor] = &transistors[..] else {
        return false;
    };
    let Some(gate) = b.pin(transistor.control).net else {
        return false;
    };
    let sources: Vec<NetId> = transistor
        .source
        .iter()
        .filter_map(|p| b.pin(*p).net)
        .collect();
    if sources.contains(&gate) {
        return true;
    }
    let mut others = net_pins(b, gate)
        .filter(|p| *p != transistor.control && cx.fitted(b.pin(*p).part))
        .peekable();
    others.peek().is_some()
        && others.all(|p| {
            cx.conduction().edges_at(gate).any(|e| {
                e.part == b.pin(p).part
                    && matches!(e.element, Element::Resistor(_))
                    && sources.contains(&e.far(gate))
            })
        })
}

/// The finding on a converter whose datasheet asks for a diode, with only an inductor, capacitors and resistors on its
/// switching node
fn missing(cx: &Ctx, c: &Converter, node: NetId) -> Option<Finding> {
    let entry = cx.part_data().get(c.part)?;
    let needs = entry
        .data
        .pins
        .iter()
        .find(|p| p.external_rectifier == Some(true))?;
    let b = cx.board();
    let bare = net_pins(b, node)
        .map(|p| b.pin(p).part)
        .filter(|p| *p != c.part && cx.fitted(*p))
        .all(|p| {
            matches!(
                cx.classes().get(p),
                PartClass::Inductor
                    | PartClass::Capacitor { .. }
                    | PartClass::Resistor
                    | PartClass::TestPoint
            )
        });
    if !bare || !matches!(c.kind, ConverterKind::Buck) {
        return None;
    }
    let who = &b.part(c.part).designator;
    let node_name = &b.net(node).name;
    Some(
        cx.finding(&META)
            .part(c.part)
            .net(node)
            .message(format!(
                "{who} ({}) has no low-side switch of its own, and no diode leads from ground to {node_name}: the inductor current has no path when the switch turns off",
                part_number(cx, c.part)
            ))
            .fact(
                format!("{who} rectifier"),
                "outside the part",
                Provenance::Datasheet {
                    doc: needs.doc.clone(),
                },
            )
            .fix("a Schottky diode from ground to the switching node, close to the part")
            .build(),
    )
}

inventory::submit!(Registered(&Rail26));

#[cfg(test)]
mod tests {
    use super::Rail26;
    use crate::testing::fingerprints;

    #[test]
    fn slow_and_missing_rectifiers() {
        // D1 recovers in 1.8 µs, as does D9, drawn with a Schottky symbol; U3 has no diode; Q5 has its gate on its
        // source; D7 is described as a general purpose rectifier, at the output of a boost converter. Right or not
        // judged: D2 (Schottky), D4 (15 ns), U6 (synchronous) and D8 (a diode that nothing says more about)
        let found = fingerprints(&Rail26, "rail-26_slow_rectifiers");
        assert_eq!(
            found,
            [
                "RAIL-26:net /SW1|part D1|part U1",
                "RAIL-26:net /SW3|part U3",
                "RAIL-26:net /SW5|part Q5|part U5",
                "RAIL-26:net /SW7|part D7|part U7",
                "RAIL-26:net /SW9|part D9|part U9",
            ],
            "{found:?}"
        );
    }
}
