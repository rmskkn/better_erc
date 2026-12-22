//! `I2C-13` Static-offset bus buffers in series or facing a device with a low VIL

use super::i2c_address::with_values;
use super::lines;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::Level;
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct I2c13;

static META: CheckMeta = CheckMeta {
    id: "I2C-13",
    category: "I2C",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::PinRoles, Need::PartDb],
    overlaps: &[],
    params: &[],
};

/// The raised low a buffer drives on each of its pins with a static offset, by the part database
fn offsets(cx: &Ctx) -> BTreeMap<PinId, Fact<Level>> {
    let mut out = BTreeMap::new();
    for (part, entry) in &cx.part_data().entries {
        for data in &entry.data.pins {
            let Some(level) = data.offset_low else {
                continue;
            };
            for pin in named_pins(cx.view(), *part, &data.names) {
                let source = Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                };
                out.insert(pin, Fact::new(level, source).with_note(data.doc.clone()));
            }
        }
    }
    out
}

/// A level of a pin in volts and, for a level relative to the pin's supply, that supply
#[derive(Clone, Copy)]
struct AtSupply {
    volts: f64,
    supply: Option<NetId>,
}

fn at_supply(cx: &Ctx, pin: PinId, level: Level) -> Option<AtSupply> {
    if let Some(volts) = level.volts(None) {
        return Some(AtSupply {
            volts,
            supply: None,
        });
    }
    let supply = cx.pins().get(pin)?.supply.as_ref()?.value;
    Some(AtSupply {
        volts: level.volts(cx.power_tree().volts(supply))?,
        supply: Some(supply),
    })
}

/// `0.52 V (document, table)`, or the share of the supply when its voltage is not known
fn shown(cx: &Ctx, pin: PinId, level: &Fact<Level>) -> String {
    let doc = level.note.as_deref().unwrap_or("part data");
    match (at_supply(cx, pin, level.value), level.value) {
        (Some(at), _) => format!("{} ({doc})", format_si(at.volts, Unit::Volt)),
        (None, Level::OfSupply(share)) => format!("{share} of its supply ({doc})"),
        (None, _) => format!("relative to its supply ({doc})"),
    }
}

/// A buffer's raised low that a device on the same line does not take for a low
struct NotSeen<'a> {
    buffer: PinId,
    low: &'a Fact<Level>,
    low_at: AtSupply,
    device: PinId,
    vil: &'a Fact<Level>,
    vil_at: AtSupply,
}

fn not_seen<'a>(
    cx: &'a Ctx,
    offsets: &'a BTreeMap<PinId, Fact<Level>>,
    line: &[PinId],
) -> Vec<NotSeen<'a>> {
    let b = cx.board();
    let mut out = Vec::new();
    for buffer in line {
        let Some(low) = offsets.get(buffer) else {
            continue;
        };
        let Some(low_at) = at_supply(cx, *buffer, low.value) else {
            continue;
        };
        for device in line {
            if offsets.contains_key(device) || b.pin(*device).part == b.pin(*buffer).part {
                continue;
            }
            // A generic CMOS level is no reason to doubt a buffer
            let stated = cx.pins().get(*device).and_then(|p| p.vil.as_ref());
            let Some(vil) = stated.filter(|f| !f.source.is_estimate()) else {
                continue;
            };
            if let Some(vil_at) = at_supply(cx, *device, vil.value)
                && vil_at.volts < low_at.volts
            {
                out.push(NotSeen {
                    buffer: *buffer,
                    low,
                    low_at,
                    device: *device,
                    vil,
                    vil_at,
                });
            }
        }
    }
    out
}

/// Buffers that face each other with their offset sides
fn in_series(
    cx: &Ctx,
    offsets: &BTreeMap<PinId, Fact<Level>>,
    nets: &[NetId],
    pins: &[PinId],
) -> Option<Finding> {
    let b = cx.board();
    let mut facing: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for pin in pins.iter().filter(|p| offsets.contains_key(*p)) {
        facing.entry(b.pin(*pin).part).or_default().push(*pin);
    }
    if facing.len() < 2 {
        return None;
    }
    let mut named: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
    named.sort_unstable();
    let mut f = cx
        .finding(&META)
        .parts(facing.keys().copied())
        .related_nets(nets.iter().copied())
        .message(format!(
            "{} face each other on {} with sides that drive a raised low: neither takes the other's low for a low, so none passes",
            with_values(cx, facing.keys().copied()),
            and_list(&named)
        ))
        .fix("turn one of them round if its other side has no offset, or use a buffer without a static offset");
    for pin in facing.values().filter_map(|pins| pins.first()) {
        let level = &offsets[pin];
        f = f.related_pins([*pin]).fact(
            format!("{} low", b.pin_name(*pin)),
            shown(cx, *pin, level),
            level.source.clone(),
        );
    }
    Some(f.build())
}

