//! `GND-4` Net crossing an isolation barrier

use super::designators;
use super::isolation::Isolation;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{NetId, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Gnd4;

static META: CheckMeta = CheckMeta {
    id: "GND-4",
    category: "GND",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Nets that the same parts take across a barrier
#[derive(Default)]
struct Crossing {
    nets: Vec<NetId>,
    /// The parts on the other side
    others: BTreeSet<PartId>,
}

impl Check for Gnd4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// An isolator, isolated transceiver or converter with both of its grounds on one net; and a net that ICs of two
    /// isolated grounds share, an IC's side being the ground its pins are on. Nets that the same ICs take across form
    /// one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let isolation = Isolation::of(cx);
        let mut out: Vec<Finding> = isolation
            .bridged()
            .into_iter()
            .map(|(net, parts)| {
                cx.finding(&META)
                    .net(net)
                    .parts(parts.iter().copied())
                    .message(format!(
                        "{} is the ground on both sides of {}: the net bridges the isolation barrier",
                        b.net(net).name,
                        designators(cx, parts)
                    ))
                    .fix("a ground net of its own for the isolated side (GND_ISO), on every part of that side")
                    .build()
            })
            .collect();
        // By the side with fewer parts on the net, the likely mistake, and the two domains
        let mut crossings: BTreeMap<(NetId, &BTreeSet<PartId>, NetId), Crossing> = BTreeMap::new();
        for (net, sides) in isolation.crossing() {
            let [one, two] = sides;
            let (few, many) = if two.1.len() < one.1.len() {
                (two, one)
            } else {
                (one, two)
            };
            let crossing = crossings.entry((few.0, few.1, many.0)).or_default();
            crossing.nets.push(net);
            crossing.others.extend(many.1);
        }
        out.extend(crossings.into_iter().map(|((domain, parts, other), c)| {
            let names: Vec<&str> = c.nets.iter().map(|n| b.net(*n).name.as_str()).collect();
            cx.finding(&META)
                .nets(c.nets.iter().copied())
                .parts(parts.iter().copied())
                .related_parts(c.others.iter().copied())
                .related_nets([domain, other])
                .message(format!(
                    "{} cross{} an isolation barrier: {} on {} and {} on {}",
                    and_list(&names),
                    if names.len() == 1 { "es" } else { "" },
                    designators(cx, parts.iter().copied()),
                    isolation.ground_name(cx, domain),
                    designators(cx, c.others.iter().copied()),
                    isolation.ground_name(cx, other)
                ))
                .fix("the ground and rail symbols of its own side on every part, and signals across only through an isolator")
                .build()
        }));
        out
    }
}

inventory::submit!(Registered(&Gnd4));

#[cfg(test)]
mod tests {
    #[test]
    fn nets_across_the_barrier() {
        // U3 has GND on both sides. U4 sits on GND with its supply and I2C on U1's isolated side. U2 on the board's
        // side and U5 on the isolated one are right.
        assert_eq!(
            crate::testing::fingerprints(&super::Gnd4, "gnd-4_net_across_barrier"),
            [
                "GND-4:net +5V_ISO|net /SCL_ISO|net /SDA_ISO|part U4",
                "GND-4:net GND|part U3"
            ]
        );
    }
}
