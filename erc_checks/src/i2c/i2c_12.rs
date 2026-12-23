//! `I2C-12` SMBus device on an I2C bus

use super::i2c_15::muxes;
use super::i2c_address::Addressed;
use super::i2c_controllers::{bit_banged, controllers};
use super::{lines, names};
use crate::lvl::level_links::Network;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::{BusIdx, I2cBus, Node};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, Level};
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct I2c12;

static META: CheckMeta = CheckMeta {
    id: "I2C-12",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinThresholds,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "low_margin",
            default: 0.05,
            unit: "",
            doc: "the least margin of a low to a fixed threshold, as a fraction of the bus voltage",
            choices: &[],
        },
        Param {
            name: "high_margin",
            default: 0.2,
            unit: "",
            doc: "the least margin of a high to a fixed threshold, as a fraction of the bus voltage",
            choices: &[],
        },
        Param {
            name: "driver_ohms",
            default: 133.0,
            unit: "ohm",
            doc: "the resistance to ground of an output that drives low: 0.4 V at 3 mA",
            choices: &[],
        },
    ],
};

/// The part data figure for how long SCL may stay low before the part gives up the transfer
const TIMEOUT: &str = "i2c_timeout";

/// A line whose level leaves too little margin to a fixed threshold
struct Thin {
    pin: PinId,
    threshold: Fact<f64>,
    /// The level at the pin
    volts: f64,
    /// The voltage the line is pulled up to, as the pin sees it
    bus: f64,
    high: bool,
}

impl Thin {
    fn margin(&self) -> f64 {
        if self.high {
            self.volts - self.threshold.value
        } else {
            self.threshold.value - self.volts
        }
    }
}

impl Check for I2c12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two cases. Parts with a clock timeout on a bus that every controller has to run in firmware, its pins without
    /// an I2C peripheral: one finding per bus. And a part whose thresholds are fixed voltages that the levels of the
    /// bus hardly reach: one finding per part and bus.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let mut out: Vec<Finding> = one_clock(cx)
            .iter()
            .filter_map(|buses| timeouts(cx, buses))
            .collect();
        for bus in &i2c.buses {
            for node in &bus.nodes {
                if let Node::Device(part) = node
                    && !cx.classes().get(*part).is_programmable()
                {
                    out.extend(thin_margins(cx, *part, bus));
                }
            }
        }
        out
    }
}

/// The sets of buses that see the same clock: those that ties, translators and buffers join, with the channels of the
/// multiplexers on them
fn one_clock(cx: &Ctx) -> Vec<BTreeSet<BusIdx>> {
    let addressed = Addressed::of(cx);
    let mut sets = cx.i2c().same_bus_segments.clone();
    for mux in muxes(cx, &addressed) {
        let ends: BTreeSet<BusIdx> = mux
            .channels
            .iter()
            .chain([&mux.upstream])
            .flat_map(|set| addressed.joined[*set].iter().copied())
            .collect();
        let (touched, mut rest): (Vec<_>, Vec<_>) =
            sets.into_iter().partition(|set| !set.is_disjoint(&ends));
        rest.push(touched.into_iter().flatten().collect());
        sets = rest;
    }
    sets
}