/// One finding for a buffer and a device, on the first line they meet on
fn device_finding(cx: &Ctx, found: &NotSeen, net: NetId) -> Finding {
    let b = cx.board();
    let [buffer, device] = [found.buffer, found.device].map(|p| b.pin(p).part);
    let mut f = cx
        .finding(&META)
        .parts([buffer, device])
        .related_pins([found.buffer, found.device])
        .related_nets([net])
        .message(format!(
            "{} drives its lows to about {} on {}, and {} takes only a level below {} for a low",
            with_values(cx, [buffer]),
            format_si(found.low_at.volts, Unit::Volt),
            b.net(net).name,
            with_values(cx, [device]),
            format_si(found.vil_at.volts, Unit::Volt)
        ))
        .fact(
            format!("{} low", b.pin_name(found.buffer)),
            shown(cx, found.buffer, found.low),
            found.low.source.clone(),
        )
        .fact(
            format!("{} VIL", b.pin_name(found.device)),
            shown(cx, found.device, found.vil),
            found.vil.source.clone(),
        )
        .fix("put the device on a side of the buffer without an offset, or use a buffer without a static offset");
    let mut supplies: Vec<NetId> = [found.low_at.supply, found.vil_at.supply]
        .into_iter()
        .flatten()
        .collect();
    supplies.dedup();
    for supply in supplies {
        if let Some(voltage) = cx.power_tree().voltage(supply) {
            f = f.related_nets([supply]).fact(
                b.net(supply).name.clone(),
                format_si(voltage.value.0.nominal, Unit::Volt),
                voltage.source.clone(),
            );
        }
    }
    f.build()
}

impl Check for I2c13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The direct segments (buses joined by ties) with a pin the part database gives a raised low: two buffers with
    /// such pins, and devices whose stated input low threshold is below that low
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let i2c = cx.i2c();
        let offsets = offsets(cx);
        let mut out = Vec::new();
        for segment in &i2c.direct_segments {
            let nets: Vec<NetId> = segment.iter().flat_map(|i| lines(&i2c.buses[*i])).collect();
            let fitted_pins = |nets: &[NetId]| -> Vec<PinId> {
                nets.iter()
                    .flat_map(|n| net_pins(b, *n))
                    .filter(|p| cx.fitted(b.pin(*p).part))
                    .collect()
            };
            out.extend(in_series(cx, &offsets, &nets, &fitted_pins(&nets)));
            let mut met: BTreeMap<(PartId, PartId), Finding> = BTreeMap::new();
            for line in [0, 1] {
                let line: Vec<NetId> = segment
                    .iter()
                    .map(|i| lines(&i2c.buses[*i])[line])
                    .collect();
                for found in not_seen(cx, &offsets, &fitted_pins(&line)) {
                    let parts = [found.buffer, found.device].map(|p| b.pin(p).part);
                    let Some(net) = b.pin(found.buffer).net else {
                        continue;
                    };
                    met.entry((parts[0], parts[1]))
                        .or_insert_with(|| device_finding(cx, &found, net));
                }
            }
            out.extend(met.into_values());
        }
        out
    }
}

inventory::submit!(Registered(&I2c13));

#[cfg(test)]
mod tests {
    #[test]
    fn raised_lows() {
        // The B sides of U1 and U2 face each other, as do U3 and the B side of U4 behind 0 Ω links. U5's B side faces
        // U6, which needs 0.4 V. Right: U7's A side on U8's B side, and U9 with a VIL of 0.99 V on U8's B side.
        let found = crate::testing::fingerprints(&super::I2c13, "i2c-13_static_offset_buffers");
        assert_eq!(
            found,
            [
                "I2C-13:part U1|part U2",
                "I2C-13:part U3|part U4",
                "I2C-13:part U5|part U6"
            ],
            "{found:?}"
        );
    }
}
