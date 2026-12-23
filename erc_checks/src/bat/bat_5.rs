//! `BAT-5` Battery connector polarity vs the common convention

use crate::leak::battery::battery_rails;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{NetId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Bat5;

static META: CheckMeta = CheckMeta {
    id: "BAT-5",
    category: "BAT",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Rails,
        Need::Project("connectors.positive_pin"),
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Bat5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted connector with a stated `positive_pin`: that pin on a ground, or off the battery rails while
    /// another pin of the connector is on one
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let positive: BTreeSet<NetId> = battery_rails(cx).into_keys().collect();
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let who = &b.part(part).designator;
            let facts = cx.config().connectors.get(who);
            let Some(number) = facts.and_then(|c| c.positive_pin.as_deref()) else {
                continue;
            };
            let pins = &b.part(part).pins;
            let Some(stated) = pins.iter().copied().find(|p| b.pin(*p).number == number) else {
                cx.note(format!(
                    "BAT-5: {who} has no pin {number}, which connectors.{who}.positive_pin names"
                ));
                continue;
            };
            let Some(net) = b.pin(stated).net else {
                continue;
            };
            let grounded = cx.power().is_ground(net);
            let others: Vec<PinId> = pins
                .iter()
                .copied()
                .filter(|p| {
                    b.pin(*p)
                        .net
                        .is_some_and(|n| n != net && positive.contains(&n))
                })
                .collect();
            if positive.contains(&net) || (!grounded && others.is_empty()) {
                continue;
            }
            let board_has: Vec<String> = others
                .iter()
                .filter_map(|p| Some((p, b.pin(*p).net?)))
                .map(|(p, n)| format!("pin {} on {}", b.pin(*p).number, b.net(n).name))
                .collect();
            let instead = if board_has.is_empty() {
                String::new()
            } else {
                format!(" and {}", and_list(&board_has))
            };
            out.push(
                cx.finding(&META)
                    .pin(stated)
                    .related_nets(
                        [net]
                            .into_iter()
                            .chain(others.iter().filter_map(|p| b.pin(*p).net)),
                    )
                    .related_pins(others)
                    .message(format!(
                        "the packs for {who} have their positive pole on pin {number}, and the board has that pin on {}{instead}: a pack is connected in reverse",
                        b.net(net).name
                    ))
                    .fact(
                        "positive pin of the pack",
                        number,
                        Provenance::ProjectFile {
                            file: cx.config().file.clone().unwrap_or_default(),
                            key: format!("connectors.{}.positive_pin", toml_key(who)),
                        },
                    )
                    .fix("swap the pins of the connector, or state the pin of the packs that ship with the product; print the polarity beside the connector")
                    .candidate()
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Bat5));

#[cfg(test)]
mod tests {
    #[test]
    fn packs_with_the_other_polarity() {
        let found = crate::testing::fingerprints(&super::Bat5, "bat-5_battery_polarity");
        assert_eq!(found, ["BAT-5:pin J1.1", "BAT-5:pin J3.2"], "{found:?}");
    }
}
