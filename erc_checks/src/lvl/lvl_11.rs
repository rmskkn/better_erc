//! `LVL-11` Edge-accelerated auto-direction shifter on push-pull signals into a load

use super::auto_direction::{Channel, Hold, Side, channels, pulls};
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::InnerPull;
use erc_model::{Fact, NetId, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lvl11;

static META: CheckMeta = CheckMeta {
    id: "LVL-11",
    category: "LVL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "high_level_min",
            default: 0.7,
            unit: "",
            doc: "the least high level a pull-down may leave, as a fraction of the supply of that side",
            choices: &[],
        },
        Param {
            name: "capacitance_max",
            default: 70e-12,
            unit: "F",
            doc: "the most capacitance on a line that an edge accelerator is taken to charge before it lets go",
            choices: &[],
        },
        Param {
            name: "series_max",
            default: 1000.0,
            unit: "ohm",
            doc: "the largest series resistor a signal is followed through",
            choices: &[],
        },
    ],
};

/// What loads an end of a channel
enum Load {
    PullDown {
        parts: Vec<PartId>,
        /// The high level left, as a fraction of the supply
        share: f64,
    },
    /// The line leaves the board
    Connector(Vec<PinId>),
    Capacitance {
        parts: Vec<PartId>,
        farads: f64,
    },
}

/// An end of a channel with its loads
struct Loaded<'c> {
    channel: &'c Channel,
    side: &'c Side,
    loads: Vec<Load>,
}

impl Check for Lvl11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The channels of translators with a pull-up inside at both ends, by what is on the ends the translator drives:
    /// a pull-down that divides the high, and, for a signal known to be push-pull, a connector or a capacitor. One
    /// finding per translator.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let channels = channels(cx, cx.param(&META, "series_max"));
        let mut by_part: BTreeMap<PartId, Vec<Loaded>> = BTreeMap::new();
        for channel in &channels {
            let loaded = loaded(cx, channel);
            if !loaded.is_empty() {
                by_part.entry(channel.part).or_default().extend(loaded);
            }
        }
        by_part
            .into_iter()
            .map(|(part, loaded)| finding(cx, part, &loaded))
            .collect()
    }
}

/// Whether this check reports the channel, so that `LVL-5` leaves it out
pub(super) fn reports(cx: &Ctx, channel: &Channel) -> bool {
    !loaded(cx, channel).is_empty()
}

fn loaded<'c>(cx: &Ctx, channel: &'c Channel) -> Vec<Loaded<'c>> {
    if channel.hold != Hold::PullUp {
        return Vec::new();
    }
    channel
        .outputs()
        .into_iter()
        .filter_map(|side| {
            let mut loads: Vec<Load> = pull_down(cx, side).into_iter().collect();
            if channel.shown.is_some() {
                loads.extend(connector(cx, side));
                loads.extend(capacitance(cx, side));
            }
            (!loads.is_empty()).then_some(Loaded {
                channel,
                side,
                loads,
            })
        })
        .collect()
}

fn inner_pull<'c>(cx: &'c Ctx, side: &Side) -> Option<&'c Fact<InnerPull>> {
    cx.pins().get(side.pin)?.pull.as_ref()
}

fn inner_ohms(pull: &InnerPull) -> Option<f64> {
    let ohms = pull.ohms.as_ref()?;
    ohms.typ.or(ohms.max).or(ohms.min)
}

/// The pull-downs of a line, when the pull-ups inside the part and on the line leave too low a high against them
fn pull_down(cx: &Ctx, side: &Side) -> Option<Load> {
    let mut up = 1.0 / inner_ohms(&inner_pull(cx, side)?.value)?;
    let mut down = 0.0;
    let mut parts = Vec::new();
    for (part, ohms, to) in pulls(cx, &side.signal.nets) {
        if cx.power().is_ground(to) {
            down += 1.0 / ohms;
            parts.push(part);
        } else {
            up += 1.0 / ohms;
        }
    }
    let share = up / (up + down);
    (share < cx.param(&META, "high_level_min")).then_some(Load::PullDown { parts, share })
}

fn connector(cx: &Ctx, side: &Side) -> Option<Load> {
    let b = cx.board();
    let pins: Vec<PinId> = side
        .signal
        .nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .filter(|p| {
            let part = b.pin(*p).part;
            cx.fitted(part) && cx.classes().get(part).is_connector()
        })
        .collect();
    (!pins.is_empty()).then_some(Load::Connector(pins))
}

