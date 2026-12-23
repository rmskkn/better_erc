//! `I2C-15` Mux channels that can join colliding devices, or too much capacitance

use super::i2c_address::{Addressed, Clash, address_fact, clashes, inputs, shown, with_values};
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
use std::collections::{BTreeMap, BTreeSet, VecDeque};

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
pub(super) struct Mux {
    part: PartId,
    pub upstream: usize,
    pub channels: BTreeSet<usize>,
    /// Several channels can be on at the same time
    together: bool,
    /// Where the datasheet says so
    doc: String,
    source: Provenance,
}

/// The multiplexers whose own bus and at least one channel are I2C buses of the board
pub(super) fn muxes(cx: &Ctx, addressed: &Addressed) -> Vec<Mux> {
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

/// A mux on the way from one bus to another
#[derive(Clone, Copy, PartialEq, Eq)]
struct Step {
    /// The index in the list of muxes
    mux: usize,
    /// From a channel to the mux's own bus
    up: bool,
}

/// The shortest way from one bus to another over muxes; `None` when none joins them
fn way(muxes: &[Mux], from: usize, to: usize) -> Option<Vec<(Step, usize)>> {
    let mut seen = BTreeSet::from([from]);
    let mut next: VecDeque<(usize, Vec<(Step, usize)>)> = VecDeque::from([(from, Vec::new())]);
    while let Some((at, way)) = next.pop_front() {
        if at == to {
            return Some(way);
        }
        for (i, mux) in muxes.iter().enumerate() {
            let up = mux.channels.contains(&at).then_some((true, mux.upstream));
            let down = (mux.upstream == at)
                .then(|| mux.channels.iter().map(|c| (false, *c)))
                .into_iter()
                .flatten();
            for (up, bus) in up.into_iter().chain(down) {
                if seen.insert(bus) {
                    let mut way = way.clone();
                    way.push((Step { mux: i, up }, bus));
                    next.push_back((bus, way));
                }
            }
        }
    }
    None
}

/// Parts at one address with the same muxes between them
#[derive(Default)]
struct Joined {
    parts: BTreeSet<PartId>,
    /// One of them is on the way of another to the controller, so that the muxes cannot keep them apart
    in_line: bool,
}

/// The parts at one address on different buses that muxes can join, one finding for the same muxes and parts
fn colliding(cx: &Ctx, addressed: &Addressed, muxes: &[Mux]) -> Vec<Finding> {
    let buses: BTreeSet<usize> = muxes
        .iter()
        .flat_map(|mux| mux.channels.iter().copied().chain([mux.upstream]))
        .collect();
    let on: Vec<(usize, Vec<&I2cDevice>)> = buses
        .into_iter()
        .map(|set| (set, addressed.on(cx, &addressed.joined[set])))
        .collect();
    let all: Vec<&I2cDevice> = on.iter().flat_map(|(_, d)| d).copied().collect();
    let mut out = Vec::new();
    for clash in clashes(&all) {
        let places: Vec<(usize, Vec<PartId>)> = on
            .iter()
            .map(|(set, devices)| {
                let here = devices.iter().map(|d| d.part);
                (*set, here.filter(|p| clash.has(*p)).collect())
            })
            .filter(|(_, parts): &(usize, Vec<PartId>)| !parts.is_empty())
            .collect();
        let mut found: BTreeMap<BTreeSet<usize>, Joined> = BTreeMap::new();
        for (i, (from, here)) in places.iter().enumerate() {
            for (to, there) in &places[i + 1..] {
                let Some(way) = way(muxes, *from, *to) else {
                    continue;
                };
                // A part on a bus between the two collides with each of them already
                let between = &way[..way.len() - 1];
                if between
                    .iter()
                    .any(|(_, bus)| places.iter().any(|p| p.0 == *bus))
                {
                    continue;
                }
                let on_way: BTreeSet<usize> = way.iter().map(|(step, _)| step.mux).collect();
                let one_channel_at_a_time = way
                    .windows(2)
                    .any(|w| w[0].0.mux == w[1].0.mux && !muxes[w[0].0.mux].together);
                if one_channel_at_a_time {
                    continue;
                }
                let joined = found.entry(on_way).or_default();
                joined.parts.extend(here.iter().chain(there));
                joined.in_line |= way.iter().all(|(step, _)| step.up == way[0].0.up);
            }
        }
        for (on_way, joined) in found {
            let on_way: Vec<&Mux> = on_way.iter().map(|i| &muxes[*i]).collect();
            out.push(collision(cx, &clash, &on_way, &joined));
        }
    }
    out
}

fn collision(cx: &Ctx, clash: &Clash, muxes: &[&Mux], joined: &Joined) -> Finding {
    let who = with_values(cx, joined.parts.iter().copied());
    let at = shown(&clash.addresses);
    let switches = with_values(cx, muxes.iter().map(|m| m.part));
    let (message, fix) = match (joined.in_line, muxes.len()) {
        (true, 1) => (
            format!(
                "{who} answer at the same address {at} on both sides of {switches}: they collide while it connects them"
            ),
            "another strap setting: a multiplexer separates its channels from each other, not from its own bus",
        ),
        (true, _) => (
            format!(
                "{who} answer at the same address {at} with {switches} between them: they collide while these connect them"
            ),
            "another strap setting: a multiplexer separates its channels from each other, not from its own bus",
        ),
        (false, 1) => (
            format!(
                "{who} answer at the same address {at} on different channels of {switches}, which can turn several on together"
            ),
            "firmware that turns on one channel at a time and a note of it on the schematic, a multiplexer that cannot join channels, or other strap settings",
        ),
        (false, _) => (
            format!(
                "{who} answer at the same address {at} behind {switches}, which can have a channel on at the same time"
            ),
            "firmware that turns off the channels of one multiplexer before it turns on another's and a note of it on the schematic, or other strap settings",
        ),
    };
    let mut f = cx
        .finding(&META)
        .parts(muxes.iter().map(|m| m.part))
        .parts(joined.parts.iter().copied())
        .message(message)
        .fix(fix);
    if let ([mux], false) = (muxes, joined.in_line) {
        f = channels_fact(f, cx, mux);
    }
    for device in clash
        .devices
        .iter()
        .filter(|d| joined.parts.contains(&d.part))
    {
        f = address_fact(f, cx, device);
    }
    f.build()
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
        let muxes = muxes(cx, &addressed);
        let mut out = colliding(cx, &addressed, &muxes);
        out.extend(
            muxes
                .iter()
                .filter_map(|mux| overloaded(cx, &addressed, mux)),
        );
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
        // address of U7, which is on U5's own bus. U8 has 220 pF on its own bus and on a channel. U14 is
        // behind two muxes and U13 on the bus of the first. U17 and U18 are behind two muxes of one bus. The twin
        // of U20 behind U19 is not fitted.
        let case = "i2c-15_switch_channels";
        let found = fingerprints(&super::I2c15, case);
        assert_eq!(
            found,
            [
                "I2C-15:net /SCL_E|net /SCL_E0|net /SDA_E|net /SDA_E0|part U8",
                "I2C-15:part U11|part U12|part U13|part U14",
                "I2C-15:part U15|part U16|part U17|part U18",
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
