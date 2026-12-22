//! `CLK-4` Load on a crystal pin used as an IO that is more than the pin gives

use crate::drv::drv_18::led_colour;
use crate::meta::*;
use crate::mux::mux_pins::{functions, shown};
use crate::rate::rate_11_supply::database;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};

pub struct Clk4;

static META: CheckMeta = CheckMeta {
    id: "CLK-4",
    category: "CLK",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinFunctions,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "red_forward",
            default: 2.2,
            unit: "V",
            doc: "the highest usual forward voltage of a red, orange, amber or yellow LED without part data",
            choices: &[],
        },
        Param {
            name: "green_forward",
            default: 3.3,
            unit: "V",
            doc: "the highest usual forward voltage of a green LED without part data",
            choices: &[],
        },
        Param {
            name: "blue_forward",
            default: 3.5,
            unit: "V",
            doc: "the highest usual forward voltage of a blue or white LED, or one of no stated colour, without part data",
            choices: &[],
        },
    ],
};

/// The most parts followed from the pin to a rail or ground
const PARTS_MAX: usize = 4;

/// A way from the pin through resistors and LEDs to a rail or ground
#[derive(Clone)]
struct Way {
    end: NetId,
    /// `None` when a resistor's value does not read
    ohms: Option<f64>,
    nets: Vec<NetId>,
    parts: Vec<PartId>,
    leds: Vec<Edge>,
}

/// What a pin sinks through one way
struct Sunk {
    way: Way,
    amps: f64,
    /// Each LED with its forward voltage and what states it
    drops: Vec<(PartId, f64, Provenance)>,
}

impl Check for Clk4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The oscillator pins of an MCU, and the pins its datasheet rules out as a current source, that are used as an
    /// IO: an LED that the pin would have to supply, and an LED or a pull-up that makes it sink more than it can.
    /// Above the pin's absolute maximum `LOGIC-6` speaks.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.mcu_pins()
            .pins
            .keys()
            .filter_map(|pin| judge(cx, *pin))
            .collect()
    }
}

/// Whether the vendor data gives the pin a crystal function
fn is_oscillator(cx: &Ctx, pin: PinId) -> bool {
    functions(cx, pin).is_some_and(|signals| {
        signals.iter().any(|s| {
            s.peripheral == "RCC"
                && matches!(
                    s.signal.as_str(),
                    "OSC_IN" | "OSC_OUT" | "OSC32_IN" | "OSC32_OUT"
                )
        })
    })
}

fn judge(cx: &Ctx, pin: PinId) -> Option<Finding> {
    let p = cx.pins().get(pin)?;
    let no_source = p.current_source.as_ref().filter(|fact| !fact.value);
    if cx.pins().what(pin) != Some(PinUse::Gpio) || (no_source.is_none() && !is_oscillator(cx, pin))
    {
        return None;
    }
    let net = cx.board().pin(pin).net?;
    if cx.power().is_power_net(net) {
        return None;
    }
    if let Some(fact) = no_source
        && let Some(way) = ways(cx, net, true).into_iter().find(|w| !w.leds.is_empty())
    {
        return Some(sourced(cx, pin, fact, &way));
    }
    let limit = p.sink_current.as_ref()?;
    let drives = is_read(cx, pin, net);
    let worst = ways(cx, net, false)
        .into_iter()
        .filter(|way| drives || !way.leds.is_empty())
        .filter_map(|way| sunk(cx, way))
        .max_by(|a, b| a.amps.total_cmp(&b.amps))?;
    let over_max = p
        .current_max
        .as_ref()
        .is_some_and(|max| worst.amps > max.value);
    (worst.amps > limit.value && !over_max).then(|| overloaded(cx, pin, limit, &worst))
}

/// Whether an input of another part reads the net, so that the pin surely drives it
fn is_read(cx: &Ctx, pin: PinId, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net).any(|p| {
        let part = b.pin(p).part;
        part != b.pin(pin).part && cx.fitted(part) && cx.pins().drive(p) == Some(Drive::Input)
    })
}

/// The ways current leaves the pin to a ground (`sources`), or comes into it from a rail
fn ways(cx: &Ctx, net: NetId, sources: bool) -> Vec<Way> {
    let power = cx.power();
    let mut out = Vec::new();
    let mut open = vec![Way {
        end: net,
        ohms: Some(0.0),
        nets: vec![net],
        parts: Vec::new(),
        leds: Vec::new(),
    }];
    while let Some(way) = open.pop() {
        if power.is_power_net(way.end) {
            if power.is_ground(way.end) == sources {
                out.push(way);
            }
            continue;
        }
        if way.parts.len() >= PARTS_MAX {
            continue;
        }
        for edge in cx.conduction().edges_at(way.end) {
            let far = edge.far(way.end);
            if way.nets.contains(&far) {
                continue;
            }
            let mut next = way.clone();
            match edge.element {
                Element::Resistor(ohms) => next.ohms = next.ohms.zip(ohms).map(|(a, b)| a + b),
                Element::Ferrite | Element::Short | Element::Fuse => {}
                Element::Diode if (way.end == edge.a) == sources && is_led(cx, edge) => {
                    next.leds.push(*edge);
                }
                _ => continue,
            }
            next.end = far;
            next.nets.push(far);
            next.parts.push(edge.part);
            open.push(next);
        }
    }
    out
}

