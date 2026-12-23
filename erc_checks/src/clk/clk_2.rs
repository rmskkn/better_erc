//! `CLK-2` HS crystal capacitors should be high frequency rated

use crate::meta::*;
use crate::pas::pasdiel::{Body, Unfit, finding, listed, unfit_as};
use crate::{Ctx, Finding};
use erc_analysis::passive_role::PassiveRole;
use erc_model::PartId;
use std::collections::BTreeMap;

pub struct Clk2;

static META: CheckMeta = CheckMeta {
    id: "CLK-2",
    category: "CLK",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "tolerance",
            default: 5.0,
            unit: "%",
            doc: "the widest tolerance of a crystal's load capacitors",
            choices: &[],
        },
        Param {
            name: "tolerance_farads",
            default: 0.5e-12,
            unit: "F",
            doc: "a tolerance up to this is accepted whatever its share of a small capacitor",
            choices: &[],
        },
    ],
};

impl Check for Clk2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The load capacitors of each crystal that are class 2 or 3 ceramics, or of a wide tolerance, in at least one of
    /// their order codes
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut crystals: BTreeMap<PartId, Vec<Unfit>> = BTreeMap::new();
        for (part, fact) in cx.passive_roles().with_role(PassiveRole::CrystalLoad) {
            let Some(crystal) = fact.value.part else {
                continue;
            };
            let loose = |b: &Body| is_loose(cx, b);
            if let Some(unfit) = unfit_as(cx, part, |b| b.is_ferroelectric() || loose(b), describe)
            {
                let of_it = crystals.entry(crystal).or_default();
                if of_it.iter().all(|u| u.part != unfit.part) {
                    of_it.push(unfit);
                }
            }
        }
        crystals
            .iter()
            .map(|(crystal, unfit)| report(cx, *crystal, unfit))
            .collect()
    }
}

fn describe(body: &Body) -> String {
    match body.tolerance {
        Some(pct) if !body.is_ferroelectric() => format!("±{pct:.0} %"),
        _ => body.describe(),
    }
}

/// Whether the tolerance is wide, both as a share of the value and in farads
fn is_loose(cx: &Ctx, body: &Body) -> bool {
    let (Some(pct), Some(farads)) = (body.tolerance, body.farads) else {
        return false;
    };
    // A margin for the rounding of values read from text
    let above = |value: f64, limit: f64| value > limit * 1.001;
    above(pct, cx.param(&META, "tolerance"))
        && above(farads * pct / 100.0, cx.param(&META, "tolerance_farads"))
}

fn report(cx: &Ctx, crystal: PartId, unfit: &[Unfit]) -> Finding {
    let loads = if unfit.len() == 1 { "loads" } else { "load" };
    finding(cx, &META, unfit)
        .related_parts([crystal])
        .message(format!(
            "{} {loads} the crystal {}, whose frequency follows the load capacitance",
            listed(cx, unfit),
            cx.board().part(crystal).designator,
        ))
        .fix("C0G (NP0) capacitors of ±5 % or better")
        .build()
}

inventory::submit!(Registered(&Clk2));

#[cfg(test)]
mod tests {
    #[test]
    fn load_capacitors() {
        // C1 and C2: X7R; C5: ±10 %. Right: C3 and C4 (C0G), C6 (±5 %), C7 and C8 (±10 % of 4.7 pF is under 0.5 pF)
        let found = crate::testing::fingerprints(&super::Clk2, "clk-2_load_capacitors");
        assert_eq!(
            found,
            ["CLK-2:part C1|part C2", "CLK-2:part C5"],
            "{found:?}"
        );
    }
}
