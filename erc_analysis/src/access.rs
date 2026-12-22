//! Where a probe, a cable or a bodge wire can touch a net: test points and connector pins on it, or one series
//! part (a resistor, ferrite, net tie or jumper) away; and the groups of nets joined by 0 Ω links. What the DBG
//! and TEST checks ask of every debug, bus and power net.

use crate::class::PartClasses;
use crate::graph::net_pins;
use crate::package::Package;
use crate::power::Power;
use crate::value::Values;
use erc_model::class::ConnectorKind;
use erc_model::layout::{Footprint, Layout, Pt};
use erc_model::{Board, NetId, PartClass, PartId, PinId, View};
use std::collections::{BTreeMap, BTreeSet};

/// A part whose pads a probe or a cable reaches: a test point or a connector. Fitted or not: a DNP header's
/// footprint is still there to solder to.
pub fn is_access(classes: &PartClasses, part: PartId) -> bool {
    let c = classes.get(part);
    c == PartClass::TestPoint || c.is_connector()
}

/// The narrowest connector pad pitch a probe or a soldered wire still goes to by default, mm: 1.27 mm headers
/// count, 1.0 mm and finer do not
pub const CONNECTOR_PITCH_MM_MIN: f64 = 1.27;

/// Why neither a probe nor a soldered wire goes to a connector's pads
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutOfReach {
    /// Shielded, or fine pitch by nature
    Kind(ConnectorKind),
    /// Its pads are this far apart, mm: less than the minimum
    Pitch(f64),
}

/// Why no probe goes to a part of `class` with its pads `pitch_mm` apart: a connector kind that is shielded or fine
/// pitch by nature, or a connector with a pitch below `pitch_mm_min`. A connector of unknown pitch is in reach, and so
/// is any other part.
pub fn out_of_reach(
    class: PartClass,
    pitch_mm: Option<f64>,
    pitch_mm_min: f64,
) -> Option<OutOfReach> {
    use ConnectorKind as K;
    let PartClass::Connector { kind } = class else {
        return None;
    };
    match kind {
        Some(
            k @ (K::UsbA
            | K::UsbB
            | K::UsbMicro
            | K::UsbC
            | K::Hdmi
            | K::MicroHdmi
            | K::Rj45
            | K::Card
            | K::Fpc
            | K::Coax),
        ) => Some(OutOfReach::Kind(k)),
        Some(K::Barrel | K::TerminalBlock | K::Header) | None => pitch_mm
            .filter(|p| *p < pitch_mm_min)
            .map(OutOfReach::Pitch),
    }
}

/// A footprint's pad pitch, mm: the nearest two of its numbered pads, centre to centre, rounded to the µm; none with
/// fewer than two
pub fn pad_pitch_mm(layout: &Layout, footprint: &Footprint) -> Option<f64> {
    let at: Vec<Pt> = footprint
        .pads
        .iter()
        .map(|p| layout.pad(*p))
        .filter(|p| !p.number.is_empty() && p.kind != "np_thru_hole")
        .map(|p| p.at)
        .collect();
    let mut nearest: Option<f64> = None;
    for (i, a) in at.iter().enumerate() {
        for b in &at[i + 1..] {
            let d = ((a.x - b.x) as f64).hypot((a.y - b.y) as f64);
            if d > 0.0 && nearest.is_none_or(|n| d < n) {
                nearest = Some(d);
            }
        }
    }
    nearest.map(|d| (d / 1e3).round() / 1e3)
}

/// A part's pad pitch, mm: from its footprint on the board when the board file was read, else from the footprint's
/// name
pub fn part_pitch_mm(board: &Board, part: PartId) -> Option<f64> {
    let placed = board.layout.as_ref().and_then(|l| {
        let f = l.footprints.iter().find(|f| f.part == Some(part))?;
        pad_pitch_mm(l, f)
    });
    placed.or_else(|| Package::of(board, part)?.pitch_mm())
}

/// The test point and connector pins on a net
pub fn access_pins(view: View, classes: &PartClasses, net: NetId) -> Vec<PinId> {
    let b = view.board;
    net_pins(b, net)
        .filter(|p| is_access(classes, b.pin(*p).part))
        .collect()
}

/// A fitted two-pin part a signal passes through in series: a resistor, ferrite, net tie or jumper
pub fn is_series(view: View, classes: &PartClasses, part: PartId) -> bool {
    let c = classes.get(part);
    view.fitted(part) && view.board.part(part).pins.len() == 2 && (c.is_resistor() || c.is_dc_tie())
}

