//! The I2C devices that lose their supply while the pull-ups still hold the bus up, for `I2C-11` and `BKF-8`

use super::{lines, names};
use crate::bkf::bkf_clamps::{Unpowered, supply, unpowered};
use crate::finding::FindingBuilder;
use crate::text::{designators, pin_list};
use crate::{Ctx, meta::CheckMeta};
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::{BusIdx, Node, PullUp};
use erc_analysis::power_states::{Cause, OffWhile};
use erc_model::{Fact, NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The devices of one bus segment that one rail supplies, off while the segment's pull-ups are on
pub(crate) struct OffDevices {
    /// The buses that ties join to one
    pub segment: BTreeSet<BusIdx>,
    pub supply: NetId,
    pub pull_up: PullUp,
    pub why: Fact<OffWhile>,
    /// The SCL and SDA pins that pass the bus voltage on to their supply, with what says so
    pub clamps: BTreeMap<PinId, Fact<Unpowered>>,
    /// The devices on the segment whose supply can be on meanwhile
    pub powered: BTreeSet<PartId>,
}

impl OffDevices {
    /// Whether the data of a part, not the rule for CMOS pins, says that a pin has a clamp diode
    pub fn certain(&self) -> bool {
        self.clamps.values().any(|c| !c.source.is_estimate())
    }

    /// The finding with what both checks say: the subjects, the reason, the pins and their sources
    pub fn finding<'c, 'a>(
        &self,
        cx: &'c Ctx<'a>,
        meta: &'static CheckMeta,
    ) -> FindingBuilder<'c, 'a> {
        let b = cx.board();
        let pins: Vec<PinId> = self.clamps.keys().copied().collect();
        let (off, on) = (&b.net(self.supply).name, &b.net(self.pull_up.rail).name);
        let pulls = [self.pull_up.scl, self.pull_up.sda];
        let held = if self.powered.is_empty() {
            String::new()
        } else {
            format!(
                ", and no transfer works for {}",
                designators(cx, self.powered.iter().copied())
            )
        };
        let mut finding = cx
            .finding(meta)
            .nets(
                self.segment
                    .iter()
                    .flat_map(|i| lines(&cx.i2c().buses[*i])),
            )
            .net(self.supply)
            .related_nets([self.pull_up.rail])
            .related_pins(pins.iter().copied())
            .related_pins(self.why.value.pins())
            .related_parts(pulls)
            .related_parts(self.powered.iter().copied())
            .related_parts(self.why.value.parts(b))
            .message(format!(
                "I2C bus {}: {off} is off when {}, while {} pull the bus up to {on}: the clamp diodes of {} feed {off} from the bus and hold it low{held}",
                names(cx, &self.segment),
                self.why.value.reason(b),
                designators(cx, pulls),
                pin_list(cx, &pins),
            ))
            .fact(
                format!("{off} off while {on} is on"),
                &self.why.value.state,
                self.why.source.clone(),
            )
            .input("supply", off)
            .input("pull-up rail", on);
        for (pin, clamp) in &self.clamps {
            finding = finding.fact(
                format!("{} without supply", b.pin_name(*pin)),
                "clamps to its supply",
                clamp.source.clone(),
            );
        }
        finding
    }
}

/// Every group of devices whose supply can be off while the bus is pulled up, one per segment and supply. A device
/// whose supply is not known, or that stands the bus voltage without one, is in none.
pub(crate) fn off_devices(cx: &Ctx) -> Vec<OffDevices> {
    let i2c = cx.i2c();
    let mut out = Vec::new();
    for segment in &i2c.direct_segments {
        let mut found: BTreeMap<NetId, OffDevices> = BTreeMap::new();
        let supplied = supplies(cx, segment);
        for (_, pull_up) in i2c.pull_ups(segment) {
            for (pin, supply) in &supplied {
                if found
                    .get(supply)
                    .is_some_and(|f| f.pull_up.rail != pull_up.rail)
                {
                    continue;
                }
                let Some(why) = off_while(cx, *supply, pull_up.rail) else {
                    continue;
                };
                let clamp = cx
                    .power_tree()
                    .volts(pull_up.rail)
                    .and_then(|volts| unpowered(cx, *pin, volts))
                    .filter(|does| does.value == Unpowered::Clamps);
                let Some(clamp) = clamp else {
                    continue;
                };
                found
                    .entry(*supply)
                    .or_insert_with(|| OffDevices {
                        segment: segment.clone(),
                        supply: *supply,
                        pull_up,
                        powered: powered(cx, &supplied, *supply, &why.value),
                        why,
                        clamps: BTreeMap::new(),
                    })
                    .clamps
                    .insert(*pin, clamp);
            }
        }
        out.extend(found.into_values());
    }
    out
}

/// Why `off` is off while `on` is on, unless the answer is only that a part of unknown control may be off
pub(crate) fn off_while(cx: &Ctx, off: NetId, on: NetId) -> Option<Fact<OffWhile>> {
    cx.power_states().off_while(off, on).filter(|why| {
        !why.value
            .causes
            .iter()
            .any(|cause| matches!(cause, Cause::Unclear(_)))
    })
}

/// Whether `net` is on in the state of `why`
pub(crate) fn on_meanwhile(cx: &Ctx, why: &OffWhile, net: NetId) -> bool {
    net == why.on
        || cx
            .power_states()
            .states
            .iter()
            .any(|state| state.name == why.state && state.is_on(net))
}

/// The SCL and SDA pins of the devices on a segment, with the supply each refers to
fn supplies(cx: &Ctx, segment: &BTreeSet<BusIdx>) -> BTreeMap<PinId, NetId> {
    let b = cx.board();
    let mut out = BTreeMap::new();
    for bus in segment.iter().map(|i| &cx.i2c().buses[*i]) {
        let devices: BTreeSet<PartId> = bus
            .nodes
            .iter()
            .filter_map(|node| match node {
                Node::Device(part) => Some(*part),
                _ => None,
            })
            .collect();
        for pin in lines(bus).into_iter().flat_map(|net| net_pins(b, net)) {
            if devices.contains(&b.pin(pin).part)
                && let Some(supply) = supply(cx, pin)
            {
                out.insert(pin, supply.value);
            }
        }
    }
    out
}

/// The devices that `why` leaves on, those on `off` left out
fn powered(
    cx: &Ctx,
    supplied: &BTreeMap<PinId, NetId>,
    off: NetId,
    why: &OffWhile,
) -> BTreeSet<PartId> {
    supplied
        .iter()
        .filter(|(_, supply)| **supply != off && on_meanwhile(cx, why, **supply))
        .map(|(pin, _)| cx.board().pin(*pin).part)
        .collect()
}
