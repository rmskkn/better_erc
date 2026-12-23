//! `PAS-26` Wirewound resistor where its inductance matters

use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_analysis::passive_tech::{PassiveKind, Stated};
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{Fact, PartId, Provenance};
use std::collections::BTreeSet;

pub struct Pas26;

static META: CheckMeta = CheckMeta {
    id: "PAS-26",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pas26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each resistor of which an order code is wirewound, and not wound without inductance, in a place with fast edges: at
    /// a gate or base, in a snubber or a rail's damping, at the ends of a line, and as the shunt that a switching
    /// converter reads
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.passive_tech()
            .iter()
            .filter(|(_, p)| p.kind == PassiveKind::Resistor)
            .filter_map(|(part, p)| {
                let coils = p.each(PassiveParam::NonInductive);
                let wound = p
                    .each(PassiveParam::Technology)
                    .into_iter()
                    .zip(coils)
                    .find_map(|(made_of, plain)| {
                        let made_of = made_of?;
                        let wound = made_of.technology() == Some(Technology::Wirewound);
                        let plain = plain.and_then(|s| s.value().flag()) == Some(true);
                        (wound && !plain).then_some(made_of)
                    })?;
                let (fact, harm) = cx
                    .passive_roles()
                    .get(part)
                    .iter()
                    .find_map(|f| Some((f, harm(cx, f)?)))?;
                Some(finding(cx, part, wound, fact, harm))
            })
            .collect()
    }
}

/// What the inductance does in a role; `None` for a role where it does nothing
fn harm(cx: &Ctx, fact: &Fact<Assignment>) -> Option<&'static str> {
    match fact.value.role {
        PassiveRole::GateResistor => Some("rings with the gate's capacitance and slows the edges"),
        PassiveRole::Snubber => Some("rings with the capacitor instead of damping the node"),
        PassiveRole::Damping => Some("keeps the damping off the rail at high frequencies"),
        PassiveRole::SeriesTermination | PassiveRole::BusTermination => {
            Some("raises its impedance where the line needs it flat")
        }
        PassiveRole::Shunt => {
            let switched = fact.value.serves.iter().any(|pin| {
                let part = cx.board().pin(*pin).part;
                cx.classes().get(part).is_regulator()
            });
            switched.then_some("adds a spike to the converter's current signal at every edge")
        }
        _ => None,
    }
}

fn finding(cx: &Ctx, part: PartId, wound: &Stated, fact: &Fact<Assignment>, harm: &str) -> Finding {
    let b = cx.board();
    let served: BTreeSet<PartId> = fact.value.serves.iter().map(|p| b.pin(*p).part).collect();
    let of = if served.is_empty() {
        String::new()
    } else {
        format!(" of {}", designators(cx, served.iter().copied()))
    };
    let code = wound
        .mpn
        .as_ref()
        .and_then(|field| cx.view().field(part, field))
        .map(|mpn| format!(" ({mpn})"))
        .unwrap_or_default();
    let role = fact.value.role.name();
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_parts(served.iter().copied())
        .message(format!(
            "{} is a wirewound resistor{code} and the {role}{of}: its winding is an inductance that {harm}",
            b.part(part).designator
        ))
        .fact("technology", "wirewound", wound.fact.source.clone())
        .input("technology", "wirewound")
        .input("role", role);
    if let Provenance::Assumed { .. } = &fact.source {
        f = f.fact("role", role, fact.source.clone());
    }
    f.fix("a metal film or thick film resistor made for pulses, or a non-inductive (Ayrton-Perry) winding")
        .build()
}

inventory::submit!(Registered(&Pas26));

#[cfg(test)]
mod tests {
    #[test]
    fn a_coil_at_fast_edges() {
        // R1 in series with a gate, R2 in a snubber at a switching node. Right: R3 at a gate with a non-inductive
        // winding, R4 at a gate in metal film, R5 a wirewound load on a rail
        let found = crate::testing::fingerprints(&super::Pas26, "pas-26_wirewound");
        assert_eq!(found, ["PAS-26:part R1", "PAS-26:part R2"], "{found:?}");
    }
}
