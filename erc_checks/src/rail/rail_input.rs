//! The lowest voltage a regulator's input falls to, for `RAIL-9` and `RAIL-25`: the low end of the rail it is on, or
//! of a rail that feeds it through a diode, less the diode's drop.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::meta::{CheckMeta, Param};
use crate::usb::usb_vbus_ports::usb_kind;
use erc_analysis::RailKind;
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::net_parts;
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

/// What the VBUS of a USB port falls to, by its connector
pub(super) const USB_PARAMS: &[Param] = &[USB_VBUS_MIN, USB_C_VBUS_MIN];

const USB_VBUS_MIN: Param = Param {
    name: "usb_vbus_min",
    default: 4.40,
    unit: "V",
    doc: "the lowest VBUS of a USB port with a Type-A, Type-B, Mini or Micro connector, or one of unknown kind, for a VBUS net the project file gives no voltage",
    choices: &[],
};

const USB_C_VBUS_MIN: Param = Param {
    name: "usb_c_vbus_min",
    default: 4.75,
    unit: "V",
    doc: "the lowest VBUS of a USB Type-C port, for a VBUS net the project file gives no voltage",
    choices: &[],
};

/// The diode between a rail and the input
struct DiodeDrop {
    part: PartId,
    volts: f64,
    source: Provenance,
}

/// What is stated of a rail's low end
struct Stated {
    volts: f64,
    /// Whether the rail is also higher than that
    moves: bool,
    source: Provenance,
}

/// The low end of an input
pub(super) struct LowEnd {
    /// At the input, volts
    pub volts: f64,
    /// The rail it comes from: the input itself, or the one in front of a diode
    rail: NetId,
    stated: Stated,
    diode: Option<DiodeDrop>,
}

/// The low end of `input`. An input without a voltage of its own takes that of the lowest rail in front of its
/// diodes, as each of them may be the only one with power. `None` when nothing states a voltage, when a diode has no
/// forward voltage in the part data, and when something besides diodes feeds the input.
pub(super) fn low_end(cx: &Ctx, meta: &CheckMeta, input: NetId) -> Option<LowEnd> {
    if let Some(stated) = stated(cx, meta, input) {
        return Some(LowEnd {
            volts: stated.volts,
            rail: input,
            stated,
            diode: None,
        });
    }
    let feeds = cx.feeds();
    let by_diodes = feeds.sources_on(input).is_empty()
        && feeds
            .links_at(input)
            .all(|l| !matches!(l.kind, LinkKind::Transistor | LinkKind::Switch));
    if !by_diodes {
        return None;
    }
    feeds
        .links_at(input)
        .filter(|l| l.kind == LinkKind::Diode && l.forward == Some(input))
        .filter_map(|l| behind_diode(cx, meta, input, l))
        .min_by(|a, b| a.volts.total_cmp(&b.volts))
}

/// The low end behind a diode that conducts into `input`
fn behind_diode(cx: &Ctx, meta: &CheckMeta, input: NetId, link: &Link) -> Option<LowEnd> {
    let rail = if link.a == input { link.b } else { link.a };
    let stated = stated(cx, meta, rail)?;
    let entry = cx.part_data().get(link.part)?;
    let figure = entry.data.figures.get("forward_voltage")?;
    let drop = figure.typ.or(figure.min).or(figure.max)?;
    let rule = format!("forward voltage at the current of {}", figure.doc);
    Some(LowEnd {
        volts: stated.volts - drop,
        rail,
        stated,
        diode: Some(DiodeDrop {
            part: link.part,
            volts: drop,
            source: Provenance::Assumed { rule },
        }),
    })
}

/// The lowest voltage of a positive rail with its source: what the project file, the regulator that makes it or its
/// name says, else the least a USB port gives on a net named VBUS
fn stated(cx: &Ctx, meta: &CheckMeta, net: NetId) -> Option<Stated> {
    if let Some(fact) = cx.power_tree().voltage(net) {
        let span = fact.value.0;
        return (span.min > 0.0).then(|| Stated {
            volts: span.min,
            moves: span.min < span.nominal,
            source: fact.source.clone(),
        });
    }
    let rail = cx.power().rails.get(&net)?;
    if rail.kind != RailKind::Usb {
        return None;
    }
    let least = if from_type_c(cx, net) {
        &USB_C_VBUS_MIN
    } else {
        &USB_VBUS_MIN
    };
    let source = match cx.param_source(meta, least.name) {
        set @ Provenance::ProjectFile { .. } => set,
        _ => Provenance::Assumed {
            rule: format!("{}.{}", meta.id, least.name),
        },
    };
    Some(Stated {
        volts: cx.param(meta, least.name),
        moves: true,
        source,
    })
}

/// Whether Type-C connectors, and no others, bring in a VBUS net: on it, or in front of its fuses, ferrites, switches
/// and load switches. No connector there says nothing of the port, so it counts as an older one.
fn from_type_c(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let pass = |link: &Link| !matches!(link.kind, LinkKind::Diode | LinkKind::Resistor);
    let mut nets = BTreeSet::from([net]);
    loop {
        let joined: BTreeSet<NetId> = cx.feeds().region(nets.clone(), &pass).into_keys().collect();
        let in_front = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::LoadSwitch)
            .filter(|c| c.output.is_some_and(|o| joined.contains(&o)))
            .filter_map(|c| c.power_input);
        let grown: BTreeSet<NetId> = joined.iter().copied().chain(in_front).collect();
        if grown == nets {
            break;
        }
        nets = grown;
    }
    let nets: Vec<NetId> = nets.into_iter().collect();
    let mut connectors = net_parts(b, &nets)
        .into_iter()
        .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_connector())
        .peekable();
    connectors.peek().is_some() && connectors.all(|p| usb_kind(cx, p) == Some(ConnectorKind::UsbC))
}

impl LowEnd {
    /// `+3V5 at 3.5 V`, `VBAT, which goes down to 3 V`, or `VBUS through D1, which leaves 4.28 V`
    pub(super) fn describe(&self, cx: &Ctx) -> String {
        let b = cx.board();
        let rail = &b.net(self.rail).name;
        let volts = format_si(self.volts, Unit::Volt);
        match &self.diode {
            Some(d) => format!(
                "{rail} through {}, which leaves {volts}",
                b.part(d.part).designator
            ),
            None if self.stated.moves => format!("{rail}, which goes down to {volts}"),
            None => format!("{rail} at {volts}"),
        }
    }

    /// Adds what the low end rests on to a finding: its facts and its part of the verdict's inputs
    pub(super) fn state<'c, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        let b = cx.board();
        let f = f
            .related_nets([self.rail])
            .fact(
                format!("{} lowest voltage", b.net(self.rail).name),
                format_si(self.stated.volts, Unit::Volt),
                self.stated.source.clone(),
            )
            .input("input.min", self.volts);
        match &self.diode {
            Some(d) => f.related_parts([d.part]).fact(
                format!("{} drop", b.part(d.part).designator),
                format_si(d.volts, Unit::Volt),
                d.source.clone(),
            ),
            None => f,
        }
    }
}
