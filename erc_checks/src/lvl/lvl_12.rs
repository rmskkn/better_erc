//! `LVL-12` Level shifter direction pin floating, or fixed against the signal's direction

use super::control_pins::{
    Control, always_on, control, fixed_level, held_text, may_be_open, open_source,
};
use super::signal_direction::{Wrong, against};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::pins::PinUse;
use erc_model::{PartId, PinId, Provenance};

pub struct Lvl12;

static META: CheckMeta = CheckMeta {
    id: "LVL-12",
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

impl Check for Lvl12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every direction pin of a translator: open, or on controller pins alone without a pull, unless the part data
    /// allows it open; and one at a fixed level, when that level points a channel at another driver or leaves a
    /// controller's input without one. A part whose outputs are not on all the time may share its lines and is not
    /// compared.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_translator() {
                continue;
            }
            let pins: Vec<PinId> = cx
                .pins()
                .of_part(cx.view(), part, |u| u == PinUse::Direction)
                .collect();
            for pin in &pins {
                out.extend(floating(cx, *pin).or_else(|| reversed(cx, part, *pin, &pins)));
            }
        }
        out
    }
}

/// The finding on a direction pin that floats, always or until firmware runs
fn floating(cx: &Ctx, pin: PinId) -> Option<Finding> {
    if may_be_open(cx, pin) {
        return None;
    }
    let name = pin_list(cx, &[pin]);
    let f = cx.finding(&META).pin(pin);
    let f = match control(cx, pin) {
        Control::Open => f.message(format!(
            "direction pin {name} floats: nothing drives or pulls it"
        )),
        Control::Firmware(drivers) => f
            .severity(Severity::Warning)
            .related_pins(drivers.iter().copied())
            .message(format!(
                "direction pin {name} floats until firmware sets {}: it has no pull",
                pin_list(cx, &drivers)
            )),
        Control::Held(_) | Control::Other => return None,
    };
    Some(
        f.fact("open direction pin", "not allowed", open_source(cx, pin))
            .fix("a pull to the level at which the translator drives no other output, or a tie where the direction never changes")
            .build(),
    )
}

/// A pin of side A or B, with the digits before and after the letter (`1A2` is `1`, `A`, `2`); `None` for others
fn side(name: &str) -> Option<(String, char, String)> {
    let name: String = name
        .to_uppercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let name = name
        .strip_suffix('Y')
        .filter(|rest| !rest.is_empty())
        .unwrap_or(&name);
    let digits = |c: char| c.is_ascii_digit();
    let rest = name.trim_start_matches(digits);
    let letter = rest.chars().next().filter(|c| matches!(c, 'A' | 'B'))?;
    let after = &rest[1..];
    after
        .chars()
        .all(digits)
        .then(|| (name[..name.len() - rest.len()].into(), letter, after.into()))
}

/// Whether a direction pin sets the channel: the only one of the part, the one of the channel's bank (`1DIR` for
/// `1A2`), or the one with the channel's number (`DIR2` for `A2`) where each channel has its own. With fewer `DIR`
/// pins than channels, which of them a pin sets, and with what level, differs from part to part.
fn governs(dir: &str, dirs: usize, channels: usize, before: &str, after: &str) -> bool {
    if dirs == 1 {
        return true;
    }
    let dir = dir.to_uppercase();
    match dir.split_once("DIR") {
        Some((bank, "")) => !bank.is_empty() && bank == before,
        Some(("", channel)) => dirs == channels && before.is_empty() && channel == after,
        _ => false,
    }
}

