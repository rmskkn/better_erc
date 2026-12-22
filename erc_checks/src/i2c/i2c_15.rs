//! `I2C-15` Mux channels that can join colliding devices, or too much capacitance

use super::i2c_address::{Addressed, address_fact, clashes, inputs, shown, with_values};
use super::i2c_capacitance::{
    BUS_SPEED, CABLE_CAPACITANCE, PIN_CAPACITANCE, TRACE_CAPACITANCE, assumed, estimate, mode,
    picofarads,
};
use super::{lines, names};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::i2c::BusIdx;
use erc_analysis::i2c_address::I2cDevice;
use erc_model::{PartId, Provenance};
use std::collections::BTreeSet;

pub struct I2c15;

static META: CheckMeta = CheckMeta {
    id: "I2C-15",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        BUS_SPEED,
        PIN_CAPACITANCE,
        TRACE_CAPACITANCE,
        CABLE_CAPACITANCE,
    ],
};

/// A multiplexer or switch with the buses it connects, each as an index in [`Addressed::joined`]
struct Mux {
    part: PartId,
    upstream: usize,
    channels: BTreeSet<usize>,
    /// Several channels can be on at the same time
    together: bool,
    /// Where the datasheet says so
    doc: String,
    source: Provenance,
}

/// The multiplexers whose own bus and at least one channel are I2C buses of the board
fn muxes(cx: &Ctx, addressed: &Addressed) -> Vec<Mux> {
    let inputs = inputs(cx);
    addressed
        .devices
        .iter()
        .filter_map(|device| {
            let entry = cx.part_data().get(device.part)?;
            let channels = entry.data.i2c.as_ref()?.channels.as_ref()?;
            let upstream = addressed.joined_with(cx, device.scl, device.sda)?;
            let joined: BTreeSet<usize> = channels
                .pins
                .iter()
                .filter_map(|[scl, sda]| {
                    let scl = inputs.net_of(device.part, scl)?;
                    let sda = inputs.net_of(device.part, sda)?;
                    addressed.joined_with(cx, scl, sda)
                })
                .filter(|set| *set != upstream)
                .collect();
            (!joined.is_empty()).then(|| Mux {
                part: device.part,
                upstream,
                channels: joined,
                together: channels.together,
                doc: channels.doc.clone(),
                source: device.source.clone(),
            })
        })
        .collect()
}

/// The parts on different sides of `mux` that answer at the same address once it connects them
fn colliding(cx: &Ctx, addressed: &Addressed, mux: &Mux) -> Vec<Finding> {
    let on = |set: usize| addressed.on(cx, &addressed.joined[set]);
    let upstream = on(mux.upstream);
    let channels: Vec<Vec<&I2cDevice>> = mux.channels.iter().map(|c| on(*c)).collect();
    let all: Vec<&I2cDevice> = upstream
        .iter()
        .chain(channels.iter().flatten())
        .copied()
        .collect();
    let mut out = Vec::new();
    for clash in clashes(&all) {
        let is_in = |side: &[&I2cDevice]| {
            side.iter()
                .any(|d| clash.devices.iter().any(|c| c.part == d.part))
        };
        let with_upstream = is_in(&upstream);
        let channel_count = channels.iter().filter(|c| is_in(c)).count();
        let switch = with_values(cx, [mux.part]);
        let who = with_values(cx, clash.parts());
        let at = shown(&clash.addresses);
        let (message, fix) = if with_upstream && channel_count > 0 {
            (
                format!(
                    "{who} answer at the same address {at} on both sides of {switch}: they collide while it connects them"
                ),
                "another strap setting: a multiplexer separates its channels from each other, not from its own bus",
            )
        } else if mux.together && channel_count > 1 {
            (
                format!(
                    "{who} answer at the same address {at} on different channels of {switch}, which can turn several on together"
                ),
                "firmware that turns on one channel at a time and a note of it on the schematic, a multiplexer that cannot join channels, or other strap settings",
            )
        } else {
            continue;
        };
        let mut f = cx
            .finding(&META)
            .part(mux.part)
            .parts(clash.parts())
            .message(message)
            .fix(fix);
        if !with_upstream {
            f = channels_fact(f, cx, mux);
        }
        for device in &clash.devices {
            f = address_fact(f, cx, device);
        }
        out.push(f.build());
    }
    out
}

