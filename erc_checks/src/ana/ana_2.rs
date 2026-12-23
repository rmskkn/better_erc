//! `ANA-2` High-impedance analog input next to a clock on a part

use super::adc_levels::{Source, may_be_analog, source, stated_analog};
use super::analog_path::{joined, series_ohms};
use super::connected;
use crate::lvl::level_links::Network;
use crate::meta::*;
use crate::package_pins::PackagePins;
use crate::ser::spi_lines::spi_slaves;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ana2;

static META: CheckMeta = CheckMeta {
    id: "ANA-2",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_source",
            default: 1e3,
            unit: "ohm",
            doc: "the least source resistance of an analog input that a clock beside it disturbs",
            choices: &[],
        },
        Param {
            name: "quiet_capacitance",
            default: 1e-9,
            unit: "F",
            doc: "the least capacitance at the pin that takes up what a neighbour couples in",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 100.0,
            unit: "ohm",
            doc: "the most resistance in series with a clock that still has its edges",
            choices: &[],
        },
    ],
};

/// The rows of a ball grid, without the letters that look like digits
const ROWS: &str = "ABCDEFGHJKLMNPRTUVWY";

/// An analog input that nothing holds against a neighbour's edges
struct Exposed {
    pin: PinId,
    net: NetId,
    /// The resistance it sees its signal through
    ohms: f64,
    /// What says that it is an analog input
    used: Provenance,
}

/// Where a pin is on its package
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// A lead by its number
    Lead(u32),
    /// A ball by its row and column
    Ball(usize, u32),
}

impl Place {
    /// `14`, `C7`, `AB12`
    fn of(number: &str) -> Option<Place> {
        if let Ok(lead) = number.parse() {
            return Some(Place::Lead(lead));
        }
        let digits = number.find(|c: char| c.is_ascii_digit())?;
        let (row, column) = number.split_at(digits);
        let letter = |c: char| ROWS.find(c);
        let mut letters = row.chars();
        let row = match (letters.next(), letters.next(), letters.next()) {
            (Some(only), None, None) => letter(only)?,
            (Some(first), Some(second), None) => {
                (letter(first)? + 1) * ROWS.len() + letter(second)?
            }
            _ => return None,
        };
        Some(Place::Ball(row, column.parse().ok()?))
    }

    /// Whether two pins lie side by side, on a package with `side` leads in a row where that is known
    fn is_beside(self, other: Place, side: Option<u32>) -> bool {
        match (self, other) {
            (Place::Lead(a), Place::Lead(b)) => {
                let row = |lead: u32| side.map(|s| lead.saturating_sub(1) / s);
                a.abs_diff(b) == 1 && row(a) == row(b)
            }
            (Place::Ball(row_a, a), Place::Ball(row_b, b)) => {
                row_a.abs_diff(row_b) + a.abs_diff(b) as usize == 1
            }
            _ => false,
        }
    }
}

/// The leads in one row of a package, by its footprint's name: a quarter of them on a QFP or QFN, else half
fn leads_in_row(footprint: &str) -> Option<u32> {
    let leads = PackagePins::of_footprint(footprint)?.leads;
    let quad = ["QFP", "QFN"].iter().any(|f| footprint.contains(f));
    Some(leads / if quad { 4 } else { 2 }).filter(|side| *side > 0)
}

impl Check for Ana2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins of ICs on a clock net, each with the high-impedance analog inputs on the pins beside it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let clocks = clock_nets(cx);
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let class = cx.classes().get(part);
            // The inputs of an amplifier are low-impedance or held by its feedback
            if !class.is_ic() || matches!(class, PartClass::Opamp | PartClass::Comparator) {
                continue;
            }
            let side = cx.view().field(part, "Footprint").and_then(leads_in_row);
            let placed: Vec<(PinId, Place)> = b
                .part(part)
                .pins
                .iter()
                .filter_map(|pin| Some((*pin, Place::of(&b.pin(*pin).number)?)))
                .collect();
            let mut found: BTreeMap<NetId, (Vec<PinId>, Vec<Exposed>)> = BTreeMap::new();
            for (pin, place) in &placed {
                let Some(net) = b.pin(*pin).net.filter(|net| clocks.contains_key(net)) else {
                    continue;
                };
                let beside: Vec<Exposed> = placed
                    .iter()
                    .filter(|(_, other)| place.is_beside(*other, side))
                    .filter_map(|(other, _)| exposed(cx, *other))
                    .collect();
                if !beside.is_empty() {
                    let (pins, inputs) = found.entry(net).or_default();
                    pins.push(*pin);
                    for input in beside {
                        if inputs.iter().all(|known| known.pin != input.pin) {
                            inputs.push(input);
                        }
                    }
                }
            }
            for (net, (pins, inputs)) in &found {
                out.push(finding(cx, part, *net, &clocks[net], pins, inputs));
            }
        }
        out
    }
}

/// The nets that carry a clock, each with what says so: a clock output or input, or the clock pin of an SPI slave, on
/// the net or behind a small series resistor
fn clock_nets(cx: &Ctx) -> BTreeMap<NetId, Provenance> {
    let b = cx.board();
    let mut pins: Vec<(PinId, Provenance)> = Vec::new();
    for part in cx.view().fitted_components() {
        // A shift register's `ClockIn` may be its latch
        let logic = matches!(cx.classes().get(part), PartClass::Logic { .. });
        for pin in &b.part(part).pins {
            let Some(what) = cx.pins().get(*pin).and_then(|p| p.what.as_ref()) else {
                continue;
            };
            if what.value == PinUse::ClockOut || (what.value == PinUse::ClockIn && !logic) {
                pins.push((*pin, what.source.clone()));
            }
        }
    }
    for slave in spi_slaves(cx) {
        pins.extend(slave.clocks.into_iter().map(|pin| {
            let rule = "clock pin of a part with an SPI chip select".to_owned();
            (pin, Provenance::Derived { rule })
        }));
    }
    let mut out = BTreeMap::new();
    for (pin, said) in pins {
        let Some(net) = connected(cx, Some(pin)) else {
            continue;
        };
        let max_series = cx.param(&META, "max_series");
        for reached in joined(cx, net, max_series, false, &series_ohms).into_keys() {
            if !cx.power().is_power_net(reached) {
                out.entry(reached).or_insert_with(|| said.clone());
            }
        }
    }
    out
}

