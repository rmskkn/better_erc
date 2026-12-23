//! `PIN-11` Fuse or polyfuse rated above the contacts of the connector it protects

use super::pin_7::{Rated, rated};
use crate::component::{SAME_REL, fitted_sorted};
use crate::conn::conn_12_rating::connector_fact;
use crate::conn::contacts;
use crate::losses::{about, datasheet};
use crate::meta::*;
use crate::rate::rate_11_supply::part_number;
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::value::format_si;
use erc_model::class::FuseKind;
use erc_model::{NetId, PartClass, PartId, Unit};
use std::collections::BTreeSet;

pub struct Pin11;

static META: CheckMeta = CheckMeta {
    id: "PIN-11",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Project("connectors.contact_current"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "shunt_ohms",
        default: 0.1,
        unit: "Ω",
        doc: "a resistor of up to this between fuse and connector does not limit an overload",
        choices: &[],
    }],
};

impl Check for Pin11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted fuse with a connector in the same path whose contact rating the project states: the current the
    /// fuse carries for good against what the connector's contacts on that path carry together
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        fitted_sorted(cx)
            .into_iter()
            .filter(|p| cx.classes().get(*p).is_fuse())
            .flat_map(|p| overrated(cx, p))
            .collect()
    }
}

/// The current a fuse carries for good: the hold current of a resettable one, the rated current of another
fn carries(cx: &Ctx, fuse: PartId) -> Option<Rated> {
    let resettable = PartClass::Fuse {
        kind: Some(FuseKind::Resettable),
    };
    if cx.classes().get(fuse) != resettable {
        return rated(cx, fuse);
    }
    let figure = cx.part_data().get(fuse)?.data.figures.get("hold_current")?;
    Some(Rated {
        amperes: figure.max?,
        name: format!("{} hold current", part_number(cx, fuse)),
        source: datasheet(figure),
    })
}

/// The nets on one side of a fuse that all its current can get to: behind nothing that limits or shares it
fn side(cx: &Ctx, fuse: PartId, net: NetId) -> BTreeSet<NetId> {
    let shunt = cx.param(&META, "shunt_ohms");
    let nodes = &cx.power().switching_nodes;
    let passes = |l: &Link| {
        l.part != fuse
            && !nodes.contains(&l.a)
            && !nodes.contains(&l.b)
            && match l.kind {
                LinkKind::Ferrite
                | LinkKind::Inductor
                | LinkKind::Jumper
                | LinkKind::NetTie
                | LinkKind::Internal
                | LinkKind::Switch => true,
                LinkKind::Resistor => l.ohms.is_some_and(|ohms| ohms <= shunt),
                LinkKind::Fuse | LinkKind::Diode | LinkKind::Transistor => false,
            }
    };
    cx.feeds().region([net], &passes).into_keys().collect()
}

/// Whether the board makes the supply of these nets itself, or a battery does
fn made(cx: &Ctx, nets: &BTreeSet<NetId>) -> bool {
    nets.iter().any(|net| {
        cx.power_tree().made_by(*net).is_some()
            || cx
                .feeds()
                .sources_on(*net)
                .iter()
                .any(|s| s.kind != SourceKind::Connector)
    })
}

/// The connectors on these nets, each with its contacts there
fn connectors(cx: &Ctx, nets: &BTreeSet<NetId>) -> Vec<(PartId, Vec<NetId>)> {
    fitted_sorted(cx)
        .into_iter()
        .filter(|p| cx.classes().get(*p).is_connector())
        .filter_map(|p| {
            let on: Vec<NetId> = contacts(cx, p)
                .into_iter()
                .map(|(_, net)| net)
                .filter(|net| nets.contains(net))
                .collect();
            (!on.is_empty()).then_some((p, on))
        })
        .collect()
}

fn overrated(cx: &Ctx, fuse: PartId) -> Vec<Finding> {
    let mut links = cx.feeds().links.iter().filter(|l| l.part == fuse);
    let (Some(link), None) = (links.next(), links.next()) else {
        return Vec::new();
    };
    let sides = [side(cx, fuse, link.a), side(cx, fuse, link.b)];
    // A path around the fuse
    if sides[0].contains(&link.b) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (own, other) in [(&sides[0], &sides[1]), (&sides[1], &sides[0])] {
        if made(cx, own) {
            continue;
        }
        let found = connectors(cx, own);
        // Between connectors alone, several on one side may share the current
        if found.len() > 1 && !made(cx, other) {
            continue;
        }
        let ends = (link.a, link.b);
        out.extend(
            found
                .into_iter()
                .filter_map(|(connector, on)| judge(cx, fuse, ends, connector, &on)),
        );
    }
    out
}

fn judge(
    cx: &Ctx,
    fuse: PartId,
    ends: (NetId, NetId),
    connector: PartId,
    on: &[NetId],
) -> Option<Finding> {
    let b = cx.board();
    let reference = &b.part(connector).designator;
    let each = cx.config().connectors.get(reference)?.contact_current?;
    let contacts = on.len();
    let together = each * contacts as f64;
    let fused = carries(cx, fuse)?;
    if fused.amperes <= together * (1.0 + SAME_REL) {
        return None;
    }
    let name = &b.part(fuse).designator;
    let limit = format_si(fused.amperes, Unit::Ampere);
    let through = if contacts == 1 {
        format!(
            "the one contact of {reference} in its path is rated for {}",
            format_si(each, Unit::Ampere)
        )
    } else {
        format!(
            "the {contacts} contacts of {reference} in its path are rated for {} together",
            about(together, Unit::Ampere)
        )
    };
    Some(
        cx.finding(&META)
            .parts([fuse, connector])
            .related_nets([ends.0, ends.1])
            .related_nets(on.iter().copied())
            .message(format!(
                "{name} between {} and {} carries {limit} for good, and {through}: an overload heats the contacts and the fuse does not open",
                b.net(ends.0).name,
                b.net(ends.1).name,
            ))
            .fact(fused.name.as_str(), &limit, fused.source)
            .fact(
                format!("{reference} contact rating"),
                format_si(each, Unit::Ampere),
                connector_fact(cx, connector, "contact_current"),
            )
            .input(fused.name.as_str(), fused.amperes)
            .input(format!("{reference}.contact_current"), each)
            .input(format!("{reference} contacts"), contacts)
            .fix("a fuse rated at or below what the contacts carry, or more contacts in parallel or a connector with a higher rating")
            .build(),
    )
}

inventory::submit!(Registered(&Pin11));

#[cfg(test)]
mod tests {
    use super::Pin11;

    #[test]
    fn fuses_above_the_contacts() {
        // F1 a 3 A fuse in front of a 1 A contact; F2 a polyfuse that holds 1.1 A in front of a 0.5 A contact; F5 a 5 A
        // fuse behind the input J1 with a 3 A contact. Right or not judged: F3 (1 A in front of 1 A), F4 (3 A in front
        // of two 2 A contacts), F6 (no contact rating), F7 (a second fuse of 1 A in front of the connector)
        let found = crate::testing::fingerprints(&Pin11, "pin-11_fuse_above_contacts");
        assert_eq!(
            found,
            [
                "PIN-11:part F1|part J2",
                "PIN-11:part F2|part J3",
                "PIN-11:part F5|part J1",
            ],
            "{found:?}"
        );
    }
}
