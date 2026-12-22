//! DC on RF lines: what the part data says of it at each RF pin, and the nets a line reaches without a capacitor in
//! between. Shared by `RF-3` and `RF-8`.

use crate::Ctx;
use crate::meta::Param;
use crate::package_pins::from_entry;
use erc_analysis::conduction::Element;
use erc_analysis::pins::named_pins;
use erc_model::part_data::RfDc;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::{BTreeSet, VecDeque};

pub(super) const FEED_MAX: Param = Param {
    name: "feed_max",
    default: 10_000.0,
    unit: "ohm",
    doc: "the largest resistance between a rail and an RF line that counts as a DC feed",
    choices: &[],
};

/// An RF pin with a statement about DC in the part data
pub(super) struct DcPort<'c> {
    pub pin: PinId,
    pub part: PartId,
    pub net: NetId,
    pub dc: RfDc,
    /// The highest DC voltage at the pin, where the data gives it in volts
    pub volts_max: Option<f64>,
    /// The document and the place in it
    pub doc: &'c str,
    pub source: Provenance,
}

impl DcPort<'_> {
    /// Whether no DC voltage from outside may reach the pin
    pub fn takes_none(&self) -> bool {
        matches!(self.dc, RfDc::MustBlock | RfDc::BlockOrZero)
    }

    /// What the datasheet asks for, to read after "the datasheet"
    pub fn asks(&self) -> &'static str {
        match self.dc {
            RfDc::Blocked => "has the series capacitor inside the part",
            RfDc::MustBlock => "asks for a series capacitor at the pin",
            RfDc::BlockOrZero => "asks for a series capacitor at the pin or a line at 0 V",
            RfDc::Supplied => "asks for a series capacitor between the pin and the next part",
        }
    }
}

/// The RF pins of fitted parts that the part data describes, on nets that are neither rails nor grounds
pub(super) fn dc_ports<'c>(cx: &'c Ctx) -> Vec<DcPort<'c>> {
    let mut out: Vec<DcPort<'c>> = Vec::new();
    for part in cx.view().fitted_components() {
        let Some(entry) = cx.part_data().get(part) else {
            continue;
        };
        for data in &entry.data.pins {
            let Some(dc) = data.rf_dc else {
                continue;
            };
            for pin in named_pins(cx.view(), part, &data.names) {
                let net = cx.board().pin(pin).net;
                let Some(net) = net.filter(|n| !cx.power().is_power_net(*n)) else {
                    continue;
                };
                out.push(DcPort {
                    pin,
                    part,
                    net,
                    dc,
                    volts_max: data.abs_max.and_then(|level| level.volts(None)),
                    doc: &data.doc,
                    source: from_entry(entry),
                });
            }
        }
    }
    out
}

/// A net that a line conducts DC to
pub(super) struct Reached {
    pub net: NetId,
    /// The parts on the way, from the line
    pub parts: Vec<PartId>,
    pub ohms: f64,
}

/// The nets that `start` conducts DC to through at most `ohms_max` and `parts_max` parts, nearest first, `start`
/// itself first of all. Rails and grounds end a way. A diode is no way: it clamps the line and feeds nothing.
pub(super) fn dc_reach(cx: &Ctx, start: NetId, ohms_max: f64, parts_max: f64) -> Vec<Reached> {
    let mut out: Vec<Reached> = Vec::new();
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([Reached {
        net: start,
        parts: Vec::new(),
        ohms: 0.0,
    }]);
    while let Some(at) = queue.pop_front() {
        let ends = cx.power().is_power_net(at.net) || at.parts.len() as f64 >= parts_max;
        if !ends {
            for edge in cx.conduction().edges_at(at.net) {
                let own = match edge.element {
                    Element::Resistor(Some(ohms)) => ohms,
                    Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => 0.0,
                    _ => continue,
                };
                let far = edge.far(at.net);
                let ohms = at.ohms + own;
                if ohms > ohms_max || !seen.insert(far) {
                    continue;
                }
                let mut parts = at.parts.clone();
                parts.push(edge.part);
                queue.push_back(Reached {
                    net: far,
                    parts,
                    ohms,
                });
            }
        }
        out.push(at);
    }
    out
}

/// Whether a net is a rail and no ground
pub(super) fn is_rail(cx: &Ctx, net: NetId) -> bool {
    cx.power().is_power_net(net) && !cx.power().is_ground(net)
}