/// The finding on a direction pin at a fixed level that points a channel against its signal
fn reversed(cx: &Ctx, part: PartId, pin: PinId, all: &[PinId]) -> Option<Finding> {
    let b = cx.board();
    let high = fixed_level(cx, pin)?;
    if !always_on(cx, part) {
        return None;
    }
    let series_max = cx.param(&META, "series_max");
    let dir = &b.pin(pin).name;
    let mut wrong: Vec<Wrong> = Vec::new();
    let channels: Vec<&Edge> = cx
        .conduction()
        .edges
        .iter()
        .filter(|edge| edge.part == part && edge.element == Element::Buffered)
        .collect();
    for edge in &channels {
        let ends = [edge.pins.0, edge.pins.1].map(|p| (p, side(&b.pin(p).name)));
        let [
            (first, Some((before, letter, after))),
            (second, Some((_, other, _))),
        ] = ends
        else {
            continue;
        };
        if letter == other || !governs(dir, all.len(), channels.len(), &before, &after) {
            continue;
        }
        // High drives A to B
        let (input, output) = if (letter == 'A') == high {
            (first, second)
        } else {
            (second, first)
        };
        for (pin, output) in [(output, true), (input, false)] {
            if let Some(by) = against(cx, pin, output, series_max) {
                wrong.push(Wrong { pin, output, by });
            }
        }
    }
    if wrong.is_empty() {
        return None;
    }
    let (held, to, through) = match control(cx, pin) {
        Control::Held(held) => (held_text(cx, &held), Some(held.to), held.through),
        _ => ("left to the pull inside the part".into(), None, Vec::new()),
    };
    let way = if high { "A to B" } else { "B to A" };
    let texts: Vec<String> = wrong.iter().map(|w| w.text(cx)).collect();
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .nets(wrong.iter().filter_map(|w| b.pin(w.pin).net))
        .related_pins(wrong.iter().flat_map(|w| [w.pin, w.by.pin]))
        .related_nets(to)
        .related_parts(through)
        .message(format!(
            "direction pin {} is {held}, which drives {way} against the signal: {}",
            pin_list(cx, &[pin]),
            texts.join("; ")
        ))
        .fact(
            "direction",
            way,
            Provenance::Assumed {
                rule: "a high direction pin drives A to B, as usual on translators".into(),
            },
        );
    for w in &wrong {
        f = f.fact(
            pin_list(cx, &[w.by.pin]),
            if w.output { "drives" } else { "listens" },
            w.source(cx),
        );
    }
    Some(
        f.fix("the direction pin at the other level, or the two sides swapped")
            .build(),
    )
}

inventory::submit!(Registered(&Lvl12));

#[cfg(test)]
mod tests {
    use super::{governs, side};

    #[test]
    fn sides_and_their_direction_pins() {
        let named = |n: &str| {
            let (before, letter, after) = side(n)?;
            Some(format!("{before}|{letter}|{after}"))
        };
        assert_eq!(named("A").as_deref(), Some("|A|"));
        assert_eq!(named("1B2").as_deref(), Some("1|B|2"));
        assert_eq!(named("B1Y").as_deref(), Some("|B|1"));
        assert_eq!(named("DIR"), None);
        assert_eq!(named("AGND"), None);
        assert!(governs("DIR", 1, 2, "", "2"));
        assert!(governs("1DIR", 2, 4, "1", "2") && !governs("1DIR", 2, 4, "2", "1"));
        assert!(governs("DIR2", 4, 4, "", "2") && !governs("DIR2", 4, 4, "", "1"));
        assert!(!governs("DIR2", 2, 8, "", "2"));
    }

    #[test]
    fn direction_pins() {
        // U2 open, U3 on a GPIO alone, U4 tied so that B drives the MCU's TX, U5 pulled so that the MCU's RX faces an
        // input and the module's TXD an output. Right: U6 (tied with the signal), U7 (a GPIO with a pull), U8 (its MCU
        // pin can be TX or RX), U9 (pulled inside the part), U13 (two DIR pins for eight
        // channels). The bank digit first: U14 with 1DIR open
        let found = crate::testing::fingerprints(&super::Lvl12, "lvl-12_direction_pins");
        assert_eq!(
            found,
            [
                "LVL-12:net /GNSS_TXD|net /USART1_RX|pin U5.5",
                "LVL-12:net /USART1_TX|pin U4.5",
                "LVL-12:pin U14.2",
                "LVL-12:pin U2.5",
                "LVL-12:pin U3.5"
            ],
            "{found:?}"
        );
    }
}
