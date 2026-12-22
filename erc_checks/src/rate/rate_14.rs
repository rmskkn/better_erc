//! `RATE-14` TVS clamping voltage above the absolute maximum of the pin it protects

use super::rate_11_supply::{Limit, database, own_ground, part_number, pin_limits};
use crate::component::SAME_REL;
use crate::conn::protect::{
    Clamp, NO_OHMS, Stated, clamps, clamps_on, joined, named, net_names, stays_off,
};
use crate::meta::*;
use crate::pin::pin_8_standoff::inputs;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate14;

static META: CheckMeta = CheckMeta {
    id: "RATE-14",
    category: "RATE",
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
    overlaps: &["PIN-9"],
    params: &[Param {
        name: "pulse_min",
        default: 1e-4,
        unit: "s",
        doc: "the shortest pulse whose clamping voltage is compared: a pin's own ESD structure takes part of a shorter one (8/20 µs)",
        choices: &[],
    }],
};

/// What the part database says of a TVS or zener
struct Figures {
    floor: Stated,
    /// The clamping voltage at a pulse of [`META`]'s `pulse_min` or longer
    clamp: Option<Stated>,
}

impl Figures {
    /// `None` without the voltage the part stays off at
    fn of(cx: &Ctx, part: PartId) -> Option<Figures> {
        let entry = cx.part_data().get(part)?;
        let figures = &entry.data.figures;
        let long = figures
            .get("clamp_pulse")
            .and_then(|f| f.max)
            .is_some_and(|pulse| pulse >= cx.param(&META, "pulse_min"));
        let clamp = figures.get("clamp_voltage").filter(|_| long).and_then(|f| {
            Some(Stated {
                volts: f.max?,
                doc: f.doc.clone(),
                source: database(entry),
            })
        });
        Some(Figures {
            floor: stays_off(cx, part)?,
            clamp,
        })
    }

    /// Whether the part does not even conduct at `limit`
    fn is_off_at(&self, limit: f64) -> bool {
        self.floor.volts >= limit * (1.0 - SAME_REL)
    }

    /// Whether the part lets the line above `limit`
    fn exceeds(&self, limit: f64) -> bool {
        self.is_off_at(limit)
            || self
                .clamp
                .as_ref()
                .is_some_and(|c| c.volts > limit * (1.0 + SAME_REL))
    }
}

/// The IC pins on `nets` with an absolute maximum against the part's own ground, the lowest first
fn rated_pins(cx: &Ctx, nets: &BTreeMap<NetId, f64>) -> Vec<Limit> {
    let b = cx.board();
    let mut out: Vec<Limit> = nets
        .keys()
        .flat_map(|net| net_pins(b, *net))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            cx.fitted(part)
                && cx.classes().get(part).is_ic()
                && own_ground(cx, part).is_some_and(|(_, rail)| rail.is_none())
        })
        .filter_map(|pin| pin_limits(cx, pin).abs_max)
        .collect();
    out.sort_by(|a, b| a.volts.total_cmp(&b.volts));
    out
}

/// Whether something beside `clamp` holds the line below `limit`: a diode to a rail or a ground, or another TVS or
/// zener that is not known to let more through
fn held_otherwise(cx: &Ctx, clamp: &Clamp, nets: &BTreeMap<NetId, f64>, limit: f64) -> bool {
    let power = cx.power();
    nets.keys().any(|net| {
        let steered = cx
            .conduction()
            .edges_at(*net)
            .any(|e| e.element == Element::Diode && e.a == *net && power.is_power_net(e.far(*net)));
        steered
            || clamps_on(cx, *net)
                .iter()
                .filter(|other| other.part != clamp.part)
                .any(|other| {
                    other.reversed || Figures::of(cx, other.part).is_none_or(|f| !f.exceeds(limit))
                })
    })
}

/// The clamps of one part number in front of one IC
struct Group {
    figures: Figures,
    lowest: Limit,
    clamps: BTreeSet<Clamp>,
    pins: BTreeSet<PinId>,
}

