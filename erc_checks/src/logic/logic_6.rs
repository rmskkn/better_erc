//! `LOGIC-6` Current through one pin above its maximum

use crate::drv::drv_18::led_colour;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Logic6;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-6",
    category: "LOGIC",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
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

/// An LED on the way with its forward voltage
#[derive(Clone)]
pub(super) struct LedDrop {
    pub part: PartId,
    pub volts: f64,
    pub source: Provenance,
}

/// A way from the pin through resistors and LEDs, as far as it was followed
#[derive(Clone)]
struct Step {
    net: NetId,
    ohms: f64,
    nets: Vec<NetId>,
    parts: Vec<PartId>,
    leds: Vec<LedDrop>,
}

/// A way from the pin to a rail or ground, with the current it takes
pub(super) struct Load {
    pub end: NetId,
    pub amps: f64,
    pub parts: Vec<PartId>,
    pub leds: Vec<LedDrop>,
}

/// Every load of a pin at one level
pub(super) struct Total {
    pub high: bool,
    pub amps: f64,
    pub loads: Vec<Load>,
}

pub(super) fn volts(cx: &Ctx, net: NetId) -> Option<f64> {
    if cx.power().is_ground(net) {
        Some(0.0)
    } else {
        cx.power_tree().volts(net)
    }
}

/// An LED's forward voltage: the highest of the part database, else the highest usual one of its colour, an
/// estimate. The current it gives is then the least the pin sees.
fn forward(cx: &Ctx, led: &Edge) -> Option<LedDrop> {
    let class = cx.classes().get(led.part);
    let colour = led_colour(cx, led);
    // The LEDs in a connector are known by their pin names only
    if !class.is_led() && !(class.is_connector() && colour.is_some()) {
        return None;
    }
    if class.is_led()
        && let Some(entry) = cx.part_data().get(led.part)
        && let Some(figure) = entry.data.figures.get("forward_voltage")
        && let Some(volts) = figure.max.or(figure.typ)
    {
        return Some(LedDrop {
            part: led.part,
            volts,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        });
    }
    let (colour, param) = colour.unwrap_or_else(|| ("no stated colour".to_owned(), "blue_forward"));
    let source = match cx.param_source(&META, param) {
        Provenance::Derived { .. } => Provenance::Assumed {
            rule: format!("highest usual forward voltage by colour ({colour}), LOGIC-6 default"),
        },
        stated => stated,
    };
    Some(LedDrop {
        part: led.part,
        volts: cx.param(&META, param),
        source,
    })
}

impl Step {
    /// The way on through a channel; `high` when current leaves the pin. `None` for a channel that stops it, or one
    /// whose resistance or drop is not known.
    fn through(&self, cx: &Ctx, edge: &Edge, high: bool) -> Option<Step> {
        let far = edge.far(self.net);
        if self.nets.contains(&far) {
            return None;
        }
        let mut next = self.clone();
        match edge.element {
            Element::Resistor(ohms) => next.ohms += ohms?,
            Element::Ferrite | Element::Short | Element::Fuse => {}
            Element::Diode if (self.net == edge.a) == high => next.leds.push(forward(cx, edge)?),
            _ => return None,
        }
        next.net = far;
        next.nets.push(far);
        next.parts.push(edge.part);
        Some(next)
    }

    /// The load of a way that has reached a rail or ground, with the pin at `level` volts. A way without a resistor
    /// is DRV-17's or a short.
    fn load(self, cx: &Ctx, level: f64, high: bool) -> Option<Load> {
        let end = volts(cx, self.net)?;
        let across = if high { level - end } else { end - level };
        let drop: f64 = self.leds.iter().map(|d| d.volts).sum();
        (self.ohms > 0.0 && across > drop).then(|| Load {
            end: self.net,
            amps: (across - drop) / self.ohms,
            parts: self.parts,
            leds: self.leds,
        })
    }
}

/// Whether nothing but passive parts sits on a net between the pin and the end of a way
fn is_between(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p))
        .all(|p| {
            let class = cx.classes().get(p);
            class.is_resistor()
                || class.is_capacitor()
                || class.is_led()
                || class.is_dc_tie()
                || matches!(class, PartClass::TestPoint | PartClass::Fuse { .. })
                || (class.is_connector()
                    && cx
                        .conduction()
                        .edges_at(net)
                        .any(|e| e.part == p && e.element == Element::Diode))
        })
}

/// What the pin at `level` volts drives, through each of the parts on its net the way that takes the most
pub(super) fn total(cx: &Ctx, net: NetId, level: f64, high: bool, drives: bool) -> Total {
    let mut by_part: BTreeMap<(PinId, PinId), Load> = BTreeMap::new();
    for first in cx.conduction().edges_at(net) {
        let start = Step {
            net,
            ohms: 0.0,
            nets: vec![net],
            parts: Vec::new(),
            leds: Vec::new(),
        };
        let mut steps: Vec<Step> = start.through(cx, first, high).into_iter().collect();
        while let Some(step) = steps.pop() {
            if cx.power().is_power_net(step.net) {
                let Some(load) = step.load(cx, level, high) else {
                    continue;
                };
                if load.leds.is_empty() && !drives {
                    continue;
                }
                if by_part.get(&first.pins).is_none_or(|l| load.amps > l.amps) {
                    by_part.insert(first.pins, load);
                }
            } else if step.parts.len() < PARTS_MAX && is_between(cx, step.net) {
                let on = cx.conduction().edges_at(step.net);
                steps.extend(on.filter_map(|e| step.through(cx, e, high)));
            }
        }
    }
    let loads: Vec<Load> = by_part.into_values().collect();
    Total {
        high,
        amps: loads.iter().map(|l| l.amps).sum(),
        loads,
    }
}

