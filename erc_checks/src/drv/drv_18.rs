//! `DRV-18` LED forward voltage above its rail

use super::designators;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Drv18;

static META: CheckMeta = CheckMeta {
    id: "DRV-18",
    category: "DRV",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "red_forward",
            default: 1.8,
            unit: "V",
            doc: "the lowest usual forward voltage of a red, orange, amber or yellow LED without part data",
            choices: &[],
        },
        Param {
            name: "green_forward",
            default: 2.0,
            unit: "V",
            doc: "the lowest usual forward voltage of a green LED without part data",
            choices: &[],
        },
        Param {
            name: "blue_forward",
            default: 2.8,
            unit: "V",
            doc: "the lowest usual forward voltage of a blue or white LED without part data",
            choices: &[],
        },
    ],
};

/// The most parts followed from an LED to what feeds or sinks it
const PARTS_MAX: usize = 32;

/// Colour words and the threshold that stands for them
const COLOURS: &[(&str, &str)] = &[
    ("red", "red_forward"),
    ("orange", "red_forward"),
    ("amber", "red_forward"),
    ("yellow", "red_forward"),
    ("green", "green_forward"),
    ("blue", "blue_forward"),
    ("white", "blue_forward"),
];

/// The colour a multi-colour LED's pin name starts with (`GK`, `RA`)
const PIN_COLOURS: &[(char, &str)] = &[
    ('R', "red_forward"),
    ('Y', "red_forward"),
    ('G', "green_forward"),
    ('B', "blue_forward"),
    ('W', "blue_forward"),
];

/// Where a chain of LEDs ends
enum End {
    /// A rail or a ground
    Power(NetId),
    /// The only IC pin on the net
    Pin(PinId),
}

/// A voltage and what states it
struct Volts {
    value: f64,
    source: Provenance,
}

/// An LED's forward voltage with where it is from
struct Forward {
    volts: f64,
    shown: String,
    source: Provenance,
}

impl Check for Drv18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// LEDs in series, with resistors, ferrites, fuses and transistor channels between them, from a rail of known
    /// voltage or a logic pin of a known supply down to a ground, a rail or an IC pin, whose forward voltages add
    /// up to what is across them or more. A chain that branches, or ends anywhere else (a boost converter's or LED
    /// driver's output, a connector), is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut done: BTreeSet<(PinId, PinId)> = BTreeSet::new();
        let mut out = Vec::new();
        for led in cx.conduction().edges.iter().filter(|e| is_led(cx, e)) {
            if done.contains(&led.pins) {
                continue;
            }
            let mut string = vec![*led];
            let top = follow(cx, led, true, &mut string);
            let bottom = follow(cx, led, false, &mut string);
            done.extend(string.iter().map(|e| e.pins));
            if let (Some(top), Some(bottom)) = (top, bottom) {
                out.extend(judge(cx, &string, &top, &bottom));
            }
        }
        out
    }
}

/// An LED's edge, from its anode to its cathode
fn is_led(cx: &Ctx, edge: &Edge) -> bool {
    edge.element == Element::Diode && cx.classes().get(edge.part).is_led()
}

/// Follows the chain from an LED's anode up or from its cathode down, adding the LEDs on the way to `string`.
/// `None` where the chain branches or ends at something that is neither power nor an IC pin.
fn follow(cx: &Ctx, led: &Edge, up: bool, string: &mut Vec<Edge>) -> Option<End> {
    let b = cx.board();
    let power = cx.power();
    let mut net = if up { led.a } else { led.b };
    let mut from = led.part;
    let mut seen = BTreeSet::from([net]);
    for _ in 0..PARTS_MAX {
        if power.switching_nodes.contains(&net) {
            return None;
        }
        if power.is_power_net(net) {
            return Some(End::Power(net));
        }
        let others: Vec<PinId> = net_pins(b, net)
            .filter(|p| {
                let part = b.pin(*p).part;
                let class = cx.classes().get(part);
                part != from
                    && cx.fitted(part)
                    && !class.is_capacitor()
                    && class != PartClass::TestPoint
            })
            .collect();
        let first = *others.first()?;
        let next = b.pin(first).part;
        if others.iter().any(|p| b.pin(*p).part != next) {
            return None;
        }
        let steps: Vec<&Edge> = cx
            .conduction()
            .edges_at(net)
            .filter(|e| e.part == next)
            .filter(|e| match e.element {
                Element::Resistor(_)
                | Element::Ferrite
                | Element::Short
                | Element::Fuse
                | Element::Transistor { .. } => true,
                Element::Diode => is_led(cx, e) && net == if up { e.b } else { e.a },
                _ => false,
            })
            .collect();
        match steps[..] {
            [step] => {
                if step.element == Element::Diode {
                    string.push(*step);
                }
                net = step.far(net);
                from = next;
                if !seen.insert(net) {
                    return None;
                }
            }
            [] if others.len() == 1 && cx.classes().get(next).is_ic() => {
                return Some(End::Pin(first));
            }
            _ => return None,
        }
    }
    None
}

