//! `WIRE-10` Hidden power pins on a symbol connected implicitly by name

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::geometry::SheetGeometry;
use erc_model::{EcadPinType, PartId, PinId, Pt};
use std::collections::BTreeSet;

pub struct Wire10;

static META: CheckMeta = CheckMeta {
    id: "WIRE-10",
    category: "WIRE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::Variant],
    overlaps: &["LIB-19"],
    params: &[],
};

/// Whether the sheet shows something at the point: a wire, a label, a no-connect flag, or a pin that is drawn (a
/// power symbol's one pin counts, though it is hidden)
fn shown_at(g: &SheetGeometry, at: Pt) -> bool {
    g.wires.iter().any(|w| w.segment().contains(at))
        || g.labels.iter().any(|l| l.at == at)
        || g.no_connects.contains(&at)
        || g.symbols
            .iter()
            .any(|s| s.pins.iter().any(|p| p.at == at && (s.power || !p.hidden)))
}

/// The hidden power inputs of the fitted parts with nothing drawn at their connection point, over every placed unit
fn implicit_pins(cx: &Ctx) -> BTreeSet<(PartId, PinId)> {
    let b = cx.board();
    let mut out = BTreeSet::new();
    let Some(geometry) = &b.geometry else {
        return out;
    };
    for part in cx.view().fitted_components() {
        for unit in &b.part(part).units {
            let file = b.sheet(unit.sheet).file.as_str();
            let Some(g) = geometry.sheets.iter().find(|g| g.file == file) else {
                continue;
            };
            let Some(symbol) = g.symbols.iter().find(|s| s.uuid == unit.uuid) else {
                continue;
            };
            for drawn in &symbol.pins {
                if !drawn.hidden || drawn.etype != EcadPinType::PowerIn || shown_at(g, drawn.at) {
                    continue;
                }
                for number in drawn.numbers() {
                    out.extend(b.pins_by_number(part, &number).map(|p| (part, p)));
                }
            }
        }
    }
    out
}

impl Check for Wire10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per hidden power input with nothing drawn at it: KiCad joins it to the net of its own name, wherever that net
    /// is. A hidden pin stacked under a visible one, or on a wire, is connected in sight and stays quiet. A net that
    /// holds only such pins has no supply at all, and the message says so.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let implicit = implicit_pins(cx);
        let hidden: BTreeSet<PinId> = implicit.iter().map(|(_, pin)| *pin).collect();
        let mut out = Vec::new();
        for &(part, pin) in &implicit {
            let Some(net) = b.pin(pin).net else { continue };
            let n = b.net(net);
            let alone = n.labels.is_empty() && n.pins.iter().all(|p| hidden.contains(p));
            let what = format!("{} ({})", b.pin_name(pin), b.pin(pin).name);
            let message = if alone {
                format!(
                    "{what} is a hidden power pin that joins {} by its name alone: only hidden pins are on that net, \
                     so nothing supplies it, and the sheet does not show it",
                    n.name
                )
            } else {
                format!(
                    "{what} is a hidden power pin that joins {} by its name alone: the sheet does not show which net \
                     feeds it",
                    n.name
                )
            };
            out.push(
                cx.finding(&META)
                    .net(net)
                    .part(part)
                    .pin(pin)
                    .message(message)
                    .fix("use a symbol with visible power pins, or a separate power unit, and wire them on the sheet")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Wire10));

#[cfg(test)]
mod tests {
    #[test]
    fn hidden_power_pins() {
        // U1's VCC joins the drawn rail and U2's VDD a net of its own, both unseen. U3 has its hidden pin under a
        // visible one, U4 has a wire on it
        assert_eq!(
            crate::testing::fingerprints(&super::Wire10, "wire-10_hidden_power_pins"),
            [
                "WIRE-10:net VCC|part U1|pin U1.5",
                "WIRE-10:net VDD|part U2|pin U2.5",
            ]
        );
    }
}
