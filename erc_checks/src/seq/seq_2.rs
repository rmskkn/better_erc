//! `SEQ-2` Feedback or bootstrap loops: EN from the device's own output

use crate::meta::*;
use crate::rail::enable_net::ControlNet;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::part_data::{PullSide, WhenOpen};
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Seq2;

static META: CheckMeta = CheckMeta {
    id: "SEQ-2",
    category: "SEQ",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_feed",
        default: MAX_FEED_OHMS,
        unit: "Ω",
        doc: "the largest series resistor through which another rail still feeds the output",
        choices: &[],
    }],
};

impl Check for Seq2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The converters whose enable is high only when their own output is up: everything that raises the pin is the
    /// output itself or a rail made from it alone
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| starts_from_zero(c.kind))
            .filter_map(|c| looped(cx, c))
            .collect()
    }
}

/// Whether the output is at 0 V until the converter runs. A boost converter's inductor and diode bring the input to
/// its output, a battery may hold a charger's, and a switching converter of unknown kind may be a boost.
fn starts_from_zero(kind: ConverterKind) -> bool {
    matches!(
        kind,
        ConverterKind::Linear
            | ConverterKind::Buck
            | ConverterKind::BuckBoost
            | ConverterKind::LoadSwitch
    )
}

fn looped(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let (output, enable) = (c.output?, c.enable?);
    let data = cx.pins().get(enable)?;
    if data.what.as_ref()?.value.runs_high() != Some(true) {
        return None;
    }
    let pull = data.pull.as_ref().map(|p| p.value.side);
    let allowed_open = data
        .when_open
        .as_ref()
        .is_some_and(|o| o.value == WhenOpen::Allowed);
    // It may start by its own pull-up
    if pull == Some(PullSide::Up) || (pull.is_none() && allowed_open) {
        return None;
    }
    let net = ControlNet::of(cx, enable)?;
    let raised_by = net.raised_by(cx)?;
    let own = joined(cx, output);
    if raised_by.is_empty()
        || !fed_only_by(cx, &own, &BTreeSet::from([c.part]))
        || !raised_by
            .iter()
            .all(|n| needs(cx, *n, &own, &mut BTreeSet::new()))
    {
        return None;
    }
    Some(finding(cx, c, enable, output, &net, &raised_by))
}

/// The nets one with a rail through ferrites, fuses, inductors, net ties and 0 Ω resistors
fn joined(cx: &Ctx, rail: NetId) -> BTreeSet<NetId> {
    cx.feeds().region([rail], &passes).into_keys().collect()
}

fn passes(l: &Link) -> bool {
    match l.kind {
        LinkKind::Ferrite | LinkKind::Fuse | LinkKind::Inductor => true,
        LinkKind::Jumper => false,
        _ => l.transparent(),
    }
}

/// Whether no part but `makers` brings power onto the nets: no other source, and no diode, transistor, switch, jumper
/// or small resistor from elsewhere. A connector on a rail made on the board takes power from it.
fn fed_only_by(cx: &Ctx, nets: &BTreeSet<NetId>, makers: &BTreeSet<PartId>) -> bool {
    let feeds = cx.feeds();
    let max_feed = cx.param(&META, "max_feed");
    let other_source = nets
        .iter()
        .flat_map(|n| feeds.sources_on(*n))
        .any(|s| s.kind != SourceKind::Connector && !makers.contains(&s.part));
    let brings_power = |l: &Link, from: NetId, to: NetId| match l.kind {
        LinkKind::Diode => l.forward == Some(to),
        LinkKind::Resistor => cx.power().is_rail(from) && l.ohms.is_none_or(|r| r <= max_feed),
        _ => cx.power().is_rail(from),
    };
    !other_source
        && !feeds.links.iter().any(|l| {
            (nets.contains(&l.a) && !nets.contains(&l.b) && brings_power(l, l.b, l.a))
                || (nets.contains(&l.b) && !nets.contains(&l.a) && brings_power(l, l.a, l.b))
        })
}

/// Whether a net has power only when one of `own` has: it is one of them, or converters that need them make it alone
fn needs(cx: &Ctx, net: NetId, own: &BTreeSet<NetId>, seen: &mut BTreeSet<NetId>) -> bool {
    if own.contains(&net) {
        return true;
    }
    if !seen.insert(net) {
        return false;
    }
    let rail = joined(cx, net);
    let makers: Vec<&Converter> = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| c.output.is_some_and(|o| rail.contains(&o)))
        .collect();
    let parts: BTreeSet<PartId> = makers.iter().map(|c| c.part).collect();
    !makers.is_empty()
        && fed_only_by(cx, &rail, &parts)
        && makers
            .iter()
            .all(|c| c.power_input.is_some_and(|i| needs(cx, i, own, seen)))
}

fn finding(
    cx: &Ctx,
    c: &Converter,
    enable: PinId,
    output: NetId,
    net: &ControlNet,
    raised_by: &BTreeSet<NetId>,
) -> Finding {
    let b = cx.board();
    let made = &b.net(output).name;
    let rails: Vec<&str> = raised_by.iter().map(|n| b.net(*n).name.as_str()).collect();
    let through = if net.parts.is_empty() {
        String::new()
    } else {
        format!(" through {}", designators(cx, net.parts.iter().copied()))
    };
    let behind = if raised_by.iter().all(|n| *n == output) {
        "its own output".to_owned()
    } else {
        format!("which needs its own output {made}")
    };
    let mut f = cx
        .finding(&META)
        .part(c.part)
        .net(output)
        .related_pins(std::iter::once(enable).chain(net.drivers.iter().copied()))
        .related_parts(net.parts.iter().copied())
        .related_nets(raised_by.iter().copied())
        .message(format!(
            "{} is raised only by {}{through}, {behind}: {} never starts",
            pin_list(cx, &[enable]),
            and_list(&rails),
            b.part(c.part).designator
        ));
    if let Some(what) = cx.pins().get(enable).and_then(|p| p.what.as_ref()) {
        f = f.fact(
            b.pin_name(enable),
            "enable, on when high",
            what.source.clone(),
        );
    }
    f.input("raised by", rails.join(" "))
        .fix("the enable from the input side: a tie or a divider from the input supply, or an upstream power-good")
        .build()
}

inventory::submit!(Registered(&Seq2));

#[cfg(test)]
mod tests {
    #[test]
    fn enable_from_own_output() {
        // U1: a divider on its own output; U2: tied to its output; U3: pulled up to +1V8, which U4 makes from U3's
        // output. Right: U4 (from its input), U5 (own output and, through D1, the input), U6 (a diode feeds its
        // output from elsewhere), U7 (an internal pull-up)
        let found = crate::testing::fingerprints(&super::Seq2, "seq-2_enable_loops");
        assert_eq!(
            found,
            [
                "SEQ-2:net +3V3_A|part U2",
                "SEQ-2:net +3V3|part U1",
                "SEQ-2:net +5V|part U3"
            ],
            "{found:?}"
        );
    }
}
