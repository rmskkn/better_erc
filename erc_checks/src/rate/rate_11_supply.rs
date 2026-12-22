//! What `RATE-11` and `RATE-12` share: the voltage each supply net puts across a part and its ground, against the
//! limits the part database states for the supply pins on it. `RATE-12` takes the regulators ([`is_regulator`]),
//! `RATE-11` every other part, so no part is reported by both. `PIN-9` reads the absolute maximums here.

use crate::component::SAME_REL;
use crate::meta::{CheckMeta, Severity};
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::{ConverterKind, Span};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, Level, PartEntry};
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use erc_parts::mpn::mpns;
use std::collections::{BTreeMap, BTreeSet};

/// A voltage a datasheet states for a pin
pub(crate) struct Limit {
    pub volts: f64,
    /// Document, table and page
    pub doc: String,
    pub source: Provenance,
    pub pin: PinId,
}

/// The limits of a pin against the part's ground
#[derive(Default)]
pub(crate) struct Limits {
    /// The lowest voltage of the operating range
    pub min: Option<Limit>,
    pub operating_max: Option<Limit>,
    pub abs_max: Option<Limit>,
}

impl Limits {
    /// The tighter limit of each kind
    fn and(self, other: Limits) -> Limits {
        Limits {
            min: tighter(self.min, other.min, |a, b| a > b),
            operating_max: tighter(self.operating_max, other.operating_max, |a, b| a < b),
            abs_max: tighter(self.abs_max, other.abs_max, |a, b| a < b),
        }
    }
}

fn tighter(a: Option<Limit>, b: Option<Limit>, wins: fn(f64, f64) -> bool) -> Option<Limit> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if wins(b.volts, a.volts) { b } else { a }),
        (a, b) => a.or(b),
    }
}

/// Whether a part makes a rail; a load switch only passes one on
pub(crate) fn is_regulator(cx: &Ctx, part: PartId) -> bool {
    cx.power_tree()
        .of_part(part)
        .any(|c| c.kind != ConverterKind::LoadSwitch)
}

/// The provenance of an entry's figures
pub(crate) fn database(entry: &PartEntry) -> Provenance {
    Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    }
}

/// The part number a message names a part by: its first MPN, else its value
pub(crate) fn part_number<'a>(cx: &Ctx<'a>, part: PartId) -> &'a str {
    let view = cx.view();
    mpns(view, part)
        .first()
        .map(|(_, mpn)| *mpn)
        .or_else(|| view.value_text(part))
        .unwrap_or("no part number")
}

/// The limits the datasheet gives the pin itself, else for a supply pin those of the part's supply input
pub(crate) fn pin_limits(cx: &Ctx, pin: PinId) -> Limits {
    let Some(model) = cx.pins().get(pin) else {
        return Limits::default();
    };
    if model.operating_max.is_none() && model.abs_max.is_none() {
        return part_limits(cx, pin);
    }
    let supply = model
        .supply
        .as_ref()
        .and_then(|net| cx.power_tree().volts_max(net.value));
    let limit = |level: Option<&Fact<Level>>| {
        let level = level?;
        Some(Limit {
            volts: level.value.volts(supply)?,
            doc: level.note.clone().unwrap_or_default(),
            source: level.source.clone(),
            pin,
        })
    };
    Limits {
        min: None,
        operating_max: limit(model.operating_max.as_ref()),
        abs_max: limit(model.abs_max.as_ref()),
    }
}

/// The figures of the supply input. A regulator's hold for the input its output current comes from, not for a bias
/// or logic supply.
fn part_limits(cx: &Ctx, pin: PinId) -> Limits {
    let inst = cx.board().pin(pin);
    let is_input = || {
        !is_regulator(cx, inst.part)
            || cx
                .power_tree()
                .of_part(inst.part)
                .any(|c| c.power_input.is_some() && c.power_input == inst.net)
    };
    if cx.pins().what(pin) != Some(PinUse::Supply) || !is_input() {
        return Limits::default();
    }
    let Some(entry) = cx.part_data().get(inst.part) else {
        return Limits::default();
    };
    let limit = |key: &str, bound: fn(&Figure) -> Option<f64>| {
        let figure = entry.data.figures.get(key)?;
        Some(Limit {
            volts: bound(figure)?,
            doc: figure.doc.clone(),
            source: database(entry),
            pin,
        })
    };
    Limits {
        min: limit("vin", |f| f.min),
        operating_max: limit("vin", |f| f.max),
        abs_max: limit("vin_abs_max", |f| f.max),
    }
}

/// The voltage of a part's own ground, with its net when that is a rail (an inverting regulator's negative output).
/// `None` when the part has no ground pin, or grounds whose voltage is not known.
pub(crate) fn own_ground(cx: &Ctx, part: PartId) -> Option<(Span, Option<NetId>)> {
    let b = cx.board();
    let nets: BTreeSet<NetId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Ground)
        .filter_map(|p| b.pin(p).net)
        .collect();
    let first = *nets.first()?;
    if nets.iter().all(|n| cx.power().is_ground(*n)) {
        let zero = Span {
            min: 0.0,
            nominal: 0.0,
            max: 0.0,
        };
        return Some((zero, None));
    }
    if nets.len() > 1 {
        return None;
    }
    let voltage = cx.power_tree().voltage(first)?;
    Some((voltage.value.0, Some(first)))
}

