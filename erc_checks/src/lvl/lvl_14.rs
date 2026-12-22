//! `LVL-14` Digital isolator or transceiver channel direction against the signal

use super::control_pins::always_on;
use super::signal_direction::{Wrong, against};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::{Drive, PinUse};
use erc_model::class::TranslatorClass;
use erc_model::{PartClass, PartId};

pub struct Lvl14;

static META: CheckMeta = CheckMeta {
    id: "LVL-14",
    category: "LVL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "series_max",
        default: 1000.0,
        unit: "ohm",
        doc: "the largest series resistor a signal is followed through to the pin that drives it",
        choices: &[],
    }],
};

impl Check for Lvl14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The signal pins of isolators, transceivers and fixed-direction translators against what is on their nets: an
    /// output on the net of another driver, or an input whose net has only a controller's own input. An isolator or
    /// translator whose outputs are not on all the time may share its lines and is not compared.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|part| match cx.classes().get(*part) {
                PartClass::Transceiver { .. } => true,
                PartClass::Isolator => always_on(cx, *part),
                PartClass::Translator { class } => {
                    class != Some(TranslatorClass::Buffer) && always_on(cx, *part)
                }
                _ => false,
            })
            .filter_map(|part| reversed(cx, part))
            .collect()
    }
}

/// The finding on a part with channels against their signals
fn reversed(cx: &Ctx, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let series_max = cx.param(&META, "series_max");
    let wrong: Vec<Wrong> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Data)
        .filter_map(|pin| {
            let output = match cx.pins().drive(pin)? {
                Drive::Input => false,
                Drive::PushPull | Drive::Tristate => true,
                Drive::OpenDrain | Drive::OpenSource | Drive::Bidirectional => return None,
            };
            let by = against(cx, pin, output, series_max)?;
            Some(Wrong { pin, output, by })
        })
        .collect();
    if wrong.is_empty() {
        return None;
    }
    let texts: Vec<String> = wrong.iter().map(|w| w.text(cx)).collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(wrong.iter().filter_map(|w| b.pin(w.pin).net))
        .related_pins(wrong.iter().flat_map(|w| [w.pin, w.by.pin]))
        .message(format!(
            "{} ({}) is wired against its signals: {}",
            b.part(part).designator,
            cx.view().value_text(part).unwrap_or_default(),
            texts.join("; ")
        ));
    for w in &wrong {
        f = f.fact(
            pin_list(cx, &[w.by.pin]),
            if w.output { "drives" } else { "listens" },
            w.source(cx),
        );
    }
    Some(
        f.fix("swap the signals, or the part variant whose channels go the other way")
            .build(),
    )
}

inventory::submit!(Registered(&Lvl14));

#[cfg(test)]
mod tests {
    #[test]
    fn channels_against_the_signal() {
        // U2 with TX and RX swapped, U3 with both channels one way, U4 with TXD and RXD crossed. Right: U5, U6, and
        // U7, whose MCU pin can be TX or RX
        let found = crate::testing::fingerprints(&super::Lvl14, "lvl-14_channel_directions");
        assert_eq!(
            found,
            [
                "LVL-14:net /CAN1_RX|net /CAN1_TX|part U4",
                "LVL-14:net /USART1_RX|net /USART1_TX|part U2",
                "LVL-14:net /USART2_RX|part U3"
            ],
            "{found:?}"
        );
    }
}
