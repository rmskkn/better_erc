//! `TEST-1` Unconnected pins without test points (optional report table)

use crate::meta::*;
use crate::wire::undecided_pins;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_degree;
use erc_model::{EcadPinType, PartId, PinId};

pub struct Test1;

static META: CheckMeta = CheckMeta {
    id: "TEST-1",
    category: "TEST",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// The finding on these open pins of a part, outputs first
fn listed(cx: &Ctx, part: PartId, mut pins: Vec<PinId>) -> Finding {
    let b = cx.board();
    let output = |p: &PinId| {
        !matches!(
            b.pin(*p).etype.get(),
            Some(
                EcadPinType::Output
                    | EcadPinType::TriState
                    | EcadPinType::OpenCollector
                    | EcadPinType::OpenEmitter
                    | EcadPinType::PowerOut
            )
        )
    };
    pins.sort_by(|x, y| {
        output(x)
            .cmp(&output(y))
            .then_with(|| erc_model::natural_cmp(&b.pin(*x).number, &b.pin(*y).number))
    });
    let table: Vec<String> = pins
        .iter()
        .map(|p| {
            let pin = b.pin(*p);
            let kind = pin.etype.get().map_or("?", |t| t.name());
            if pin.name.is_empty() || pin.name == "~" {
                format!("{} ({kind})", b.pin_name(*p))
            } else {
                format!("{} {} ({kind})", b.pin_name(*p), pin.name)
            }
        })
        .collect();
    let one = pins.len() == 1;
    cx.finding(&META)
        .part(part)
        .message(format!(
            "{}: {} pin{} unconnected, no test point can reach {}: {}",
            b.part(part).designator,
            pins.len(),
            if one { "" } else { "s" },
            if one { "it" } else { "them" },
            table.join(", ")
        ))
        .pins(pins)
        .fix(
            "a test point on outputs and spare pins worth observing; a no-connect flag on the rest",
        )
        .build()
}

impl Check for Test1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per fitted IC, the pins that connect to nothing (no net or a net of their own), so no test point can reach
    /// them: outputs first, then by pin. Pins typed no-connect and pins with a no-connect flag are left out: the flag
    /// is the decision the check asks for. The pins WIRE-8 reports are a finding of their own, which folds into
    /// WIRE-8's; the rest (inputs that IO-1 reports, pins alone on a named net) are another.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut undecided = undecided_pins(cx);
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let class = cx.classes().get(part);
            if !class.is_ic() && !class.is_programmable() {
                continue;
            }
            let open = undecided.remove(&part).unwrap_or_default();
            let rest: Vec<PinId> = b
                .part(part)
                .pins
                .iter()
                .copied()
                .filter(|p| {
                    let pin = b.pin(*p);
                    pin.etype.get() != Some(&EcadPinType::NoConnect)
                        && !pin.no_connect
                        && pin.net.is_none_or(|n| net_degree(b, n) <= 1)
                        && !open.contains(p)
                })
                .collect();
            for pins in [open, rest] {
                if !pins.is_empty() {
                    out.push(listed(cx, part, pins));
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Test1));

#[cfg(test)]
mod tests {
    #[test]
    fn unconnected_pins() {
        let found = crate::testing::fingerprints(&super::Test1, "test-1_unconnected_pins");
        assert_eq!(
            found,
            ["TEST-1:part U2|pin U2.4", "TEST-1:part U2|pin U2.6"],
            "{found:?}"
        );
    }
}
