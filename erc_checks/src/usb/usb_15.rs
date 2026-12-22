//! `USB-15` SuperSpeed pairs without an orientation mux

use super::{connected, type_c};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_high_speed_lane;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Usb15;

static META: CheckMeta = CheckMeta {
    id: "USB-15",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "series_max",
        default: 10.0,
        unit: "ohm",
        doc: "the largest resistance in series with a lane that the lane is followed through",
        choices: &[],
    }],
};

/// The contacts of the lane that is live in one plug orientation: TX1 with RX1, and TX2 with RX2
const LANES: [[&str; 4]; 2] = [["A2", "A3", "B10", "B11"], ["B2", "B3", "A10", "A11"]];

/// One of the two SuperSpeed lanes of a receptacle
struct Lane {
    /// The contacts, in the order of [`LANES`]
    contacts: Vec<PinId>,
    /// The nets a signal on them runs over: through coupling capacitors, chokes and small resistors, not through a mux
    nets: BTreeSet<NetId>,
    /// The SuperSpeed pins of ICs on these nets
    ends: BTreeSet<PinId>,
    /// Whether another part that could carry the signal on is on these nets
    goes_on: bool,
}

impl Lane {
    fn of(cx: &Ctx, connector: PartId, numbers: &[&str]) -> Lane {
        let b = cx.board();
        let contacts: Vec<PinId> = numbers
            .iter()
            .filter_map(|number| {
                b.part(connector)
                    .pins
                    .iter()
                    .copied()
                    .find(|p| b.pin(*p).number.eq_ignore_ascii_case(number))
            })
            .collect();
        let power = cx.power();
        let series_max = cx.param(&META, "series_max");
        let mut nets = BTreeSet::new();
        for start in contacts.iter().filter_map(|p| connected(cx, *p)) {
            if power.is_power_net(start) {
                continue;
            }
            nets.insert(start);
            nets.extend(
                cx.conduction()
                    .reach(power, start, Mode::Ac, Limits::default())
                    .into_iter()
                    .filter(|path| path.ohms.is_none_or(|ohms| ohms <= series_max))
                    .map(|path| path.end)
                    .filter(|end| !power.is_power_net(*end)),
            );
        }
        let mut ends = BTreeSet::new();
        let mut goes_on = false;
        for pin in nets.iter().flat_map(|net| net_pins(b, *net)) {
            let p = b.pin(pin);
            let class = cx.classes().get(p.part);
            if p.part == connector || !cx.fitted(p.part) || is_passive(class) {
                continue;
            }
            goes_on = true;
            if !class.is_connector() && is_high_speed_lane(&p.name) {
                ends.insert(pin);
            }
        }
        Lane {
            contacts,
            nets,
            ends,
            goes_on,
        }
    }

    fn parts(&self, cx: &Ctx) -> BTreeSet<PartId> {
        self.ends.iter().map(|p| cx.board().pin(*p).part).collect()
    }
}

/// A part that ends no signal and passes none that [`Mode::Ac`] does not follow
fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_diode()
        || matches!(
            class,
            PartClass::Inductor | PartClass::FerriteBead | PartClass::TestPoint
        )
}

fn finding(cx: &Ctx, connector: PartId, wired: &Lane, other: &Lane) -> Finding {
    let b = cx.board();
    let parts = wired.parts(cx);
    let joined = !wired.nets.is_disjoint(&other.nets);
    let what = if joined {
        format!(
            "are joined to {} on the way to {}: the lane that is not plugged in hangs on the pairs as a stub",
            pin_list(cx, &other.contacts),
            designators(cx, parts.iter().copied())
        )
    } else {
        format!(
            "go to {}, and {} go nowhere: SuperSpeed works in one plug orientation only",
            designators(cx, parts.iter().copied()),
            pin_list(cx, &other.contacts)
        )
    };
    cx.finding(&META)
        .part(connector)
        .parts(parts)
        .related_pins(wired.contacts.iter().chain(&other.contacts).copied())
        .related_pins(wired.ends.iter().copied())
        .message(format!(
            "Type-C receptacle {}: SuperSpeed contacts {} {what}",
            b.part(connector).designator,
            pin_list(cx, &wired.contacts),
        ))
        .fix("a 2:1 SuperSpeed mux switched by the CC orientation, or a controller with both lanes on the connector")
        .build()
}

impl Check for Usb15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The two SuperSpeed lanes of each Type-C receptacle, each followed to the SuperSpeed pins of ICs: one lane that
    /// reaches such an IC while the other goes nowhere, or both on the same nets, is a finding. Lanes that reach a
    /// part on nets of their own are left alone: a mux, or a controller that handles both orientations.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for connector in type_c(cx, false) {
            let [one, two] = LANES.map(|numbers| Lane::of(cx, connector, &numbers));
            let (wired, other) = if one.ends.is_empty() {
                (two, one)
            } else {
                (one, two)
            };
            let joined = !wired.nets.is_disjoint(&other.nets);
            if !wired.ends.is_empty()
                && other.contacts.len() == wired.contacts.len()
                && (joined || !other.goes_on)
            {
                out.push(finding(cx, connector, &wired, &other));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Usb15));

#[cfg(test)]
mod tests {
    #[test]
    fn one_lane_without_a_mux() {
        // J1 has one lane on U1, J3 both lanes joined on U4; J2 (a mux), J4 (USB 2.0 only) and the plug J5 quiet
        let found = crate::testing::fingerprints(&super::Usb15, "usb-15_one_lane");
        assert_eq!(
            found,
            ["USB-15:part J1|part U1", "USB-15:part J3|part U4"],
            "{found:?}"
        );
    }
}
