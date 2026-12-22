//! What a USB connector's VBUS and CC lines meet: the nets joined to VBUS with no diode or switch, the regulators,
//! load switches and power inputs on them, and the pull resistors on CC. Shared by `USB-6`, `USB-8` and `BKF-11`.

use super::{cc_path, connected, pin, two_way};
use crate::Ctx;
use erc_analysis::connector::{TypeCPin, is_plug};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::pull::pulls;
use erc_model::class::ConnectorKind;
use erc_model::{EcadPinType, NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

/// The nets joined to `from` for DC with nothing on the way that could block it: through ferrites, inductors, fuses,
/// net ties and resistors up to [`MAX_FEED_OHMS`], and through jumpers when `jumpers` (one may be left open)
pub(crate) fn joined(
    cx: &Ctx,
    from: impl IntoIterator<Item = NetId>,
    jumpers: bool,
) -> BTreeSet<NetId> {
    let pass = |l: &Link| match l.kind {
        LinkKind::Ferrite
        | LinkKind::Inductor
        | LinkKind::Fuse
        | LinkKind::NetTie
        | LinkKind::Internal => true,
        LinkKind::Resistor => l.ohms.is_some_and(|o| o <= MAX_FEED_OHMS),
        LinkKind::Jumper => jumpers,
        LinkKind::Diode | LinkKind::Switch | LinkKind::Transistor => false,
    };
    cx.feeds().region(from, &pass).into_keys().collect()
}

/// Whether a part takes its supply from one of `nets`: a power-input pin, or one named `VIN` or `IN`, on it
fn takes_from(cx: &Ctx, part: PartId, nets: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    b.part(part).pins.iter().map(|p| b.pin(*p)).any(|p| {
        p.net.is_some_and(|n| nets.contains(&n))
            && (p.etype.get() == Some(&EcadPinType::PowerIn)
                || matches!(p.name.to_uppercase().as_str(), "VIN" | "IN"))
    })
}

/// The regulators whose output is on one of `nets` ([`joined`] ones), also through a converter's own rectifier
/// diode. One that takes its supply from the same nets (a boost fed through its inductor) does not drive them.
pub(crate) fn regulators(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    let feeds = cx.feeds();
    let mut from = nets.clone();
    for l in &feeds.links {
        if l.kind == LinkKind::Diode && l.forward.is_some_and(|k| nets.contains(&k)) {
            let anode = if l.forward == Some(l.a) { l.b } else { l.a };
            if cx.power().switching_nodes.contains(&anode) {
                from.insert(anode);
            }
        }
    }
    from.iter()
        .flat_map(|n| feeds.sources_on(*n))
        .filter(|s| s.kind == SourceKind::Regulator)
        .map(|s| s.part)
        .filter(|p| !takes_from(cx, *p, nets))
        .collect()
}

/// The load switches with their output on one of `nets`; one that conducts both ways is left out
pub(crate) fn load_switches(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    nets.iter()
        .flat_map(|n| cx.feeds().sources_on(*n))
        .filter(|s| s.kind == SourceKind::LoadSwitch)
        .map(|s| s.part)
        .filter(|p| !two_way(cx.board(), *p))
        .collect()
}

/// The barrel jacks and batteries on one of `nets`
pub(crate) fn power_inputs(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    nets.iter()
        .flat_map(|n| cx.feeds().sources_on(*n))
        .map(|s| s.part)
        .filter(|p| {
            matches!(
                cx.classes().get(*p),
                PartClass::Battery
                    | PartClass::Connector {
                        kind: Some(ConnectorKind::Barrel)
                    }
            )
        })
        .collect()
}

/// The pull resistors on a Type-C connector's CC lines, each with its resistance (series part included)
#[derive(Clone, Debug, Default)]
pub(crate) struct CcPulls {
    /// To a rail, always or while something switches it on
    pub up: BTreeMap<PartId, Option<f64>>,
    /// To a ground
    pub down: BTreeMap<PartId, Option<f64>>,
}

/// The pull resistors on the CC lines of Type-C connector `connector`: both CC contacts of a receptacle, the one of a
/// plug (its B5 is VCONN)
pub(crate) fn cc_pulls(cx: &Ctx, connector: PartId) -> CcPulls {
    let roles: &[TypeCPin] = if is_plug(cx.board(), connector) {
        &[TypeCPin::Cc1]
    } else {
        &[TypeCPin::Cc1, TypeCPin::Cc2]
    };
    let nets: BTreeSet<NetId> = roles
        .iter()
        .filter_map(|r| pin(cx, connector, *r))
        .filter_map(|p| connected(cx, p))
        .flat_map(|n| cc_path(cx, n))
        .collect();
    let mut out = CcPulls::default();
    for net in nets {
        let on = pulls(
            cx.view(),
            cx.classes(),
            cx.values(),
            cx.power(),
            cx.feeds(),
            net,
        );
        for p in on.up.iter().chain(&on.switched) {
            out.up
                .entry(p.part)
                .or_insert_with(|| p.ohms(cx.classes(), cx.values()));
        }
        for p in &on.down {
            out.down
                .entry(p.part)
                .or_insert_with(|| p.ohms(cx.classes(), cx.values()));
        }
    }
    out
}
