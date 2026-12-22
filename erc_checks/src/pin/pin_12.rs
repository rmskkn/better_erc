//! `PIN-12` Two power sources on one net without ORing

use super::designators;
use super::power_input::{InputKind, PowerInput, always_carries, power_inputs};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::PartId;

pub struct Pin12;

static META: CheckMeta = CheckMeta {
    id: "PIN-12",
    category: "PIN",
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

impl Check for Pin12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each pair of a battery, barrel jack, terminal block or USB port that bring power in: joined with no diode,
    /// transistor, switch or jumper between them, or a battery that another one charges through a diode. A USB port
    /// joined directly is `BKF-11`'s, two regulator outputs are `RAIL-18`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let sources: Vec<PowerInput> = power_inputs(cx)
            .into_iter()
            .filter(|i| i.kind != InputKind::Other)
            .collect();
        let mut out = Vec::new();
        for (i, a) in sources.iter().enumerate() {
            for b in &sources[i + 1..] {
                if a.port.part != b.port.part && !same_supply(a, b) {
                    out.extend(joined(cx, a, b));
                }
            }
        }
        out
    }
}

/// Whether two sources are one supply by design: cells in parallel, or a terminal block that passes on the supply of
/// another
fn same_supply(a: &PowerInput, b: &PowerInput) -> bool {
    a.kind == b.kind && matches!(a.kind, InputKind::Battery | InputKind::TerminalBlock)
}

/// The parts on the way from one source's net to the other's, `None` when current cannot flow that way
fn way(cx: &Ctx, from: &PowerInput, to: &PowerInput) -> Option<Vec<PartId>> {
    cx.feeds()
        .reach([from.port.net], &always_carries)
        .remove(&to.port.net)
}

fn joined(cx: &Ctx, a: &PowerInput, b: &PowerInput) -> Option<Finding> {
    let name = |i: &PowerInput| {
        format!(
            "{} ({})",
            cx.board().part(i.port.part).designator,
            cx.board().net(i.port.net).name
        )
    };
    let (message, path) = match (way(cx, a, b), way(cx, b, a)) {
        (Some(path), Some(_)) => {
            if a.kind == InputKind::Usb || b.kind == InputKind::Usb {
                return None;
            }
            let message = format!(
                "{} and {} are joined with no diode or switch between them: with both connected, the higher one drives current into the lower",
                name(a),
                name(b)
            );
            (message, path)
        }
        (Some(path), None) if b.kind == InputKind::Battery => (charged(cx, a, b, &path), path),
        (None, Some(path)) if a.kind == InputKind::Battery => (charged(cx, b, a, &path), path),
        _ => return None,
    };
    Some(
        cx.finding(&META)
            .parts([a.port.part, b.port.part])
            .nets([a.port.net, b.port.net])
            .related_parts(path)
            .message(message)
            .fix("a Schottky diode in series with each source, an ideal-diode controller or a power multiplexer; a charger with a power path for a battery beside an external supply")
            .build(),
    )
}

/// The message on a battery that another source drives current into
fn charged(cx: &Ctx, from: &PowerInput, battery: &PowerInput, path: &[PartId]) -> String {
    let b = cx.board();
    format!(
        "{} ({}) drives current into battery {} ({}) through {}: nothing controls the charge",
        b.part(from.port.part).designator,
        b.net(from.port.net).name,
        b.part(battery.port.part).designator,
        b.net(battery.port.net).name,
        designators(cx, path.iter().copied())
    )
}

inventory::submit!(Registered(&Pin12));

#[cfg(test)]
mod tests {
    #[test]
    fn sources_without_oring() {
        // J1 and J2 on one net, J3 and BT1 joined over a fuse, J4 (USB) into BT2 through a diode. Right: J5 and BT3
        // with a diode each, J6 and J7 (one terminal block passes the other's supply on)
        let found = crate::testing::fingerprints(&super::Pin12, "pin-12_joined_sources");
        assert_eq!(
            found,
            [
                "PIN-12:net +12V_A|part J1|part J2",
                "PIN-12:net +5V_USB|net +VBAT_C|part BT2|part J4",
                "PIN-12:net +9V_B|net +VBAT_B|part BT1|part J3",
            ],
            "{found:?}"
        );
    }
}