fn capacitance(cx: &Ctx, side: &Side) -> Option<Load> {
    let mut farads = 0.0;
    let mut parts = BTreeSet::new();
    for net in &side.signal.nets {
        for edge in cx.conduction().edges_at(*net) {
            if let Element::Capacitor(Some(value)) = edge.element
                && cx.power().is_power_net(edge.far(*net))
            {
                farads += value;
                parts.insert(edge.part);
            }
        }
    }
    (farads > cx.param(&META, "capacitance_max")).then(|| Load::Capacitance {
        parts: parts.into_iter().collect(),
        farads,
    })
}

/// The supply of an end with its voltage
fn supply(cx: &Ctx, side: &Side) -> Option<(NetId, f64)> {
    let net = cx.pins().get(side.pin)?.supply.as_ref()?.value;
    Some((net, cx.power_tree().volts(net)?))
}

impl Load {
    fn text(&self, cx: &Ctx, side: &Side) -> String {
        let pin = pin_list(cx, &[side.pin]);
        match self {
            Load::PullDown { parts, share } => {
                let who = designators(cx, parts.iter().copied());
                match supply(cx, side) {
                    Some((net, volts)) => format!(
                        "the high of {pin} reaches only {} on {} against {who}",
                        format_si(volts * share, Unit::Volt),
                        cx.board().net(net).name
                    ),
                    None => format!(
                        "the high of {pin} reaches only {:.0} % of its supply against {who}",
                        share * 100.0
                    ),
                }
            }
            Load::Connector(pins) => {
                format!(
                    "{pin} drives a line off the board at {}",
                    pin_list(cx, pins)
                )
            }
            Load::Capacitance { parts, farads } => format!(
                "{pin} charges {} of {}",
                format_si(*farads, Unit::Farad),
                designators(cx, parts.iter().copied())
            ),
        }
    }

    fn parts(&self) -> &[PartId] {
        match self {
            Load::PullDown { parts, .. } | Load::Capacitance { parts, .. } => parts,
            Load::Connector(_) => &[],
        }
    }

    /// The name and value of what the verdict rests on
    fn input(&self) -> (&'static str, String) {
        match self {
            Load::PullDown { share, .. } => ("high level", format!("{share:.3}")),
            Load::Connector(_) => ("connector", "yes".into()),
            Load::Capacitance { farads, .. } => ("capacitance", format!("{farads:e}")),
        }
    }
}

fn finding(cx: &Ctx, part: PartId, loaded: &[Loaded]) -> Finding {
    let b = cx.board();
    let texts: Vec<String> = loaded
        .iter()
        .flat_map(|l| l.loads.iter().map(move |load| load.text(cx, l.side)))
        .collect();
    let mut f = cx.finding(&META).part(part).message(format!(
        "{} drives only the edges of a push-pull signal hard, then its internal pull-ups hold the high: {}",
        b.part(part).designator,
        and_list(&texts)
    ));
    for l in loaded {
        let name = b.pin_name(l.side.pin);
        f = l.channel.state(cx, f);
        f = f
            .related_pins([l.side.pin])
            .related_nets(b.pin(l.side.pin).net)
            .related_nets(supply(cx, l.side).map(|(net, _)| net));
        if let Some(pull) = inner_pull(cx, l.side) {
            let value = inner_ohms(&pull.value)
                .map_or_else(|| "yes".to_owned(), |ohms| format_si(ohms, Unit::Ohm));
            f = f.fact(
                format!("{name} internal pull-up"),
                format!("{value} ({})", pull.value.doc),
                pull.source.clone(),
            );
        }
        for load in &l.loads {
            if let Load::Connector(pins) = load {
                f = f.related_pins(pins.iter().copied());
            }
            let (what, value) = load.input();
            f = f
                .related_parts(load.parts().iter().copied())
                .input(format!("{name}.{what}"), value);
        }
    }
    f.fix("a translator with a direction pin or fixed directions, which drives the level all the time")
        .build()
}

inventory::submit!(Registered(&Lvl11));

#[cfg(test)]
mod tests {
    #[test]
    fn loads_on_accelerated_translators() {
        // U2 drives SWCLK into a 10 kΩ pull-down and SWDIO to a header, U3 a UART's TX to a connector, U4 the clock
        // into 220 pF. Right: U5 (100 kΩ pull-down on an RX that ends at the controller), U6 (I2C), U7 (a direction
        // pin)
        let found = crate::testing::fingerprints(&super::Lvl11, "lvl-11_loaded_shifters");
        assert_eq!(
            found,
            ["LVL-11:part U2", "LVL-11:part U3", "LVL-11:part U4"],
            "{found:?}"
        );
    }
}
