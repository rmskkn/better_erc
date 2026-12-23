//! `LEAK-6` Pull-up on a line held low in sleep

use crate::io::{drives, net_pulls};
use crate::meta::*;
use crate::project_file::nets::{SleepLevel, toml_key};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pull::Pull;
use erc_analysis::supply::part_rails;
use erc_analysis::value::format_si;
use erc_model::system::primary_name;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Leak6;

static META: CheckMeta = CheckMeta {
    id: "LEAK-6",
    category: "LEAK",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Project("nets.sleep"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_current",
        default: 50e-6,
        unit: "A",
        doc: "the current one pull resistor may carry while the product sleeps",
        choices: &[],
    }],
};

/// A net with its voltage, and what that is from
struct Rail {
    net: NetId,
    volts: f64,
    source: Provenance,
}

fn rail(cx: &Ctx, net: NetId) -> Option<Rail> {
    cx.power_tree().voltage(net).map(|fact| Rail {
        net,
        volts: fact.value.0.nominal,
        source: fact.source.clone(),
    })
}

/// The rail whose voltage a line held high has: that of the parts that can drive it, when all have the same one
fn high_level(cx: &Ctx, net: NetId) -> Option<Rail> {
    let b = cx.board();
    let drivers: BTreeSet<PartId> = net_pins(b, net)
        .filter(|p| drives(cx, *p))
        .map(|p| b.pin(p).part)
        .collect();
    let mut rails = drivers
        .iter()
        .flat_map(|p| part_rails(cx.view(), cx.power(), *p))
        .filter_map(|n| rail(cx, n));
    let first = rails.next()?;
    rails.all(|r| r.volts == first.volts).then_some(first)
}

/// The finding for one pull, `None` when it draws little or a value is not known
fn judge(cx: &Ctx, net: NetId, sleep: SleepLevel, pull: &Pull) -> Option<Finding> {
    let b = cx.board();
    let ohms = pull
        .ohms(cx.classes(), cx.values())
        .filter(|ohms| *ohms > 0.0)?;
    let from = match sleep {
        SleepLevel::Low => rail(cx, pull.to),
        SleepLevel::High => high_level(cx, net),
    }?;
    let amperes = from.volts / ohms;
    if amperes <= cx.param(&META, "max_current") {
        return None;
    }
    let (kind, other_way) = match sleep {
        SleepLevel::Low => ("pull-up", "down"),
        SleepLevel::High => ("pull-down", "up"),
    };
    let name = &b.net(net).name;
    let level = sleep.name();
    Some(
        cx.finding(&META)
            .net(net)
            .part(pull.part)
            .related_parts(pull.via)
            .related_nets([from.net, pull.to])
            .message(format!(
                "{name} is held {level} in sleep, and the {kind} {} ({}) carries {} all that time",
                designators(cx, pull.parts()),
                format_si(ohms, Unit::Ohm),
                format_si(amperes, Unit::Ampere),
            ))
            .fact(
                format!("level of {name} in sleep"),
                level,
                Provenance::ProjectFile {
                    file: cx.config().file.clone().unwrap_or_default(),
                    key: format!("nets.{}.sleep", toml_key(primary_name(name))),
                },
            )
            .fact(
                format!("{} voltage", b.net(from.net).name),
                format_si(from.volts, Unit::Volt),
                from.source,
            )
            .fact(
                "max_current",
                format_si(cx.param(&META, "max_current"), Unit::Ampere),
                cx.param_source(&META, "max_current"),
            )
            .input("resistance", ohms)
            .fix(format!(
                "a higher resistance, a pull {other_way} instead, or firmware that leaves the line at the level of its pull"
            ))
            .build(),
    )
}

impl Check for Leak6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets with a stated `sleep` level: each pull resistor to the opposite level, with the current that the
    /// voltage across it drives
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for net in (0..cx.board().nets.len()).map(NetId::from_index) {
            let Some(sleep) = cx.project_net(net).and_then(|facts| facts.sleep) else {
                continue;
            };
            if cx.power().is_power_net(net) {
                continue;
            }
            let pulls = net_pulls(cx, net);
            let against = match sleep {
                SleepLevel::Low => &pulls.up,
                SleepLevel::High => &pulls.down,
            };
            out.extend(against.iter().filter_map(|p| judge(cx, net, sleep, p)));
        }
        out
    }
}

inventory::submit!(Registered(&Leak6));

#[cfg(test)]
mod tests {
    #[test]
    fn pulls_against_the_sleep_level() {
        let found = crate::testing::fingerprints(&super::Leak6, "leak-6_pulls_in_sleep");
        assert_eq!(
            found,
            ["LEAK-6:net /EN_B|part R5", "LEAK-6:net /INT_A|part R1"],
            "{found:?}"
        );
    }
}
