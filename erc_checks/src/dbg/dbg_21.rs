//! `DBG-21` JTAG pulls: TCK without a pull-down, TMS and TDI without pull-ups, nTRST floating

use super::debug_pins::{DebugLine, DebugPort, Held, floating_pins, floats_inside};
use super::pin_reach;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::part_data::PullSide;
use erc_model::{PartId, PinId};
use std::collections::BTreeSet;

pub struct Dbg21;

static META: CheckMeta = CheckMeta {
    id: "DBG-21",
    category: "DBG",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The lines whose level matters without a probe, and whether the level must be high: TCK may idle at either one,
/// and nTRST is held in reset or out of it
const LINES: [(DebugLine, bool); 4] = [
    (DebugLine::Data, true),
    (DebugLine::Tdi, true),
    (DebugLine::Clock, false),
    (DebugLine::Trst, false),
];

impl Check for Dbg21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The JTAG inputs of an IC that float by the part's data and have no external pull: TMS and TDI need one up,
    /// TCK and nTRST one either way. On a part that speaks SWD too, only TDI and nTRST are judged, and only where
    /// one connector carries its whole JTAG port: its other pins are `DBG-22`'s, and an unused TDI is a GPIO.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_ic() {
                continue;
            }
            let Some(port) = DebugPort::of(cx, part) else {
                continue;
            };
            if port.swd && !brought_out(cx, &port) {
                continue;
            }
            let bare = |up: bool| -> Vec<PinId> {
                let side = up.then_some(PullSide::Up);
                LINES
                    .iter()
                    .filter(|(line, needs_up)| {
                        *needs_up == up
                            && (!port.swd || matches!(line, DebugLine::Tdi | DebugLine::Trst))
                    })
                    .flat_map(|(line, _)| port.of_line(*line))
                    .filter(|pin| floats_inside(cx, *pin).is_some())
                    .filter(|pin| !Held::of(cx, *pin).has_level(side))
                    .collect()
            };
            out.extend(floating_pins(
                cx,
                &META,
                part,
                &bare(true),
                &bare(false),
                "noise can clock or reset the JTAG port while no probe is connected",
            ));
        }
        out
    }
}

/// Whether one connector carries TMS, TCK, TDI and TDO
fn brought_out(cx: &Ctx, port: &DebugPort) -> bool {
    let b = cx.board();
    let connectors = |line: DebugLine| -> BTreeSet<PartId> {
        port.of_line(line)
            .flat_map(|pin| pin_reach(cx, pin))
            .map(|reach| b.pin(reach.pin).part)
            .filter(|part| cx.classes().get(*part).is_connector())
            .collect()
    };
    let others = [DebugLine::Clock, DebugLine::Tdi, DebugLine::Tdo].map(connectors);
    connectors(DebugLine::Data)
        .iter()
        .any(|part| others.iter().all(|set| set.contains(part)))
}

inventory::submit!(Registered(&Dbg21));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    #[test]
    fn floating_test_clock() {
        // U1 has no pull on TCK. Right or not judged: U2 and U3 (TCK pulled up and down), U4 (no data on its pins)
        let found = fingerprints(&super::Dbg21, "dbg-21_jtag_pulls");
        assert_eq!(found, ["DBG-21:part U1|pin U1.26"], "{found:?}");
    }

    #[test]
    fn floating_jtag_inputs() {
        let mut opts = with_project("dbg-21_jtag_pulls");
        let data = "[docs]\nX = \"Example\"\n[[part]]\nname = \"EX300\"\nmatch = [\"EX300*\"]\n\
                    [[part.pin]]\nnames = [\"TCK\", \"TMS\", \"TDI\", \"TRST\"]\nreset = \"high_z\"\n\
                    doc = \"X p. 1\"\n";
        opts.config
            .part_files
            .insert("ex300.toml".to_owned(), data.to_owned());
        // U4: TDI has a pull-down and TRST nothing; TCK and TMS have their pulls
        let found = fingerprints_with(&super::Dbg21, "dbg-21_jtag_pulls", &opts);
        assert_eq!(
            found,
            [
                "DBG-21:part U1|pin U1.26",
                "DBG-21:part U4|pin U4.5|pin U4.7"
            ],
            "{found:?}"
        );
    }
}
