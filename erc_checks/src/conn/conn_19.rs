//! `CONN-19` High voltage and logic on adjacent pins of one connector

use super::conn_18_rows::{Rows, own_pinout};
use super::{connectors, contacts};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::net_pins;
use erc_analysis::supply::part_rails;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeMap;

pub struct Conn19;

static META: CheckMeta = CheckMeta {
    id: "CONN-19",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "high_voltage",
            default: 9.0,
            unit: "V",
            doc: "a net below this is no high voltage next to a logic pin",
            choices: &[],
        },
        Param {
            name: "ratio",
            default: 2.0,
            unit: "",
            doc: "a net at this many times the supply of the part behind the logic pin, or more, is high for it",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 1000.0,
            unit: "Ω",
            doc: "a series resistor above this limits the fault current: the pin behind it is not reached",
            choices: &[],
        },
    ],
};

/// The largest magnitude a rail reaches: of the range the project states, else its voltage
fn highest(cx: &Ctx, net: NetId) -> Option<(f64, Provenance)> {
    let rail = cx.power().rails.get(&net)?;
    if let Some(range) = &rail.range {
        let (min, max) = range.value;
        return Some((min.abs().max(max.abs()), range.source.clone()));
    }
    let volts = rail.voltage.resolve()?;
    Some((volts.value.abs(), volts.source.clone()))
}

/// A part whose signal pins take little more than its supply
fn is_low_voltage(class: PartClass) -> bool {
    class.is_programmable()
        || matches!(
            class,
            PartClass::Memory { .. }
                | PartClass::Logic { .. }
                | PartClass::Translator { .. }
                | PartClass::AnalogSwitch
                | PartClass::Opamp
                | PartClass::Comparator
        )
}

/// The highest supply of a part, `None` when the voltage of any of its rails is not known
fn supply(cx: &Ctx, part: PartId) -> Option<(f64, Provenance)> {
    part_rails(cx.view(), cx.power(), part)
        .into_iter()
        .map(|rail| highest(cx, rail))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max_by(|x, y| x.0.total_cmp(&y.0))
}

/// The logic or analog pin a net reaches, directly or through a series part of at most `max_series`, with its
/// part's supply; of several, the one with the lowest supply
fn logic_pin(cx: &Ctx, net: NetId, max_series: f64) -> Option<(PinId, f64, Provenance)> {
    let b = cx.board();
    let classes = cx.classes();
    let mut nets = vec![net];
    nets.extend(
        series_neighbours(cx.view(), classes, cx.power(), net)
            .into_iter()
            .filter(|(part, _)| {
                !classes.get(*part).is_resistor()
                    || cx
                        .values()
                        .get(*part)
                        .value
                        .is_some_and(|r| r <= max_series)
            })
            .map(|(_, far)| far),
    );
    nets.iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| {
            let part = b.pin(*p).part;
            cx.fitted(part) && is_low_voltage(classes.get(part))
        })
        .filter_map(|p| {
            let (volts, source) = supply(cx, b.pin(p).part)?;
            Some((p, volts, source))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

impl Check for Conn19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted connectors with a pinout of the designer's own: a rail of `high_voltage` or more next to a signal
    /// that reaches a logic or analog pin, when the rail is at least `ratio` times that part's supply. One finding
    /// per rail and signal.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let high_voltage = cx.param(&META, "high_voltage");
        let ratio = cx.param(&META, "ratio");
        let max_series = cx.param(&META, "max_series");
        let mut out = Vec::new();
        for part in connectors(cx) {
            if !own_pinout(cx, part) {
                continue;
            }
            let Some(rows) = Rows::of(cx, part) else {
                continue;
            };
            let mut pairs: BTreeMap<(NetId, NetId), Vec<(PinId, PinId)>> = BTreeMap::new();
            for (x, y) in rows.neighbours(cx, &contacts(cx, part)) {
                for (high, signal) in [(x, y), (y, x)] {
                    if power.is_rail(high.1)
                        && !power.is_power_net(signal.1)
                        && !power.switching_nodes.contains(&signal.1)
                    {
                        pairs
                            .entry((high.1, signal.1))
                            .or_default()
                            .push((high.0, signal.0));
                    }
                }
            }
            for ((high, signal), pins) in pairs {
                let Some((volts, source)) = highest(cx, high).filter(|(v, _)| *v >= high_voltage)
                else {
                    continue;
                };
                let Some((logic, level, level_source)) = logic_pin(cx, signal, max_series) else {
                    continue;
                };
                if volts < ratio * level {
                    continue;
                }
                let places: Vec<String> = pins
                    .iter()
                    .map(|(h, s)| format!("pins {} and {}", b.pin(*h).number, b.pin(*s).number))
                    .collect();
                out.push(
                    cx.finding(&META)
                        .part(part)
                        .nets([high, signal])
                        .related_pins(pins.iter().flat_map(|(h, s)| [*h, *s]).chain([logic]))
                        .message(format!(
                            "connector {} has {} ({volts} V) next to {} ({}): a shifted plug, a bent pin or a probe puts {volts} V on {}, supplied from {level} V",
                            b.part(part).designator,
                            b.net(high).name,
                            b.net(signal).name,
                            places.join(", "),
                            b.pin_name(logic)
                        ))
                        .fact(&b.net(high).name, format!("{volts} V"), source)
                        .fact(
                            format!("supply of {}", b.part(b.pin(logic).part).designator),
                            format!("{level} V"),
                            level_source,
                        )
                        .fact("high_voltage", high_voltage, cx.param_source(&META, "high_voltage"))
                        .fact("ratio", ratio, cx.param_source(&META, "ratio"))
                        .input("high voltage", volts)
                        .input("logic supply", level)
                        .input("high_voltage", high_voltage)
                        .input("ratio", ratio)
                        .fix("a ground or a spare pin between them, the high voltage at the end of the row, or its own connector")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Conn19));

#[cfg(test)]
mod tests {
    #[test]
    fn high_voltage_next_to_logic() {
        let found =
            crate::testing::fingerprints(&super::Conn19, "conn-19_high_voltage_next_to_logic");
        assert_eq!(
            found,
            [
                "CONN-19:net +12V|net /AIN|part J3",
                "CONN-19:net +12V|net /RPM|part J1",
            ],
            "{found:?}"
        );
    }
}