/// The parts that time out on the buses of one clock, when firmware moves the lines at every controller
fn timeouts(cx: &Ctx, clocked: &BTreeSet<BusIdx>) -> Option<Finding> {
    let i2c = cx.i2c();
    let controllers = controllers(cx, clocked);
    let mut pins: Vec<PinId> = Vec::new();
    for part in &controllers {
        // A controller is on one of the buses that ties join
        let by_firmware = clocked
            .iter()
            .find_map(|i| bit_banged(cx, *part, &i2c.buses[*i]))?;
        pins.extend(by_firmware);
    }
    let devices: BTreeSet<PartId> = clocked
        .iter()
        .flat_map(|i| &i2c.buses[*i].nodes)
        .filter_map(|node| match node {
            Node::Device(part) if !controllers.contains(part) => Some(*part),
            _ => None,
        })
        .collect();
    let timed: Vec<(PartId, &Figure, Provenance)> = devices
        .into_iter()
        .filter_map(|part| {
            let entry = cx.part_data().get(part)?;
            let source = Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            };
            Some((part, entry.data.figures.get(TIMEOUT)?, source))
        })
        .collect();
    let shortest = timed
        .iter()
        .filter_map(|(_, figure, _)| least(figure))
        .min_by(f64::total_cmp)?;
    if pins.is_empty() {
        return None;
    }
    let segment: BTreeSet<BusIdx> = i2c
        .direct_segments
        .iter()
        .filter(|segment| !self::controllers(cx, segment).is_empty())
        .filter(|segment| !segment.is_disjoint(clocked))
        .flatten()
        .copied()
        .collect();
    let mut f = cx
        .finding(&META)
        .nets(segment.iter().flat_map(|i| lines(&i2c.buses[*i])))
        .parts(controllers.iter().copied())
        .related_pins(pins.iter().copied())
        .related_parts(timed.iter().map(|(part, ..)| *part))
        .message(format!(
            "SCL low for {} resets the bus interface of {}, and {} have no I2C peripheral: firmware moves the lines of {}, and an interrupt or a breakpoint can hold SCL low for longer",
            milliseconds(shortest),
            designators(cx, timed.iter().map(|(part, ..)| *part)),
            pin_list(cx, &pins),
            names(cx, &segment),
        ))
        .fact(
            "I2C function",
            format!("missing on {}", pin_list(cx, &pins)),
            Provenance::Vendor {
                name: "MCU pin data".to_owned(),
            },
        )
        .fix("pins with an I2C peripheral, which runs the clock on its own at 10 kHz or more");
    for (part, figure, source) in timed {
        let name = &cx.board().part(part).designator;
        if let Some(seconds) = least(figure) {
            f = f
                .fact(
                    format!("{name} timeout"),
                    format!("{} ({})", milliseconds(seconds), figure.doc),
                    source,
                )
                .input(format!("{name}.{TIMEOUT}"), seconds);
        }
    }
    Some(f.build())
}

fn least(figure: &Figure) -> Option<f64> {
    figure.min.or(figure.typ).or(figure.max)
}