/// The nets one series part away from `net`, with the part: the far side of every series resistor, ferrite,
/// net tie or jumper on it. A far side on a rail or ground is a pull, not a series part, and is left out.
pub fn series_neighbours(
    view: View,
    classes: &PartClasses,
    power: &Power,
    net: NetId,
) -> Vec<(PartId, NetId)> {
    let b = view.board;
    let mut out = Vec::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if !is_series(view, classes, part) {
            continue;
        }
        let far = b
            .part(part)
            .pins
            .iter()
            .filter(|p| **p != pin)
            .find_map(|p| b.pin(*p).net);
        if let Some(far) = far
            && far != net
            && !power.is_power_net(far)
        {
            out.push((part, far));
        }
    }
    out
}

/// Where a probe reaches a net: a test point or connector pin, on the net itself (`via` none) or behind one
/// series part
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reach {
    pub pin: PinId,
    pub via: Option<PartId>,
}

/// The test point and connector pins on `net` or one series part away
pub fn reach(view: View, classes: &PartClasses, power: &Power, net: NetId) -> Vec<Reach> {
    let mut out: Vec<Reach> = access_pins(view, classes, net)
        .into_iter()
        .map(|pin| Reach { pin, via: None })
        .collect();
    for (part, far) in series_neighbours(view, classes, power, net) {
        out.extend(
            access_pins(view, classes, far)
                .into_iter()
                .map(|pin| Reach {
                    pin,
                    via: Some(part),
                }),
        );
    }
    out.sort();
    out.dedup();
    out
}

/// A fitted part that joins its two nets with no resistance worth the name: a 0 Ω resistor, a net tie, a
/// jumper
pub fn is_zero_ohm(view: View, classes: &PartClasses, values: &Values, part: PartId) -> bool {
    let c = classes.get(part);
    view.fitted(part)
        && view.board.part(part).pins.len() == 2
        && (matches!(c, PartClass::NetTie | PartClass::Jumper)
            || (c.is_resistor() && values.get(part).value == Some(0.0)))
}

/// Nets joined by 0 Ω links ([`is_zero_ohm`]): every net with a link maps to the smallest net id of its group;
/// a net without one is its own group and not in the map
pub fn zero_ohm_groups(
    view: View,
    classes: &PartClasses,
    values: &Values,
) -> BTreeMap<NetId, NetId> {
    let b = view.board;
    let mut parent: BTreeMap<NetId, NetId> = BTreeMap::new();
    fn root(parent: &mut BTreeMap<NetId, NetId>, n: NetId) -> NetId {
        let mut r = n;
        while let Some(&p) = parent.get(&r) {
            if p == r {
                break;
            }
            r = p;
        }
        parent.insert(n, r);
        r
    }
    for part in view.fitted_components() {
        if !is_zero_ohm(view, classes, values, part) {
            continue;
        }
        let nets: BTreeSet<NetId> = b
            .part(part)
            .pins
            .iter()
            .filter_map(|p| b.pin(*p).net)
            .collect();
        let mut it = nets.into_iter();
        let (Some(a), Some(c)) = (it.next(), it.next()) else {
            continue;
        };
        parent.entry(a).or_insert(a);
        parent.entry(c).or_insert(c);
        let (ra, rc) = (root(&mut parent, a), root(&mut parent, c));
        parent.insert(ra.max(rc), ra.min(rc));
    }
    let nets: Vec<NetId> = parent.keys().copied().collect();
    nets.into_iter()
        .map(|n| (n, root(&mut parent, n)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connectors_out_of_reach() {
        let judge = |kind, pitch_mm| {
            out_of_reach(
                PartClass::Connector { kind },
                pitch_mm,
                CONNECTOR_PITCH_MM_MIN,
            )
        };
        let header = Some(ConnectorKind::Header);
        assert_eq!(judge(header, Some(2.54)), None);
        assert_eq!(judge(header, Some(1.27)), None, "the minimum itself counts");
        assert_eq!(judge(header, Some(0.5)), Some(OutOfReach::Pitch(0.5)));
        assert_eq!(judge(None, Some(0.4)), Some(OutOfReach::Pitch(0.4)));
        assert_eq!(judge(None, None), None, "nothing tells");
        assert_eq!(
            judge(Some(ConnectorKind::UsbC), Some(2.0)),
            Some(OutOfReach::Kind(ConnectorKind::UsbC))
        );
        assert_eq!(
            out_of_reach(PartClass::TestPoint, Some(0.5), CONNECTOR_PITCH_MM_MIN),
            None
        );
    }
}
