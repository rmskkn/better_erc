//! `USB-8` CC resistors against the port's role

use super::usb_vbus::{cc_pulls, joined, load_switches, regulators};
use super::{PortRole, port_role, two_way, type_c, vbus_nets};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind, is_output_name};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::class::RegulatorKind;
use erc_model::{PartClass, PartId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Usb8;

static META: CheckMeta = CheckMeta {
    id: "USB-8",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[
        Param {
            name: "rd",
            default: 5100.0,
            unit: "ohm",
            doc: "the sink termination Rd",
            choices: &[],
        },
        Param {
            name: "tolerance",
            default: 0.2,
            unit: "",
            doc: "how far a pull-down may be from `rd` and still be an Rd, as a fraction",
            choices: &[],
        },
        Param {
            name: "rp_max",
            default: 100e3,
            unit: "ohm",
            doc: "the largest pull-up taken for an Rp (56 kΩ is the largest the standard has)",
            choices: &[],
        },
    ],
};

/// A battery charger that may drive VBUS itself: its symbol says OTG or boost, or that it works both ways
fn may_boost(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    if cx.classes().get(part)
        != (PartClass::Regulator {
            kind: Some(RegulatorKind::Charger),
        })
    {
        return false;
    }
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    two_way(b, part)
        || [
            symbol.map_or("", |s| s.description.as_str()),
            symbol.map_or("", |s| s.keywords.as_str()),
            p.field("Description").unwrap_or(""),
        ]
        .iter()
        .any(|t| {
            let t = t.to_lowercase();
            t.contains("otg") || t.contains("boost")
        })
}

/// Whether something other than the port may supply its VBUS: another connector or a battery on the nets around it,
/// a converter's switching node, an output of an IC of unknown kind, or a charger that can boost
fn other_supply(cx: &Ctx, connector: PartId, role: &PortRole) -> bool {
    let b = cx.board();
    let feeds = cx.feeds();
    let pass =
        |l: &Link| l.kind != LinkKind::Resistor || l.ohms.is_some_and(|o| o <= MAX_FEED_OHMS);
    role.parts.iter().any(|p| may_boost(cx, *p))
        || feeds
            .region(vbus_nets(cx, connector), &pass)
            .into_keys()
            .any(|net| {
                cx.power().switching_nodes.contains(&net)
                    || feeds.sources_on(net).iter().any(|s| {
                        s.part != connector
                            && matches!(s.kind, SourceKind::Connector | SourceKind::Battery)
                    })
                    || net_pins(b, net).map(|p| b.pin(p)).any(|p| {
                        cx.fitted(p.part)
                            && cx.classes().get(p.part).is_ic()
                            && is_output_name(&p.name)
                    })
            })
}

/// The resistors among `pulls` whose value `accept`s; one whose value does not read is left out
fn matching(
    pulls: &BTreeMap<PartId, Option<f64>>,
    accept: impl Fn(f64) -> bool,
) -> Vec<(PartId, f64)> {
    pulls
        .iter()
        .filter_map(|(part, ohms)| ohms.filter(|v| accept(*v)).map(|v| (*part, v)))
        .collect()
}

/// A termination that contradicts the port's role
enum Wrong {
    /// Rp on a port that only sinks
    Rp(Vec<(PartId, f64)>),
    /// Rd on a port that only sources
    Rd(Vec<(PartId, f64)>),
}

/// The wrong termination of Type-C connector `connector`, with the role its power circuit shows. The role never
/// comes from the CC resistors. A port that could do both, or whose VBUS is joined to a regulator's rail
/// (`BKF-11`), gives none.
fn wrong(cx: &Ctx, connector: PartId) -> Option<(PortRole, Wrong)> {
    let pulls = cc_pulls(cx, connector);
    if pulls.up.is_empty() && pulls.down.is_empty() {
        return None;
    }
    let role = port_role(cx, connector, &BTreeSet::new());
    if role.sinks && !role.sources {
        let rp_max = cx.param(&META, "rp_max");
        let rp = matching(&pulls.up, |v| v <= rp_max);
        return (!rp.is_empty() && !other_supply(cx, connector, &role))
            .then_some((role, Wrong::Rp(rp)));
    }
    if role.sources && !role.sinks {
        let own = joined(cx, vbus_nets(cx, connector), true);
        let (rd, tol) = (cx.param(&META, "rd"), cx.param(&META, "tolerance"));
        let found = matching(&pulls.down, |v| (v - rd).abs() <= rd * tol);
        return (!found.is_empty()
            && !load_switches(cx, &own).is_empty()
            && regulators(cx, &own).is_empty())
        .then_some((role, Wrong::Rd(found)));
    }
    None
}

impl Check for Usb8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each Type-C connector whose power circuit shows one role: no pull-up on CC when VBUS only feeds the board, no
    /// Rd when a load switch only drives VBUS
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            let Some((role, wrong)) = wrong(cx, connector) else {
                continue;
            };
            let j = &b.part(connector).designator;
            let why = role.why.join("; ");
            let (resistors, message, fix, params) = match wrong {
                Wrong::Rp(r) => {
                    let names = designators(cx, r.iter().map(|(p, _)| *p));
                    let message = format!(
                        "Type-C {j} only sinks VBUS ({why}), but CC has the pull-up {names} (Rp): the port looks \
                         like a source, and a real source facing it never turns VBUS on"
                    );
                    (
                        r,
                        message,
                        "5.1 kΩ from each CC pin to GND (Rd) in place of the pull-up",
                        ["rp_max"].as_slice(),
                    )
                }
                Wrong::Rd(r) => {
                    let names = designators(cx, r.iter().map(|(p, _)| *p));
                    let message = format!(
                        "Type-C {j} only sources VBUS ({why}), but CC has the pull-down {names} (Rd): the port \
                         looks like a sink and never sees a device attach"
                    );
                    (
                        r,
                        message,
                        "a pull-up on each CC pin (Rp: 56 kΩ to 5 V for the default current) in place of Rd",
                        ["rd", "tolerance"].as_slice(),
                    )
                }
            };
            let mut f = cx
                .finding(&META)
                .part(connector)
                .parts(resistors.iter().map(|(p, _)| *p))
                .related_parts(role.parts.iter().copied())
                .related_nets(vbus_nets(cx, connector))
                .message(message)
                .fix(fix);
            for (part, ohms) in &resistors {
                if let Some(source) = &cx.values().get(*part).source {
                    f = f.fact(
                        &b.part(*part).designator,
                        format_si(*ohms, Unit::Ohm),
                        source.clone(),
                    );
                }
            }
            for name in params {
                let value = cx.param(&META, name);
                let shown = if *name == "tolerance" {
                    value.to_string()
                } else {
                    format_si(value, Unit::Ohm)
                };
                f = f.fact(*name, shown, cx.param_source(&META, name));
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Usb8));

#[cfg(test)]
mod tests {
    #[test]
    fn terminations_against_role() {
        // J1 (sink) has Rp, J2 (source behind a load switch) has Rd; J3 (sink, Rd), J4 (source, Rp), J5 (behind a
        // bidirectional switch) and J6 (its rail also comes from a barrel jack) quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Usb8, "usb-8_cc_role"),
            [
                "USB-8:part J1|part R11|part R12",
                "USB-8:part J2|part R21|part R22"
            ]
        );
    }
}
