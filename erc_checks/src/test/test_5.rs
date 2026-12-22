//! `TEST-5` Bring-up bus (UART, I2C, SPI, SWD) without test points

use crate::dbg::probe_points::{MIN_CONNECTOR_PITCH, PassedOver, note, probed, with_passed_over};
use crate::dbg::{buses, named_pins, programmable};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::pin_name::PinFunction;
use erc_model::NetId;
use std::collections::BTreeMap;

pub struct Test5;

static META: CheckMeta = CheckMeta {
    id: "TEST-5",
    category: "TEST",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[MIN_CONNECTOR_PITCH],
};

impl Check for Test5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every line of a bring-up bus with no test point or pin of a connector a probe goes to, on it or one series
    /// part away: the UART TX/RX and SWDIO/SWCLK pins of MCUs, SoCs and FPGAs by name, the I2C buses (NET-4) and the
    /// SPI buses by pin names
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        // Each line with what it belongs to, and the net that names its bus (an SPI bus by its clock)
        let mut lines: BTreeMap<NetId, (String, Option<NetId>)> = BTreeMap::new();
        for part in programmable(cx) {
            for (pin, f) in named_pins(cx, part) {
                let kind = match f.function {
                    PinFunction::UartTx | PinFunction::UartRx => "UART",
                    PinFunction::Swdio | PinFunction::Swclk => "SWD",
                    _ => continue,
                };
                if let Some(net) = b.pin(pin).net
                    && !cx.power().is_power_net(net)
                {
                    lines.entry(net).or_insert_with(|| (kind.into(), None));
                }
            }
        }
        for (kind, name, nets) in buses(cx) {
            let naming = nets.iter().copied().find(|n| b.net(*n).name == name);
            for net in nets {
                lines
                    .entry(net)
                    .or_insert_with(|| (format!("{kind} bus {name}"), naming));
            }
        }
        let mut out = Vec::new();
        for (net, (what, naming)) in lines {
            let mut passed_over = PassedOver::new();
            if probed(cx, &META, net, &mut passed_over) {
                continue;
            }
            out.push(
                with_passed_over(cx, &META, cx.finding(&META), &passed_over)
                    .net(net)
                    .related_nets(naming)
                    .message(format!(
                        "{} ({what}) has no test point or header pin{}",
                        b.net(net).name,
                        note(cx, &passed_over)
                    ))
                    .fix("a test point per line plus a nearby ground; on SWD also NRST")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Test5));

#[cfg(test)]
mod tests {
    #[test]
    fn bring_up_lines_without_test_points() {
        let found = crate::testing::fingerprints(&super::Test5, "test-5_bring_up_test_points");
        assert_eq!(
            found,
            [
                "TEST-5:net /SDA",
                "TEST-5:net /SWCLK",
                "TEST-5:net /UART_RX"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn fine_pitch_connectors_are_no_access() {
        let found = crate::testing::fingerprints(&super::Test5, "i2c-6_coarse_connectors");
        assert_eq!(
            found,
            [
                "TEST-5:net /SCL2",
                "TEST-5:net /SCL3",
                "TEST-5:net /SDA2",
                "TEST-5:net /SDA3"
            ],
            "{found:?}"
        );
    }
}