fn channels_fact<'f, 'a>(f: FindingBuilder<'f, 'a>, cx: &Ctx, mux: &Mux) -> FindingBuilder<'f, 'a> {
    f.fact(
        format!("{} channels", cx.board().part(mux.part).designator),
        format!("any combination at the same time ({})", mux.doc),
        mux.source.clone(),
    )
}

/// The buses a switch can join when their capacitance is over the limit only together: a bus over it alone is
/// `I2C-21`'s
fn overloaded(cx: &Ctx, addressed: &Addressed, mux: &Mux) -> Option<Finding> {
    if !mux.together {
        return None;
    }
    let i2c = cx.i2c();
    let own = cx.part_data().get(mux.part)?.data.i2c.as_ref()?;
    let inputs = inputs(cx);
    let device = addressed.devices.iter().find(|d| d.part == mux.part)?;
    let channels = own.channels.iter().flat_map(|c| &c.pins);
    let sides = std::iter::once(Some([device.scl, device.sda]))
        .chain(channels.map(|[scl, sda]| {
            Some([inputs.net_of(mux.part, scl)?, inputs.net_of(mux.part, sda)?])
        }));
    // Only what a switch joins directly: a translator or a buffer keeps the capacitance behind it apart
    let segments: BTreeSet<&BTreeSet<BusIdx>> = sides
        .flatten()
        .filter_map(|side| i2c.buses.iter().position(|bus| lines(bus) == side))
        .filter_map(|bus| i2c.direct_segment(bus))
        .collect();
    let mode = mode(cx, &META);
    let max = mode.capacitance_max;
    let (mut scl, mut sda) = (0.0, 0.0);
    let mut terms = Vec::new();
    for segment in &segments {
        let c = estimate(cx, &META, segment);
        let (on_scl, on_sda) = (c.scl.total(), c.sda.total());
        if on_scl > max || on_sda > max {
            return None;
        }
        scl += on_scl;
        sda += on_sda;
        terms.push(format!(
            "{} {}",
            names(cx, segment),
            picofarads(on_scl.max(on_sda))
        ));
    }
    let total = scl.max(sda);
    if total <= max {
        return None;
    }
    let buses: BTreeSet<BusIdx> = segments.iter().copied().flatten().copied().collect();
    let f = cx
        .finding(&META)
        .part(mux.part)
        .nets(buses.iter().flat_map(|i| lines(&i2c.buses[*i])))
        .message(format!(
            "{} can join the I2C buses {}: an estimated {} on a line, over the {} allowed at {}",
            with_values(cx, [mux.part]),
            names(cx, &buses),
            picofarads(total),
            picofarads(max),
            mode.speed
        ))
        .fact("capacitance", terms.join(", "), assumed())
        .fact(
            BUS_SPEED.name,
            mode.speed,
            cx.param_source(&META, BUS_SPEED.name),
        )
        .fix("firmware that turns on one channel at a time and a note of it on the schematic, or a switch with buffered channels");
    Some(channels_fact(f, cx, mux).build())
}

impl Check for I2c15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The multiplexers and switches of the part database: the parts on their sides that share an address, and the
    /// capacitance of the buses a switch can join
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let addressed = Addressed::of(cx);
        let mut out = Vec::new();
        for mux in muxes(cx, &addressed) {
            out.extend(colliding(cx, &addressed, &mux));
            out.extend(overloaded(cx, &addressed, &mux));
        }
        out
    }
}

inventory::submit!(Registered(&I2c15));

#[cfg(test)]
mod tests {
    use crate::Confidence;
    use crate::testing::{fingerprints, report_with, with_project};

    #[test]
    fn channels_that_join() {
        // U2 and U3 are twins on two channels of U1, and U4 on the third has an address of its own. U6 is at the
        // address of U7, which is on U5's own bus. U8 has 220 pF on its own bus and on a channel.
        let case = "i2c-15_switch_channels";
        let found = fingerprints(&super::I2c15, case);
        assert_eq!(
            found,
            [
                "I2C-15:net /SCL_E|net /SCL_E0|net /SDA_E|net /SDA_E0|part U8",
                "I2C-15:part U1|part U2|part U3",
                "I2C-15:part U5|part U6|part U7"
            ],
            "{found:?}"
        );
        let report = report_with(&super::I2c15, case, &with_project(case));
        let estimates: Vec<&str> = report
            .findings
            .iter()
            .filter(|f| f.confidence == Confidence::Estimate)
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(
            estimates,
            ["I2C-15:net /SCL_E|net /SCL_E0|net /SDA_E|net /SDA_E0|part U8"]
        );
    }
}
