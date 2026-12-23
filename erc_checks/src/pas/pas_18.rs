//! `PAS-18` Thick film resistors with silver electrodes on a board in sulfurous air

use super::pasrobust_codes::{Lacking, board_finding, failing};
use crate::meta::*;
use crate::project_file::intent::Environment;
use crate::{Ctx, Finding};
use erc_model::PartId;
use erc_model::passive::{PassiveParam, Technology};

pub struct Pas18;

static META: CheckMeta = CheckMeta {
    id: "PAS-18",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::PassiveTech,
        Need::Project("intent.environment"),
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pas18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board whose `environment` has `sulfur`, the thick film resistors with an order code of a series known not
    /// to resist it. One finding for the board.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        if !cx.config().intent.is_in(Environment::Sulfur) {
            return Vec::new();
        }
        let mut resistors = Lacking::new();
        for part in cx.view().fitted_components() {
            let codes = failing(cx, part, PassiveParam::AntiSulfur, |v| {
                v.flag() == Some(false)
            });
            if !codes.is_empty() && is_thick_film(cx, part) {
                resistors.insert(part, codes);
            }
        }
        let Some((f, names)) = board_finding(cx, &META, &resistors) else {
            return Vec::new();
        };
        let are = if resistors.len() == 1 {
            "is a thick film resistor"
        } else {
            "are thick film resistors"
        };
        vec![
            f.message(format!(
                "{names} {are} not made for sulfur, on a board whose environment has it: the silver under the terminations turns into sulfide and the resistor goes open",
            ))
            .fix("the sulfur-resistant series of the maker, or thin film")
            .build(),
        ]
    }
}

fn is_thick_film(cx: &Ctx, part: PartId) -> bool {
    cx.passive_tech().get(part).is_some_and(|tech| {
        tech.all(PassiveParam::Technology)
            .any(|s| s.technology() == Some(Technology::ThickFilm))
    })
}

inventory::submit!(Registered(&Pas18));

#[cfg(test)]
mod tests {
    #[test]
    fn silver_in_sulfur() {
        // One finding for R1 and for R2 with its second order code. Right: R3 (sulfur-resistant), R4 (thin film), R5
        // (no order code)
        let found = crate::testing::fingerprints(&super::Pas18, "pas-18_resistors_in_sulfur");
        assert_eq!(found, ["PAS-18:part R1"], "{found:?}");
    }

    #[test]
    fn another_environment() {
        let found = crate::testing::fingerprints(&super::Pas18, "pas-20_commercial_passives");
        assert!(found.is_empty(), "{found:?}");
    }
}
