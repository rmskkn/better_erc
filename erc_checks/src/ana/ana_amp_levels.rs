//! The DC levels at an op-amp's pins that the netlist settles, for `ANA-6` and `ANA-7`.
//!
//! Only rails, the ranges the project file states and the resistors between them give a level. A net that a connector,
//! a transistor, a diode, a switch or an IC may drive has none.

use super::adc_levels::{Source, source};
use super::connected;
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::lvl::level_links::Network;
use erc_analysis::analog::{AmpUnit, amp_supplies};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::power_tree::VoltageBy;
use erc_analysis::value::format_si;
use erc_model::part_data::PartEntry;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

/// Volts by which two levels differ through rounding alone
pub(super) const ROUNDING: f64 = 1e-6;

/// The lowest and the highest voltage of a rail or ground: the range the project file states, else the nominal voltage
/// twice. The tolerance of a regulator says nothing about a circuit that both of its sides follow.
pub(super) fn rail_range(cx: &Ctx, net: NetId) -> Option<(f64, f64)> {
    if cx.power().is_ground(net) {
        return Some((0.0, 0.0));
    }
    let (span, by) = cx.power_tree().voltage(net)?.value;
    Some(match by {
        VoltageBy::Project => (span.min, span.max),
        _ => (span.nominal, span.nominal),
    })
}

/// One end of a rail's range: the high one or the low one, with `fixed` held at its voltage
pub(super) fn rail_end(cx: &Ctx, net: NetId, high: bool, fixed: (NetId, f64)) -> Option<f64> {
    if net == fixed.0 {
        return Some(fixed.1);
    }
    let (low, top) = rail_range(cx, net)?;
    Some(if high { top } else { low })
}

/// The level of a net
#[derive(Clone, Debug)]
pub(super) struct DcLevel {
    pub volts: f64,
    /// The resistance it is seen through
    pub ohms: f64,
    /// The rails it comes from
    pub rails: BTreeSet<NetId>,
}

/// The level of the net that `reader` reads, with each rail at the voltage `volts` gives it
pub(super) fn dc_level(
    cx: &Ctx,
    net: NetId,
    reader: PinId,
    volts: &dyn Fn(NetId) -> Option<f64>,
) -> Option<DcLevel> {
    if cx.power().is_power_net(net) {
        return Some(DcLevel {
            volts: volts(net)?,
            ohms: 0.0,
            rails: BTreeSet::from([net]),
        });
    }
    let network = Network::around(cx, net)?;
    let rails = network.pull_up_rails(cx);
    if rails.is_empty()
        || !is_settled(cx, &network.nets)
        || source(cx, &network.nets, &[reader], net) != Source::Resistors
    {
        return None;
    }
    let (volts, ohms) = network.level_with(cx, None, net, volts)?;
    Some(DcLevel { volts, ohms, rails })
}

/// Whether nothing but resistors, capacitors and ICs is on the nets
fn is_settled(cx: &Ctx, nets: &[NetId]) -> bool {
    let b = cx.board();
    let passes = |edge: &Edge| {
        matches!(
            edge.element,
            Element::Resistor(_)
                | Element::Capacitor(_)
                | Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse
        )
    };
    nets.iter()
        .flat_map(|net| cx.conduction().edges_at(*net))
        .all(passes)
        && nets
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .map(|pin| b.pin(pin).part)
            .filter(|part| cx.fitted(*part))
            .all(|part| {
                let class = cx.classes().get(part);
                class.is_ic()
                    || class.is_resistor()
                    || class.is_capacitor()
                    || class.is_dc_tie()
                    || class.is_fuse()
                    || matches!(class, PartClass::Inductor | PartClass::TestPoint)
            })
}

/// The positive and the negative supply net of an op-amp that has one of each
pub(super) fn supplies(cx: &Ctx, part: PartId) -> Option<(NetId, NetId)> {
    let (positive, negative) = amp_supplies(cx.board(), part);
    match (positive.as_slice(), negative.as_slice()) {
        ([p], [n]) if p != n => Some((*p, *n)),
        _ => None,
    }
}

/// Whether a channel's output goes anywhere but back to its own inputs: an unused channel wired as a follower does not
pub(super) fn is_used(cx: &Ctx, unit: &AmpUnit) -> bool {
    let b = cx.board();
    let Some(out) = connected(cx, unit.out) else {
        return false;
    };
    let own_pins = [unit.inp, unit.inn, unit.out];
    // A load to the ground that an input is on as well is a load
    let own_nets: Vec<NetId> = own_pins
        .iter()
        .flatten()
        .filter_map(|pin| b.pin(*pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .collect();
    net_pins(b, out).any(|pin| {
        let part = b.pin(pin).part;
        if part == unit.part {
            return !own_pins.contains(&Some(pin));
        }
        cx.fitted(part)
            && b.part(part)
                .pins
                .iter()
                .filter_map(|q| b.pin(*q).net)
                .any(|net| !own_nets.contains(&net))
    })
}

/// A figure of a part that is a limit (`max`), with its document
pub(super) fn figure_max<'e>(entry: &'e PartEntry, key: &str) -> Option<(f64, &'e str)> {
    let figure = entry.data.figures.get(key)?;
    Some((figure.max?, figure.doc.as_str()))
}

/// Names `rails` as related nets, each with its voltage as a fact
pub(super) fn with_rails<'c, 'a>(
    cx: &Ctx,
    f: FindingBuilder<'c, 'a>,
    rails: &BTreeSet<NetId>,
) -> FindingBuilder<'c, 'a> {
    let b = cx.board();
    let mut f = f.related_nets(rails.iter().copied());
    for net in rails {
        let (Some((low, high)), Some(fact)) = (rail_range(cx, *net), cx.power_tree().voltage(*net))
        else {
            continue;
        };
        let volts = |v: f64| format_si(v, Unit::Volt);
        let text = if high > low {
            format!("{} to {}", volts(low), volts(high))
        } else {
            volts(high)
        };
        f = f.fact(
            format!("voltage of {}", b.net(*net).name),
            text,
            fact.source.clone(),
        );
    }
    f
}

/// The source of a figure of the part database
pub(super) fn datasheet(doc: &str) -> Provenance {
    Provenance::Datasheet {
        doc: doc.to_owned(),
    }
}
