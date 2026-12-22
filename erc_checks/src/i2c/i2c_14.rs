//! `I2C-14` Push-pull auto-direction shifter on I2C

use super::lines;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::i2c::Node;
use erc_model::class::TranslatorClass;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartClass, PartId};
use std::collections::BTreeMap;

pub struct I2c14;

static META: CheckMeta = CheckMeta {
    id: "I2C-14",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &["LVL-11"],
    params: &[],
};

impl Check for I2c14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The translators on SCL or SDA whose description says they sense the direction by themselves and does not call
    /// them open-drain. One whose part data gives its lines internal pull-ups is an open-drain part all the same.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let i2c = cx.i2c();
        let mut on: BTreeMap<PartId, Vec<usize>> = BTreeMap::new();
        for (i, bus) in i2c.buses.iter().enumerate() {
            for node in &bus.nodes {
                let (Node::Translator { part, .. } | Node::Device(part)) = *node else {
                    continue;
                };
                let class = cx.classes().get(part);
                let push_pull = PartClass::Translator {
                    class: Some(TranslatorClass::AutoDirection),
                };
                if class == push_pull && !pulls_up(cx, part, &lines(bus)) {
                    on.entry(part).or_default().push(i);
                }
            }
        }
        on.into_iter()
            .map(|(part, buses)| {
                let names: Vec<&str> = buses.iter().map(|i| i2c.buses[*i].name.as_str()).collect();
                cx.finding(&META)
                    .part(part)
                    .nets(buses.iter().flat_map(|i| lines(&i2c.buses[*i])))
                    .message(format!(
                        "{} ({}) on I2C bus {} is a push-pull translator that senses the direction: open-drain lines with pull-ups defeat it",
                        b.part(part).designator,
                        cx.view().value_text(part).unwrap_or_default(),
                        and_list(&names)
                    ))
                    .fact(
                        "translator type",
                        cx.classes().get(part),
                        cx.classes().fact(part).source.clone(),
                    )
                    .fix("an open-drain translator: a pass-FET part made for I2C, or a MOSFET per line")
                    .build()
            })
            .collect()
    }
}

/// Whether the part pulls one of its pins on `lines` up itself
fn pulls_up(cx: &Ctx, part: PartId, lines: &[NetId]) -> bool {
    let b = cx.board();
    b.part(part).pins.iter().any(|pin| {
        let on_line = b.pin(*pin).net.is_some_and(|n| lines.contains(&n));
        let pull = cx.pins().get(*pin).and_then(|p| p.pull.as_ref());
        on_line && pull.is_some_and(|p| p.value.side == PullSide::Up)
    })
}

inventory::submit!(Registered(&I2c14));

#[cfg(test)]
mod tests {
    #[test]
    fn push_pull_translators() {
        // U2 (auto-direction, push-pull) between two buses. Right: U4 (open-drain and push-pull), U6 (a pass-FET
        // part), U8 (the push-pull part on SPI)
        let found = crate::testing::fingerprints(&super::I2c14, "i2c-14_push_pull_translator");
        assert_eq!(
            found,
            ["I2C-14:net /SCL_1V8|net /SCL_3V3|net /SDA_1V8|net /SDA_3V3|part U2"],
            "{found:?}"
        );
    }
}