/// Whether a diode of a part is an LED: the part's class, or the colour its pin names state in a part of several
fn is_led(cx: &Ctx, diode: &Edge) -> bool {
    cx.classes().get(diode.part).is_led() || led_colour(cx, diode).is_some()
}

/// The current of a way with the pin at 0 V. `None` when it is not known, and without a resistor, which is
/// `DRV-17`'s or a short.
fn sunk(cx: &Ctx, way: Way) -> Option<Sunk> {
    let ohms = way.ohms.filter(|ohms| *ohms > 0.0)?;
    let drops: Vec<(PartId, f64, Provenance)> =
        way.leds.iter().map(|led| forward(cx, led)).collect();
    let across = cx.power_tree().volts(way.end)? - drops.iter().map(|(_, v, _)| v).sum::<f64>();
    (across > 0.0).then_some(Sunk {
        way,
        amps: across / ohms,
        drops,
    })
}

/// An LED's forward voltage: the part database, else the highest usual one of its colour, which gives the least
/// current
fn forward(cx: &Ctx, led: &Edge) -> (PartId, f64, Provenance) {
    if cx.classes().get(led.part).is_led()
        && let Some(entry) = cx.part_data().get(led.part)
        && let Some(figure) = entry.data.figures.get("forward_voltage")
        && let Some(volts) = figure.max.or(figure.typ)
    {
        return (led.part, volts, database(entry));
    }
    let (colour, param) =
        led_colour(cx, led).unwrap_or_else(|| ("no stated colour".to_owned(), "blue_forward"));
    let source = match cx.param_source(&META, param) {
        Provenance::Derived { .. } => Provenance::Assumed {
            rule: format!("highest usual forward voltage by colour ({colour}), CLK-4 default"),
        },
        stated => stated,
    };
    (led.part, cx.param(&META, param), source)
}

/// `3 mA (document, table and page)`
fn with_note(text: String, note: Option<&String>) -> String {
    match note {
        Some(doc) => format!("{text} ({doc})"),
        None => text,
    }
}

fn sourced(cx: &Ctx, pin: PinId, fact: &Fact<bool>, way: &Way) -> Finding {
    let b = cx.board();
    let leds: Vec<PartId> = way.leds.iter().map(|led| led.part).collect();
    cx.finding(&META)
        .pin(pin)
        .parts(leds.iter().copied())
        .related_parts(way.parts.iter().copied())
        .message(format!(
            "{} supplies LED {}, but its datasheet rules the pin out as a current source",
            shown(b, pin),
            designators(cx, leds)
        ))
        .fact(
            format!("{} as a current source", shown(b, pin)),
            with_note("not allowed".to_owned(), fact.note.as_ref()),
            fact.source.clone(),
        )
        .fix("move the LED to another pin; use this one for a slow input or a light logic load")
        .build()
}

fn overloaded(cx: &Ctx, pin: PinId, limit: &Fact<f64>, load: &Sunk) -> Finding {
    let b = cx.board();
    let rail = load.way.end;
    let most = format_si(limit.value, Unit::Ampere);
    let amps = format!("{:.1e}", load.amps).parse().unwrap_or(load.amps);
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .parts(load.way.parts.iter().copied())
        .related_nets([rail])
        .message(format!(
            "{} sinks about {} from {} through {}, more than the {most} that this pin gives",
            shown(b, pin),
            format_si(amps, Unit::Ampere),
            b.net(rail).name,
            designators(cx, load.way.parts.iter().copied())
        ))
        .fact(
            format!("{} sink current", shown(b, pin)),
            with_note(most.clone(), limit.note.as_ref()),
            limit.source.clone(),
        )
        .input("sink_current", limit.value)
        .input("current", load.amps);
    if let Some(volts) = cx.power_tree().voltage(rail) {
        f = f.fact(
            format!("{} voltage", b.net(rail).name),
            format_si(volts.value.0.nominal, Unit::Volt),
            volts.source.clone(),
        );
    }
    for (led, volts, source) in &load.drops {
        f = f.fact(
            format!("{} forward voltage", b.part(*led).designator),
            format_si(*volts, Unit::Volt),
            source.clone(),
        );
    }
    f.fix("move the load to another pin, or a larger resistor")
        .build()
}

inventory::submit!(Registered(&Clk4));

#[cfg(test)]
mod tests {
    #[test]
    fn loads_on_crystal_pins() {
        // PC13 of U1 supplies an LED, PC14 sinks 11 mA from one, PC15 drives an input against 330 Ω. Right: U2 with an
        // LED at 1.1 mA into PC13, an input with a pull-down on PC14, an open PC15 and an LED on PA8; U3 with its
        // crystal
        let found = crate::testing::fingerprints(&super::Clk4, "clk-4_crystal_pin_loads");
        assert_eq!(
            found,
            [
                "CLK-4:part D1|pin U1.2",
                "CLK-4:part D2|part R2|pin U1.3",
                "CLK-4:part R3|pin U1.4",
            ],
            "{found:?}"
        );
    }
}
