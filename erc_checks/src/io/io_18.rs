//! `IO-18` Button without a debounce capacitor where the firmware assumes an RC filter

use super::{button_sides, net_pulls, switches};
use crate::meta::*;
use crate::project_file::intent::Debounce;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::value::format_si;
use erc_model::class::SwitchKind;
use erc_model::{EcadPinType, NetId, PartClass, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Io18;

static META: CheckMeta = CheckMeta {
    id: "IO-18",
    category: "IO",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Project("intent.debounce"),
    ],
    overlaps: &[],
    params: &[],
};

/// The IO pins of controllers on the nets, resets and enables left out
fn io_pins(cx: &Ctx, nets: &BTreeSet<NetId>) -> Vec<PinId> {
    let b = cx.board();
    nets.iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|pin| {
            let p = b.pin(*pin);
            let input = matches!(
                p.etype.get(),
                Some(EcadPinType::Bidirectional | EcadPinType::Input | EcadPinType::TriState)
            );
            let control = functions(&p.name)
                .iter()
                .any(|f| matches!(f.function, PinFunction::Reset | PinFunction::Enable));
            cx.fitted(p.part) && cx.classes().get(p.part).is_programmable() && input && !control
        })
        .collect()
}

/// Whether a fitted capacitor joins one of the nets to a rail or ground
fn filtered(cx: &Ctx, nets: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    nets.iter().flat_map(|n| net_pins(b, *n)).any(|pin| {
        let part = b.pin(pin).part;
        cx.fitted(part)
            && cx.classes().get(part).is_capacitor()
            && part_nets(b, part)
                .iter()
                .any(|n| cx.power().is_power_net(*n))
    })
}

/// The capacitor that filters the bounce with the pull on the net, as far as its value is known
fn fix(cx: &Ctx, net: NetId) -> String {
    let pulls = net_pulls(cx, net);
    let ohms = pulls
        .up
        .iter()
        .chain(&pulls.down)
        .find_map(|p| p.ohms(cx.classes(), cx.values()));
    let with = ohms.map_or_else(
        || " with a pull resistor of about 10 kΩ".to_owned(),
        |ohms| format!(" with the pull of {}", format_si(ohms, Unit::Ohm)),
    );
    format!("10-100 nF to ground at the pin{with}, or debounce in the firmware")
}

impl Check for Io18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Where the project says `debounce = "hardware"`: the buttons and other switches between a rail or ground and a
    /// net with an IO pin of a controller, on it or behind one series part, without a capacitor on either net
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        if cx.config().intent.debounce != Some(Debounce::Hardware) {
            return Vec::new();
        }
        let b = cx.board();
        let mut out = Vec::new();
        for switch in switches(cx) {
            let set_once = PartClass::Switch {
                kind: Some(SwitchKind::Dip),
            };
            if cx.classes().get(switch) == set_once {
                continue;
            }
            let Some((_, signals)) = button_sides(cx, switch) else {
                continue;
            };
            for net in signals {
                let mut nets = BTreeSet::from([net]);
                nets.extend(
                    series_neighbours(cx.view(), cx.classes(), cx.power(), net)
                        .into_iter()
                        .map(|(_, far)| far),
                );
                let pins = io_pins(cx, &nets);
                if pins.is_empty() || filtered(cx, &nets) {
                    continue;
                }
                out.push(
                    cx.finding(&META)
                        .part(switch)
                        .net(net)
                        .related_pins(pins.iter().copied())
                        .message(format!(
                            "{} has no capacitor on {}, and the firmware expects the hardware to filter its bounce at {}",
                            b.part(switch).designator,
                            b.net(net).name,
                            pin_list(cx, &pins)
                        ))
                        .fact(
                            "debounce",
                            "hardware",
                            Provenance::ProjectFile {
                                file: cx.config().file.clone().unwrap_or_default(),
                                key: "intent.debounce".to_owned(),
                            },
                        )
                        .fix(fix(cx, net))
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Io18));

#[cfg(test)]
mod tests {
    use super::Io18;
    use crate::project_file::intent::Debounce;
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SHEET: &str = "io-18_button_debounce";

    #[test]
    fn buttons_without_a_filter() {
        let found = fingerprints(&Io18, SHEET);
        assert_eq!(
            found,
            ["IO-18:net /BTN_A|part SW1", "IO-18:net /BTN_D|part SW4"],
            "{found:?}"
        );
    }

    #[test]
    fn firmware_that_debounces_needs_no_filter() {
        let mut opts = with_project(SHEET);
        opts.config.intent.debounce = Some(Debounce::Software);
        assert!(fingerprints_with(&Io18, SHEET, &opts).is_empty());
    }
}