fn judge(cx: &Ctx, string: &[Edge], top: &End, bottom: &End) -> Option<Finding> {
    let b = cx.board();
    let (from, high) = highest(cx, top)?;
    let low = lowest(cx, bottom)?;
    let across = high.value - low.as_ref().map_or(0.0, |v| v.value);
    if across <= 0.0 {
        return None;
    }
    let forward: Vec<Forward> = string
        .iter()
        .map(|led| forward(cx, led))
        .collect::<Option<_>>()?;
    let total: f64 = forward.iter().map(|f| f.volts).sum();
    if total < across - 1e-9 {
        return None;
    }
    let volts = |v: f64| format_si(v, Unit::Volt);
    let leds: BTreeSet<PartId> = string.iter().map(|e| e.part).collect();
    let one = string.len() == 1;
    let mut finding = cx
        .finding(&META)
        .parts(leds.iter().copied())
        .message(format!(
            "{} {} {} forward, but {from} gives at most {}: {}",
            designators(cx, leds.iter().copied()),
            if one { "needs" } else { "in series need" },
            volts(total),
            volts(across),
            if one {
                "it never lights, or only faintly"
            } else {
                "they never light, or only faintly"
            }
        ))
        .fact(format!("{from} voltage"), volts(high.value), high.source)
        .input("across", across)
        .input("forward", total);
    if let End::Power(net) = bottom
        && let Some(low) = low
    {
        finding = finding.related_nets([*net]).fact(
            format!("{} voltage", b.net(*net).name),
            volts(low.value),
            low.source,
        );
    }
    finding = match top {
        End::Power(net) => finding.related_nets([*net]),
        End::Pin(pin) => finding.related_pins([*pin]).related_nets(
            cx.pins()
                .get(*pin)
                .and_then(|p| p.supply.as_ref())
                .map(|s| s.value),
        ),
    };
    for (led, f) in string.iter().zip(forward) {
        // Another diode of the package may be in a chain of its own
        if diodes(cx, led.part) > 1 {
            finding = finding.pins([led.pins.0, led.pins.1]);
        }
        finding = finding.fact(
            format!("{} forward voltage", b.part(led.part).designator),
            f.shown,
            f.source,
        );
    }
    Some(
        finding
            .fix("a higher rail with a transistor that switches the LED, a colour with a lower forward voltage, or a boosting LED driver")
            .build(),
    )
}

/// The highest voltage at the top of a chain with the name of what gives it: a rail's, or the supply of a logic
/// output
fn highest(cx: &Ctx, top: &End) -> Option<(String, Volts)> {
    let b = cx.board();
    let (name, rail) = match top {
        End::Power(net) => (b.net(*net).name.clone(), *net),
        End::Pin(pin) => {
            let class = cx.classes().get(b.pin(*pin).part);
            let drives = matches!(
                cx.pins().drive(*pin),
                Some(Drive::PushPull | Drive::Tristate | Drive::Bidirectional)
            );
            if !drives || !(class.is_programmable() || matches!(class, PartClass::Logic { .. })) {
                return None;
            }
            let supply = cx.pins().get(*pin)?.supply.as_ref()?.value;
            let name = format!("{} on {}", b.pin_name(*pin), b.net(supply).name);
            (name, supply)
        }
    };
    if cx.power().is_ground(rail) {
        return None;
    }
    let fact = cx.power_tree().voltage(rail)?;
    Some((
        name,
        Volts {
            value: fact.value.0.max,
            source: fact.source.clone(),
        },
    ))
}