/// The lines of a bus that a part with fixed thresholds reads with too little margin
fn thin_margins(cx: &Ctx, part: PartId, bus: &I2cBus) -> Option<Finding> {
    let b = cx.board();
    let mut thin: Vec<Thin> = Vec::new();
    for net in lines(bus) {
        for pin in net_pins(b, net).filter(|p| b.pin(*p).part == part) {
            thin.extend(low(cx, pin, net));
            thin.extend(high(cx, pin, net));
        }
    }
    let worst = thin
        .iter()
        .min_by(|x, y| (x.margin() / x.bus).total_cmp(&(y.margin() / y.bus)))?;
    let (level, wanted) = if worst.high {
        ("high", cx.param(&META, "high_margin"))
    } else {
        ("low", cx.param(&META, "low_margin"))
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(lines(bus))
        .related_pins(thin.iter().map(|t| t.pin))
        .message(format!(
            "{} reads a {level} at a fixed {}, and {} brings it to {}: {} of margin, less than {} on a bus at {}",
            pin_list(cx, &[worst.pin]),
            format_si(worst.threshold.value, Unit::Volt),
            bus.name,
            shown(worst.volts),
            shown(worst.margin()),
            shown(wanted * worst.bus),
            shown(worst.bus),
        ))
        .fix("less series resistance or weaker pull-ups for a clear low, a bus voltage the part is made for, or a translator");
    for t in &thin {
        let pin = b.pin_name(t.pin);
        let (name, level) = if t.high {
            ("VIH", "high level")
        } else {
            ("VIL", "low level")
        };
        f = f
            .fact(
                format!("{pin} {name}"),
                format_si(t.threshold.value, Unit::Volt),
                t.threshold.source.clone(),
            )
            .fact(
                format!("{pin} {level}"),
                shown(t.volts),
                level_source(cx, t.high),
            )
            .input(format!("{pin}.{name}"), t.threshold.value)
            .input(format!("{pin}.{level}"), shown(t.volts));
    }
    Some(f.build())
}

/// Where a level at a pin comes from: the resistors and the rail, and for a low also the output that drives it
fn level_source(cx: &Ctx, high: bool) -> Provenance {
    if high {
        Provenance::Derived {
            rule: "the pull-ups and their rail".to_owned(),
        }
    } else {
        Provenance::Assumed {
            rule: format!(
                "an output of {} to ground against the pull-ups, through the series resistors",
                format_si(cx.param(&META, "driver_ohms"), Unit::Ohm)
            ),
        }
    }
}

fn milliseconds(seconds: f64) -> String {
    format!("{} ms", (seconds * 1e5).round() / 100.0)
}

/// A voltage to the hundredth
fn shown(volts: f64) -> String {
    format_si((volts * 100.0).round() / 100.0, Unit::Volt)
}

/// A threshold the datasheet gives in volts, whatever the supply
fn fixed(level: Option<&Fact<Level>>) -> Option<Fact<f64>> {
    let level = level?;
    match level.value {
        Level::Volts(volts) => Some(level.clone().map(|_| volts)),
        Level::OfSupply(_) | Level::AboveSupply(_) => None,
    }
}

/// The highest low that another part's output gives the pin, when it comes too close to a fixed VIL
fn low(cx: &Ctx, pin: PinId, net: NetId) -> Option<Thin> {
    let threshold = fixed(cx.pins().get(pin)?.vil.as_ref())?;
    let b = cx.board();
    let own = b.pin(pin).part;
    let network = Network::around(cx, net)?;
    let rails = |net: NetId| cx.power_tree().volts(net);
    let (bus, _) = network.level_with(cx, None, net, &rails)?;
    let driver_ohms = cx.param(&META, "driver_ohms");
    let volts = network
        .nets
        .iter()
        .filter(|n| {
            net_pins(b, **n).any(|p| {
                let part = b.pin(p).part;
                part != own && cx.fitted(part) && cx.classes().get(part).is_ic()
            })
        })
        .filter_map(|from| {
            let (open, ohms) = network.level_with(cx, None, *from, &rails)?;
            let driven = open * driver_ohms / (ohms + driver_ohms);
            let (at_pin, _) = network.level_with(cx, Some((*from, driven)), net, &rails)?;
            Some(at_pin)
        })
        .max_by(f64::total_cmp)?;
    let found = Thin {
        pin,
        threshold,
        volts,
        bus,
        high: false,
    };
    (found.margin() < cx.param(&META, "low_margin") * bus).then_some(found)
}

/// The level of the pull-ups when it comes too close to a fixed VIH. One below the threshold is `LVL-2`'s.
fn high(cx: &Ctx, pin: PinId, net: NetId) -> Option<Thin> {
    let threshold = fixed(cx.pins().get(pin)?.vih.as_ref())?;
    let network = Network::around(cx, net)?;
    let (bus, _) = network.level_with(cx, None, net, &|net| cx.power_tree().volts(net))?;
    let found = Thin {
        pin,
        threshold,
        volts: bus,
        bus,
        high: true,
    };
    (0.0..cx.param(&META, "high_margin") * bus)
        .contains(&found.margin())
        .then_some(found)
}

inventory::submit!(Registered(&I2c12));

#[cfg(test)]
mod tests {
    #[test]
    fn timeouts_and_fixed_thresholds() {
        // U2 times out on the bus that U1 has to move in firmware, and U4 has a fixed low threshold behind 100 Ω, on
        // the side of the pull-ups. Right: U3 on pins with an I2C peripheral, U5 without a series resistor.
        // The timeout of U7 is behind a level shifter and that of U10 behind a multiplexer
        let found = crate::testing::fingerprints(&super::I2c12, "i2c-12_smbus_devices");
        assert_eq!(
            found,
            [
                "I2C-12:net /SCL_CONV_R|net /SDA_CONV_R|part U4",
                "I2C-12:net /SCL_LOW|net /SDA_LOW|part U6",
                "I2C-12:net /SCL_SOFT|net /SDA_SOFT|part U1",
                "I2C-12:net /SCL_UP|net /SDA_UP|part U8"
            ],
            "{found:?}"
        );
    }
}
