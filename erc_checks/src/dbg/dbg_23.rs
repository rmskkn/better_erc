//! `DBG-23` Spare GPIOs not brought to pads or a header for bodges and debug

use super::programmable;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::access::{is_access, series_neighbours};
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::package::Package;
use erc_analysis::pins::PinUse;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId, natural_cmp};

/// Ends of the names of packages with their contacts under the body
const LEADLESS: &[&str] = &["QFN", "DFN", "SON", "MLF", "BGA", "LGA", "CSP"];

/// The most free pins a message names
const NAMED_MAX: usize = 4;

pub struct Dbg23;

static META: CheckMeta = CheckMeta {
    id: "DBG-23",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

impl Check for Dbg23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The controllers in a leadless package with free GPIOs, none of whose GPIOs is on a pad or header for spare use:
    /// one finding each
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        programmable(cx)
            .into_iter()
            .filter_map(|part| unreachable(cx, part))
            .collect()
    }
}

fn unreachable(cx: &Ctx, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let package = leadless(cx, part)?;
    let gpios: Vec<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Gpio)
        .filter(|p| cx.mcu_pins().at_reset(*p).is_empty())
        .collect();
    let mut free: Vec<PinId> = gpios.iter().copied().filter(|p| is_free(cx, *p)).collect();
    if free.is_empty() || gpios.iter().any(|p| is_spare(cx, *p)) {
        return None;
    }
    free.sort_by(|a, c| natural_cmp(&b.pin(*a).name, &b.pin(*c).name));
    let designator = &b.part(part).designator;
    let shown = &free[..free.len().min(NAMED_MAX)];
    let mut names: Vec<String> = shown
        .iter()
        .map(|p| format!("{} ({})", b.pin_name(*p), b.pin(*p).name))
        .collect();
    if free.len() > shown.len() {
        names.push(format!("{} more", free.len() - shown.len()));
    }
    let are = if free.len() == 1 { "is" } else { "are" };
    Some(
        cx.finding(&META)
            .part(part)
            .related_pins(shown.iter().copied())
            .message(format!(
                "{} {are} free, and no GPIO of {designator} is on a test point or header for spare use: in its package ({package}) none can be reached for a rework",
                and_list(&names)
            ))
            .fix("a test point, or a pad of an unfitted header, on one or two of the free GPIOs")
            .build(),
    )
}

/// The footprint name of a part with its contacts under the body; `None` for one with leads and for one without a
/// footprint
fn leadless(cx: &Ctx, part: PartId) -> Option<String> {
    let name = Package::of(cx.board(), part)?.name;
    let found = name
        .to_uppercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|word| LEADLESS.iter().any(|end| word.ends_with(end)));
    found.then_some(name)
}

/// A GPIO connected to nothing: open, or on a net of its own
fn is_free(cx: &Ctx, pin: PinId) -> bool {
    match cx.board().pin(pin).net {
        Some(net) => net_degree(cx.board(), net) == 1 && !cx.power().is_power_net(net),
        None => true,
    }
}

/// Whether a GPIO goes to a test point or header, directly or over one series part, and to no other active part: a
/// pad a wire can use
fn is_spare(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let Some(net) = b.pin(pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
        return false;
    };
    let mut nets: Vec<NetId> = vec![net];
    nets.extend(
        series_neighbours(cx.view(), cx.classes(), cx.power(), net)
            .into_iter()
            .map(|(_, far)| far),
    );
    let mut pad = false;
    for other in nets.iter().flat_map(|n| net_pins(b, *n)) {
        let part = b.pin(other).part;
        let class = cx.classes().get(part);
        if is_access(cx.classes(), part) {
            if !for_wires(class) {
                return false;
            }
            pad = true;
        } else if part != b.pin(pin).part
            && !(class.is_resistor() || class.is_capacitor() || class.is_dc_tie())
        {
            return false;
        }
    }
    pad
}

/// A test point, header or connector of no known kind; a socket for a card, cable or plug has a use of its own
fn for_wires(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::TestPoint
            | PartClass::Connector {
                kind: None | Some(ConnectorKind::Header | ConnectorKind::TerminalBlock)
            }
    )
}

inventory::submit!(Registered(&Dbg23));

#[cfg(test)]
mod tests {
    #[test]
    fn no_spare_pad() {
        let found = crate::testing::fingerprints(&super::Dbg23, "dbg-23_spare_gpios");
        assert_eq!(found, ["DBG-23:part U1", "DBG-23:part U6"], "{found:?}");
    }
}