/// The voltage at the bottom of a chain: `Some(None)` for a ground or an IC pin that sinks to it, the lowest
/// voltage of a rail, `None` when it is not known
fn lowest(cx: &Ctx, bottom: &End) -> Option<Option<Volts>> {
    match bottom {
        End::Power(net) if cx.power().is_ground(*net) => Some(None),
        End::Power(net) => {
            let fact = cx.power_tree().voltage(*net)?;
            Some(Some(Volts {
                value: fact.value.0.min,
                source: fact.source.clone(),
            }))
        }
        // An inverting converter may pull its pin below ground
        End::Pin(pin) => {
            let class = cx.classes().get(cx.board().pin(*pin).part);
            (!class.is_regulator()).then_some(None)
        }
    }
}

/// The diodes of a part
fn diodes(cx: &Ctx, part: PartId) -> usize {
    let edges = &cx.conduction().edges;
    edges
        .iter()
        .filter(|e| e.part == part && e.element == Element::Diode)
        .count()
}

/// An LED's typical forward voltage from the part database, else the lowest usual one of its colour, an estimate
fn forward(cx: &Ctx, led: &Edge) -> Option<Forward> {
    let single = diodes(cx, led.part) == 1;
    if single
        && let Some(entry) = cx.part_data().get(led.part)
        && let Some(figure) = entry.data.figures.get("forward_voltage")
        && let Some(volts) = figure.typ.or(figure.min)
    {
        return Some(Forward {
            volts,
            shown: format!("{} ({})", format_si(volts, Unit::Volt), figure.doc),
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        });
    }
    let (colour, param) = if single {
        part_colour(cx, led.part)?
    } else {
        pin_colour(cx, led)?
    };
    let volts = cx.param(&META, param);
    let source = match cx.param_source(&META, param) {
        Provenance::Derived { .. } => Provenance::Assumed {
            rule: format!("lowest usual forward voltage by colour ({colour}), DRV-18 default"),
        },
        stated => stated,
    };
    Some(Forward {
        volts,
        shown: format_si(volts, Unit::Volt),
        source,
    })
}

/// The colour an LED's part text states, or its pin names in a part of several, with the threshold of this check
/// that stands for it (`red_forward`, `green_forward`, `blue_forward`)
pub(crate) fn led_colour(cx: &Ctx, led: &Edge) -> Option<(String, &'static str)> {
    if diodes(cx, led.part) == 1 {
        part_colour(cx, led.part)
    } else {
        pin_colour(cx, led)
    }
}

/// The colour a part's value, description or symbol name states; `None` for several that differ in voltage
fn part_colour(cx: &Ctx, part: PartId) -> Option<(String, &'static str)> {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p
        .symbol
        .map_or("", |s| b.symbols[s.index()].description.as_str());
    let text = format!(
        "{} {} {symbol} {}",
        cx.view().value_text(part).unwrap_or(""),
        cx.view().field(part, "Description").unwrap_or(""),
        p.lib_id
    )
    .to_lowercase();
    let mut found: Option<(String, &'static str)> = None;
    for word in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let Some((colour, param)) = COLOURS.iter().find(|(colour, _)| *colour == word) else {
            continue;
        };
        if found.as_ref().is_some_and(|(_, other)| other != param) {
            return None;
        }
        if found.is_none() {
            found = Some(((*colour).to_owned(), *param));
        }
    }
    found
}

/// The colour in the pin names of one diode of a multi-colour LED
fn pin_colour(cx: &Ctx, led: &Edge) -> Option<(String, &'static str)> {
    [led.pins.0, led.pins.1].into_iter().find_map(|pin| {
        let name = &cx.board().pin(pin).name;
        let (_, param) = PIN_COLOURS.iter().find(|(letter, _)| {
            name.strip_prefix(*letter)
                .is_some_and(|rest| matches!(rest, "A" | "K"))
        })?;
        Some((format!("pin {name}"), *param))
    })
}

inventory::submit!(Registered(&Drv18));

#[cfg(test)]
mod tests {
    #[test]
    fn leds_above_their_rail() {
        // D1 white on 1.8 V, D2 and D3 red in series on 3.3 V, D5 a blue one at a pin of an MCU on 2.5 V. Right or not
        // judged: D4 (3.2 V on 3.3 V), D6 (red at the MCU), D7 and D8 (green in series on 5 V into a driver's sink),
        // D9 (no colour), D10 (fed by an LED driver)
        let found = crate::testing::fingerprints(&super::Drv18, "drv-18_led_forward_voltage");
        assert_eq!(
            found,
            ["DRV-18:part D1", "DRV-18:part D2|part D3", "DRV-18:part D5"],
            "{found:?}"
        );
    }
}