fn finding(cx: &Ctx, group: &Group) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let Group {
        figures, lowest, ..
    } = group;
    let parts: BTreeSet<PartId> = group.clamps.iter().map(|c| c.part).collect();
    let nets: BTreeSet<NetId> = group.clamps.iter().map(|c| c.line).collect();
    let pins: Vec<PinId> = group.pins.iter().copied().collect();
    let off = figures.is_off_at(lowest.volts);
    let one = parts.len() == 1;
    let what = match &figures.clamp {
        Some(clamp) if !off => format!(
            "{} to {}, above",
            if one { "clamps" } else { "clamp" },
            volts(clamp.volts)
        ),
        _ => format!(
            "{} off up to {}, not below",
            if one { "stays" } else { "stay" },
            volts(figures.floor.volts)
        ),
    };
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .part(b.pin(lowest.pin).part)
        .related_nets(nets.iter().copied())
        .related_pins(pins.iter().copied())
        .message(format!(
            "{} on {} {what} the absolute maximum of {} at {}: the pin is overloaded before the clamp takes the surge",
            named(cx, &parts),
            net_names(cx, &nets),
            volts(lowest.volts),
            pin_list(cx, &pins),
        ))
        .fact(
            "highest voltage the clamp surely stays off at",
            figures.floor.shown(),
            figures.floor.source.clone(),
        )
        .fact(
            format!("{} absolute maximum", b.pin_name(lowest.pin)),
            format!("{} ({})", volts(lowest.volts), lowest.doc),
            lowest.source.clone(),
        )
        .input("stays_off", figures.floor.volts)
        .input("abs_max", lowest.volts);
    if let Some(clamp) = &figures.clamp {
        f = f
            .fact("clamping voltage", clamp.shown(), clamp.source.clone())
            .input("clamp_voltage", clamp.volts);
    }
    f.fix("a clamp with a lower voltage that is still above the signal, a resistor between the clamp and the pin, or an IC whose pins stand more")
        .build()
}

impl Check for Rate14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The TVS and zener diodes from a signal to ground, against the lowest absolute maximum of the IC pins that
    /// share the line with no resistor between: one finding per IC and part number. `PIN-9` has the rails and power
    /// inputs.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power_in = inputs(cx);
        let mut groups: BTreeMap<(PartId, &str), Group> = BTreeMap::new();
        for clamp in clamps(cx) {
            // With its anode on the line it conducts from a diode drop up
            if clamp.reversed
                || cx.power().is_power_net(clamp.line)
                || power_in.contains_key(&clamp.line)
            {
                continue;
            }
            let nets = joined(cx, clamp.line, NO_OHMS);
            let Some(figures) = Figures::of(cx, clamp.part) else {
                continue;
            };
            let mut limits = rated_pins(cx, &nets);
            limits.retain(|l| figures.exceeds(l.volts));
            if limits.is_empty() || held_otherwise(cx, &clamp, &nets, limits[0].volts) {
                continue;
            }
            let lowest = limits.swap_remove(0);
            let part = b.pin(lowest.pin).part;
            let group = groups
                .entry((part, part_number(cx, clamp.part)))
                .or_insert_with(|| Group {
                    figures,
                    lowest: Limit {
                        volts: lowest.volts,
                        doc: lowest.doc.clone(),
                        source: lowest.source.clone(),
                        pin: lowest.pin,
                    },
                    clamps: BTreeSet::new(),
                    pins: BTreeSet::new(),
                });
            group.clamps.insert(clamp);
            group.pins.insert(lowest.pin);
            if lowest.volts < group.lowest.volts {
                group.lowest = lowest;
            }
        }
        groups.values().map(|g| finding(cx, g)).collect()
    }
}

inventory::submit!(Registered(&Rate14));

#[cfg(test)]
mod tests {
    use super::Rate14;
    use crate::testing::{fingerprints, report_with};

    const SCH: &str = "rate-14_signal_clamps";

    #[test]
    fn clamps_above_the_pin() {
        // D1 and D2 (at least 5.2 V) on pins for 4.6 V; D3 (9.2 V at 10/1000 µs) on a pin for 6.5 V. Quiet: D4 (at
        // most 3.8 V), D5 (1 kΩ behind it), D6 with the lower D7 beside it, D8 (a rail, PIN-9)
        let found = fingerprints(&Rate14, SCH);
        assert_eq!(
            found,
            ["RATE-14:part D1|part D2|part U1", "RATE-14:part D3|part U2"],
            "{found:?}"
        );
    }

    #[test]
    fn the_message_says_how() {
        let report = report_with(&Rate14, SCH, &Default::default());
        for (part, text) in [
            ("part U1", "stay off up to 5.2 V"),
            ("part U2", "clamps to 9.2 V"),
        ] {
            let f = report
                .findings
                .iter()
                .find(|f| f.fingerprint.ends_with(part))
                .unwrap();
            assert!(f.message.contains(text), "{}", f.message);
        }
    }
}
