//! `DBG-18` I2C or SPI buses not reachable at a header or test points for a bus analyser

use super::buses;
use super::probe_points::{MIN_CONNECTOR_PITCH, PassedOver, note, probed, with_passed_over};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::NetId;

pub struct Dbg18;

static META: CheckMeta = CheckMeta {
    id: "DBG-18",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[MIN_CONNECTOR_PITCH],
};

impl Check for Dbg18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each I2C bus (NET-4) and SPI bus (by pin names: the clock net and the MOSI, MISO and CS nets of the
    /// parts on it) with lines that reach no test point and no connector a probe goes to, directly or through a
    /// series part
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (kind, name, lines) in buses(cx) {
            let mut passed_over = PassedOver::new();
            let mut missing: Vec<NetId> = Vec::new();
            for net in lines {
                let mut on_line = PassedOver::new();
                if !probed(cx, &META, net, &mut on_line) {
                    missing.push(net);
                    passed_over.extend(on_line);
                }
            }
            if missing.is_empty() {
                continue;
            }
            let names: Vec<&str> = missing.iter().map(|n| b.net(*n).name.as_str()).collect();
            out.push(
                with_passed_over(cx, &META, cx.finding(&META), &passed_over)
                    .nets(missing.iter().copied())
                    .message(format!(
                        "{kind} bus {name}: {} reach{} no test point or header for an analyser{}",
                        crate::text::and_list(&names),
                        if missing.len() == 1 { "es" } else { "" },
                        note(cx, &passed_over)
                    ))
                    .fix("a test point per line plus GND, or an unpopulated 2.54 mm header")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Dbg18));

#[cfg(test)]
mod tests {
    #[test]
    fn buses_without_access() {
        let found = crate::testing::fingerprints(&super::Dbg18, "dbg-18_bus_access");
        assert_eq!(
            found,
            [
                "DBG-18:net /IMU_CS|net /IMU_MISO|net /IMU_MOSI|net /IMU_SCK",
                "DBG-18:net /SDA"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn fine_pitch_connectors_are_no_access() {
        // Bus 2 reaches a 1 mm FFC connector only, bus 3 a 0.4 mm board-to-board one. Right: a 2.54 mm header (1), a
        // connector without a footprint (4), a screw terminal (5)
        let found = crate::testing::fingerprints(&super::Dbg18, "i2c-6_coarse_connectors");
        assert_eq!(
            found,
            ["DBG-18:net /SCL2|net /SDA2", "DBG-18:net /SCL3|net /SDA3"],
            "{found:?}"
        );
    }
}