/// The pin as an analog input that sees its signal through a high resistance with no capacitor beside it: on a divider
/// from a rail, or behind an op-amp
fn exposed(cx: &Ctx, pin: PinId) -> Option<Exposed> {
    if !may_be_analog(cx, pin) {
        return None;
    }
    let net = connected(cx, Some(pin))?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let network = Network::around(cx, net)?;
    let stated = stated_analog(cx, pin);
    let driven = match source(cx, &network.nets, &[pin], net) {
        Source::Amp(output) => Some((cx.board().pin(output).net?, 0.0)),
        // A pull-up alone is on digital lines too
        Source::Resistors
            if network.grounded(cx)
                && (stated.is_some() || !network.pull_up_rails(cx).is_empty()) =>
        {
            None
        }
        Source::Resistors | Source::Unknown => return None,
    };
    if is_held(cx, net) {
        return None;
    }
    let (_, ohms) = network.level_with(cx, driven, net, &|_| Some(0.0))?;
    (ohms >= cx.param(&META, "min_source")).then(|| Exposed {
        pin,
        net,
        ohms,
        used: stated.unwrap_or_else(|| Provenance::Assumed {
            rule: "an analog level on a pin with an ADC input is read by the ADC".to_owned(),
        }),
    })
}

/// Whether the capacitors on the net take up what a neighbour couples in. One whose value does not read counts.
fn is_held(cx: &Ctx, net: NetId) -> bool {
    let mut farads = 0.0;
    for edge in cx.conduction().edges_at(net) {
        match edge.element {
            Element::Capacitor(Some(value)) => farads += value,
            Element::Capacitor(None) => return true,
            _ => {}
        }
    }
    farads >= cx.param(&META, "quiet_capacitance")
}

fn finding(
    cx: &Ctx,
    part: PartId,
    clock: NetId,
    said: &Provenance,
    pins: &[PinId],
    inputs: &[Exposed],
) -> Finding {
    let b = cx.board();
    let clocked: Vec<&str> = pins.iter().map(|p| b.pin(*p).name.as_str()).collect();
    let read: Vec<String> = inputs
        .iter()
        .map(|input| {
            format!(
                "{} ({}, {})",
                b.pin(input.pin).name,
                b.net(input.net).name,
                format_si(input.ohms, Unit::Ohm)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .net(clock)
        .related_pins(pins.iter().copied())
        .related_pins(inputs.iter().map(|input| input.pin))
        .related_nets(inputs.iter().map(|input| input.net))
        .message(format!(
            "the clock {} is on {} of {}, right beside the analog {} {}, {} with less than {} to hold the level: each edge couples into the reading",
            b.net(clock).name,
            and_list(&clocked),
            designators(cx, [part]),
            if inputs.len() == 1 { "input" } else { "inputs" },
            and_list(&read),
            if inputs.len() == 1 { "a pin" } else { "pins" },
            format_si(cx.param(&META, "quiet_capacitance"), Unit::Farad),
        ))
        .fact(
            format!("{} use", b.net(clock).name),
            "clock",
            said.clone(),
        );
    for input in inputs {
        f = f
            .fact(
                format!("{} use", b.pin_name(input.pin)),
                "analog input",
                input.used.clone(),
            )
            .input(format!("{} source", b.pin_name(input.pin)), input.ohms);
    }
    f.fix("another pin for one of the two, or a capacitor of 1 nF or more to ground right at the analog pin")
        .build()
}

inventory::submit!(Registered(&Ana2));

#[cfg(test)]
mod tests {
    use super::{Place, leads_in_row};

    #[test]
    fn inputs_beside_clocks() {
        // SCK on pin 15 beside a divider of 50 kΩ on pin 16; an oscillator behind 33 Ω on pin 18 beside an op-amp's
        // 10 kΩ on pin 17. Right: a divider with 100 nF on pin 14, one of 500 Ω on pin 19, one on pin 12, which
        // lies round the corner from the oscillator on pin 13, and one on pin 10 beside nothing
        let found = crate::testing::fingerprints(&super::Ana2, "ana-2_clock_beside_analog");
        assert_eq!(
            found,
            ["ANA-2:net /CLK_B|part U1", "ANA-2:net /SCK|part U1"],
            "{found:?}"
        );
    }

    #[test]
    fn neighbours_on_a_package() {
        let beside = |a: &str, b: &str, side: Option<u32>| {
            Place::of(a).unwrap().is_beside(Place::of(b).unwrap(), side)
        };
        assert!(beside("12", "13", None));
        assert!(!beside("12", "13", Some(12)));
        assert!(beside("13", "14", Some(12)));
        assert!(beside("H4", "J4", None), "no row I");
        assert!(beside("Y3", "AA3", None));
        assert!(!beside("A1", "B2", None));
        assert_eq!(Place::of("EP"), None);
        assert_eq!(leads_in_row("Package_QFP:LQFP-48_7x7mm_P0.5mm"), Some(12));
        assert_eq!(leads_in_row("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm"), Some(4));
    }
}