/// How many pins of the part share the load of `net`, `pin` among them: ports tied together to carry more
fn beside(cx: &Ctx, pin: PinId, net: NetId) -> usize {
    let b = cx.board();
    let drives = |p: &PinId| cx.pins().drive(*p) == cx.pins().drive(pin);
    net_pins(b, net)
        .filter(|p| b.pin(*p).part == b.pin(pin).part && drives(p))
        .count()
        .max(1)
}

/// Whether the pin surely drives: by its type, or because an input of another part reads its net. A port that only
/// has a resistor to a rail may be an input.
pub(super) fn surely_drives(cx: &Ctx, pin: PinId, net: NetId, drive: Drive) -> bool {
    let b = cx.board();
    drive != Drive::Bidirectional
        || net_pins(b, net).any(|p| {
            let part = b.pin(p).part;
            part != b.pin(pin).part && cx.fitted(part) && cx.pins().drive(p) == Some(Drive::Input)
        })
}

impl Check for Logic6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The outputs and ports with an absolute maximum current in the part database, against the currents through
    /// the resistors and LEDs from their nets to rails and grounds, at the level that takes more
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            for pin in &b.part(part).pins {
                let Some(net) = b.pin(*pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
                    continue;
                };
                let Some(p) = cx.pins().get(*pin) else {
                    continue;
                };
                let (Some(max), Some(drive)) = (&p.current_max, &p.drive) else {
                    continue;
                };
                let drive = drive.value;
                if drive == Drive::Input {
                    continue;
                }
                let sure = surely_drives(cx, *pin, net, drive);
                let supply = p.supply.as_ref().map(|s| s.value);
                let high = supply
                    .filter(|_| drive != Drive::OpenDrain)
                    .and_then(|s| volts(cx, s))
                    .map(|level| total(cx, net, level, true, sure));
                let low = (drive != Drive::OpenSource).then(|| total(cx, net, 0.0, false, sure));
                let beside = beside(cx, *pin, net);
                let Some(worst) = high
                    .into_iter()
                    .chain(low)
                    .map(|t| Total {
                        amps: t.amps / beside as f64,
                        ..t
                    })
                    .max_by(|x, y| x.amps.total_cmp(&y.amps))
                    .filter(|t| t.amps > max.value)
                else {
                    continue;
                };
                out.push(finding(cx, *pin, max, supply, &worst));
            }
        }
        out
    }
}

fn finding(cx: &Ctx, pin: PinId, max: &Fact<f64>, supply: Option<NetId>, total: &Total) -> Finding {
    let b = cx.board();
    let parts: BTreeSet<PartId> = total.loads.iter().flat_map(|l| l.parts.clone()).collect();
    let ends: BTreeSet<NetId> = total.loads.iter().map(|l| l.end).collect();
    let names: Vec<&str> = ends.iter().map(|n| b.net(*n).name.as_str()).collect();
    let (does, way) = if total.high {
        ("sources", "to")
    } else {
        ("sinks", "from")
    };
    let supply = supply.filter(|_| total.high);
    let limit = format_si(max.value, Unit::Ampere);
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .parts(parts.iter().copied())
        .related_nets(ends.iter().copied().chain(supply))
        .message(format!(
            "{} {does} {} through {} {way} {}, above its absolute maximum of {limit}",
            pin_list(cx, &[pin]),
            format_si(total.amps, Unit::Ampere),
            designators(cx, parts.iter().copied()),
            and_list(&names),
        ))
        .fact(
            format!("{} maximum current", b.pin_name(pin)),
            match &max.note {
                Some(doc) => format!("{limit} ({doc})"),
                None => limit.clone(),
            },
            max.source.clone(),
        )
        .input("current_max", max.value)
        .input("current", total.amps)
        .fix("a larger series resistor, or a transistor or driver between the pin and the load");
    for net in ends.into_iter().chain(supply).collect::<BTreeSet<_>>() {
        if let Some(v) = cx.power_tree().voltage(net) {
            f = f.fact(
                format!("{} voltage", b.net(net).name),
                format_si(v.value.0.nominal, Unit::Volt),
                v.source.clone(),
            );
        }
    }
    for led in total.loads.iter().flat_map(|l| &l.leds) {
        f = f.fact(
            format!("{} forward voltage", b.part(led.part).designator),
            format_si(led.volts, Unit::Volt),
            led.source.clone(),
        );
    }
    f.build()
}

inventory::submit!(Registered(&Logic6));

#[cfg(test)]
mod tests {
    #[test]
    fn overloaded_pins() {
        // PA0 through one LED, PA2 into a strong pull-up of a line it drives, PA3 through two LEDs that are each
        // fine. Right: PA1 with 330 Ω, PA4 with a resistor that may only be read, U3 within its 50 mA,
        // PA0 and PA1 of U20 that share one LED
        let found = crate::testing::fingerprints(&super::Logic6, "logic-6_pin_currents");
        assert_eq!(
            found,
            [
                "LOGIC-6:part D1|part R1|pin U1.2",
                "LOGIC-6:part D3|part D4|part R4|part R5|pin U1.5",
                "LOGIC-6:part R3|pin U1.4"
            ],
            "{found:?}"
        );
    }
}