/// One net a part takes its supply from
pub(crate) struct Supply {
    part: PartId,
    net: NetId,
    /// The net of the part's ground when it is a rail
    ground: Option<NetId>,
    /// The voltage across the part
    volts: Span,
    limits: Limits,
}

/// Which limit a supply breaks
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Broken {
    AbsMax,
    OperatingMax,
    Minimum,
}

/// A limit a supply breaks, and how bad that is
pub(crate) struct Miss<'s> {
    broken: Broken,
    limit: &'s Limit,
    severity: Severity,
}

/// The positive supplies of a part whose voltage is known, by net
pub(crate) fn supplies(cx: &Ctx, part: PartId) -> Vec<Supply> {
    let Some((ground, ground_net)) = own_ground(cx, part) else {
        return Vec::new();
    };
    let mut by_net: BTreeMap<NetId, Limits> = BTreeMap::new();
    for pin in cx.pins().of_part(cx.view(), part, |u| u == PinUse::Supply) {
        if let Some(net) = cx.board().pin(pin).net {
            let before = by_net.remove(&net).unwrap_or_default();
            by_net.insert(net, before.and(pin_limits(cx, pin)));
        }
    }
    by_net
        .into_iter()
        .filter_map(|(net, limits)| {
            let rail = cx.power_tree().voltage(net)?.value.0;
            (rail.min >= 0.0).then_some(Supply {
                part,
                net,
                ground: ground_net,
                volts: Span {
                    min: rail.min - ground.max,
                    nominal: rail.nominal - ground.nominal,
                    max: rail.max - ground.min,
                },
                limits,
            })
        })
        .collect()
}

impl Supply {
    /// The highest voltage above the absolute maximum, an error, else above the operating range
    pub fn above(&self) -> Option<Miss<'_>> {
        let over = |limit: &&Limit| self.volts.max > limit.volts * (1.0 + SAME_REL);
        if let Some(limit) = self.limits.abs_max.as_ref().filter(over) {
            return Some(Miss {
                broken: Broken::AbsMax,
                limit,
                severity: Severity::Error,
            });
        }
        let limit = self.limits.operating_max.as_ref().filter(over)?;
        Some(Miss {
            broken: Broken::OperatingMax,
            limit,
            severity: Severity::Warning,
        })
    }

    /// The lowest voltage below the operating range: an error when the nominal voltage is below it too
    pub fn below(&self) -> Option<Miss<'_>> {
        let under = |volts: f64, limit: &Limit| volts < limit.volts * (1.0 - SAME_REL);
        let limit = self.limits.min.as_ref()?;
        under(self.volts.min, limit).then(|| Miss {
            broken: Broken::Minimum,
            limit,
            severity: if under(self.volts.nominal, limit) {
                Severity::Error
            } else {
                Severity::Warning
            },
        })
    }

    pub fn finding(&self, cx: &Ctx, meta: &'static CheckMeta, miss: &Miss, fix: &str) -> Finding {
        let b = cx.board();
        let volts = |v: f64| format_si(v, Unit::Volt);
        let reference = &b.part(self.part).designator;
        let net = &b.net(self.net).name;
        let pin = &b.pin(miss.limit.pin).name;
        let (gets, limit) = match miss.broken {
            Broken::AbsMax => (
                format!("gets up to {}", volts(self.volts.max)),
                "absolute maximum",
            ),
            Broken::OperatingMax => (
                format!("gets up to {}", volts(self.volts.max)),
                "operating maximum",
            ),
            Broken::Minimum => (
                format!("gets as little as {}", volts(self.volts.min)),
                "operating minimum",
            ),
        };
        let side = if miss.broken == Broken::Minimum {
            "below"
        } else {
            "above"
        };
        let against = self
            .ground
            .map(|g| format!(" against its ground on {}", b.net(g).name))
            .unwrap_or_default();
        let mut f = cx
            .finding(meta)
            .part(self.part)
            .net(self.net)
            .related_nets(self.ground)
            .severity(miss.severity)
            .message(format!(
                "{reference} ({}) {pin} {gets} from {net}{against}, {side} its {limit} of {}",
                part_number(cx, self.part),
                volts(miss.limit.volts)
            ));
        for rail in [Some(self.net), self.ground].into_iter().flatten() {
            if let Some(voltage) = cx.power_tree().voltage(rail) {
                let span = voltage.value.0;
                let name = &b.net(rail).name;
                let text = if span.min < span.max {
                    format!("{} to {}", volts(span.min), volts(span.max))
                } else {
                    volts(span.nominal)
                };
                f = f
                    .fact(format!("{name} voltage"), &text, voltage.source.clone())
                    .input(format!("net {name}"), &text);
            }
        }
        if let Some(what) = cx
            .pins()
            .get(miss.limit.pin)
            .and_then(|p| p.what.as_ref())
            .filter(|w| w.source.is_estimate())
        {
            f = f.fact(format!("{pin} use"), "supply", what.source.clone());
        }
        f.fact(
            limit,
            format!("{} ({})", volts(miss.limit.volts), miss.limit.doc),
            miss.limit.source.clone(),
        )
        .input(format!("{reference}.{limit}"), miss.limit.volts)
        .fix(fix)
        .build()
    }
}
