//! `MUX-4` GPIO on a pin that is NRST, BOOT or another reset-time function by default

use super::mux_pins::shown;
use crate::boot::boot_pins::{Level, level, role_source, with_role};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::net_degree;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::class::TransceiverKind;
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};

pub struct Mux4;

static META: CheckMeta = CheckMeta {
    id: "MUX-4",
    category: "MUX",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "pull_down_max",
        default: 50e3,
        unit: "ohm",
        doc: "largest resistance to ground that keeps a reset input from reading high against its internal pull-up (25 kΩ to 55 kΩ on an STM32's NRST)",
        choices: &[],
    }],
};

/// Why a pin with a role at reset is used as a GPIO
struct Evidence {
    /// The parts and pins the text names
    parts: Vec<PartId>,
    pins: Vec<PinId>,
    nets: Vec<NetId>,
    /// `is pulled to GND by R4 (10 kΩ)`
    text: String,
    /// What the text rests on, and its source
    fact: (String, String, Provenance),
}

impl Check for Mux4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The GPIOs of an MCU that are its reset input or boot pin as delivered, with a net that can only be a GPIO's:
    /// a reset input pulled to ground, lighting an LED, on another part's select, address or clock pin or with
    /// another function chosen in the schematic; a BOOT0 pin on the receive output of a transceiver, which idles
    /// high. A shared reset line, a button, a header and a capacitor belong on a reset input.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let gpio = |pin: &PinId| cx.mcu_pins().pins.contains_key(pin);
        let resets = with_role(cx, ResetRole::Reset)
            .filter(gpio)
            .filter_map(|pin| {
                let evidence = reset_input(cx, pin)?;
                finding(cx, pin, ResetRole::Reset, evidence)
            });
        let boots = with_role(cx, ResetRole::Boot0)
            .filter(gpio)
            .filter_map(|pin| {
                let evidence = receiver(cx, pin)?;
                finding(cx, pin, ResetRole::Boot0, evidence)
            });
        resets.chain(boots).collect()
    }
}

fn finding(cx: &Ctx, pin: PinId, role: ResetRole, evidence: Evidence) -> Option<Finding> {
    let b = cx.board();
    let net = b.pin(pin).net?;
    let (is, effect, fix) = if role == ResetRole::Reset {
        (
            "the reset input",
            "the pin is the chip's reset input as delivered",
            "move the signal to a plain GPIO; else change the option bytes in production and let the pin rise at power-on",
        )
    } else {
        (
            "BOOT0, read at reset",
            "the pin is BOOT0 as delivered and high at reset, so the chip does not start from its flash",
            "move the signal to a pin that is not read at reset, or take BOOT0 from the option bytes in production",
        )
    };
    let (name, value, source) = evidence.fact;
    Some(
        cx.finding(&META)
            .net(net)
            .pin(pin)
            .related_parts(evidence.parts)
            .related_pins(evidence.pins)
            .related_nets(evidence.nets)
            .message(format!("{} {}: {effect}", shown(b, pin), evidence.text))
            .fact(format!("{} as delivered", shown(b, pin)), is, role_source())
            .fact(name, value, source)
            .fix(fix)
            .build(),
    )
}

/// What shows that a reset input is meant as a GPIO
fn reset_input(cx: &Ctx, pin: PinId) -> Option<Evidence> {
    let net = cx.board().pin(pin).net?;
    if let Some(evidence) = chosen(cx, pin, net) {
        return Some(evidence);
    }
    let held = level(cx, net);
    if held.up.is_empty() && !held.set_by_part(cx, pin) {
        let load = pulled_down(cx, &held).or_else(|| led(cx, &held));
        if load.is_some() {
            return load;
        }
    }
    other_use(cx, pin, &held)
}

/// Another function than the reset is chosen on the placed symbol (`PF2-NRST/PP`, `LPUART2_TX`)
fn chosen(cx: &Ctx, pin: PinId, net: NetId) -> Option<Evidence> {
    let b = cx.board();
    let alt = b.pin(pin).alt.as_deref()?;
    let function = alt.rsplit('/').next()?.trim();
    let gpio = &cx.mcu_pins().pins.get(&pin)?.gpio;
    if function.is_empty()
        || function.to_uppercase().contains("RST")
        || function == gpio
        || net_degree(b, net) < 2
    {
        return None;
    }
    Some(Evidence {
        parts: Vec::new(),
        pins: Vec::new(),
        nets: Vec::new(),
        text: format!("is set to {function}"),
        fact: (
            format!("{} function", shown(b, pin)),
            function.to_owned(),
            Provenance::Derived {
                rule: "alternate function chosen in the schematic".into(),
            },
        ),
    })
}

/// A resistor to ground that keeps the reset input low, or a tie to ground
fn pulled_down(cx: &Ctx, held: &Level) -> Option<Evidence> {
    let tie = Level::strongest(&held.down)?;
    let ohms = tie.ohms?;
    if ohms > cx.param(&META, "pull_down_max") {
        return None;
    }
    let ground = &cx.board().net(tie.to).name;
    let shown_ohms = format_si(ohms, Unit::Ohm);
    let text = if tie.parts.is_empty() {
        format!("is on {ground}")
    } else {
        format!(
            "is pulled to {ground} by {} ({shown_ohms})",
            designators(cx, tie.parts.iter().copied())
        )
    };
    Some(Evidence {
        fact: (
            format!("resistance to {ground}"),
            shown_ohms,
            Provenance::Derived {
                rule: "sum of the resistors to ground".into(),
            },
        ),
        parts: tie.parts.clone(),
        pins: Vec::new(),
        nets: vec![tie.to],
        text,
    })
}

/// An LED from the pin to ground, which holds the reset input below its high level
fn led(cx: &Ctx, held: &Level) -> Option<Evidence> {
    let (led, ground) = held.nets.iter().find_map(|net| {
        cx.conduction()
            .edges_at(*net)
            .find(|e| {
                e.element == Element::Diode
                    && e.passes(*net, Mode::Dc)
                    && cx.power().is_ground(e.far(*net))
                    && cx.classes().get(e.part).is_led()
            })
            .map(|e| (e.part, e.far(*net)))
    })?;
    let b = cx.board();
    Some(Evidence {
        parts: vec![led],
        pins: Vec::new(),
        nets: vec![ground],
        text: format!(
            "drives LED {} to {}",
            b.part(led).designator,
            b.net(ground).name
        ),
        fact: (
            format!("{} class", b.part(led).designator),
            cx.classes().get(led).to_string(),
            cx.classes().fact(led).source.clone(),
        ),
    })
}

/// A pin of another part that takes a GPIO's signal and no reset
fn other_use(cx: &Ctx, pin: PinId, held: &Level) -> Option<Evidence> {
    let b = cx.board();
    let pins = cx.pins();
    let (other, use_text, source) = held.others(cx, pin).find_map(|p| {
        let what = pins.get(p)?.what.as_ref()?;
        let text = match what.value {
            PinUse::ChipSelect { .. } => "a chip select",
            PinUse::Direction => "a direction input",
            PinUse::Address => "an address input",
            PinUse::ClockIn => "a clock input",
            PinUse::ClockOut => "a clock output",
            _ => return None,
        };
        Some((p, text, what.source.clone()))
    })?;
    Some(Evidence {
        parts: Vec::new(),
        pins: vec![other],
        nets: Vec::new(),
        text: format!("goes to {}, {use_text}", shown(b, other)),
        fact: (
            format!("{} use", shown(b, other)),
            use_text.to_owned(),
            source,
        ),
    })
}

/// The receive output of a CAN, RS-485 or RS-232 transceiver on a BOOT0 pin: high while the bus is idle
fn receiver(cx: &Ctx, pin: PinId) -> Option<Evidence> {
    let b = cx.board();
    let held = level(cx, b.pin(pin).net?);
    let output = held.others(cx, pin).find(|p| {
        let class = cx.classes().get(b.pin(*p).part);
        matches!(
            class,
            PartClass::Transceiver {
                kind: Some(TransceiverKind::Can | TransceiverKind::Rs485 | TransceiverKind::Rs232)
            }
        ) && cx.pins().drive(*p) == Some(Drive::PushPull)
    })?;
    let source = cx.pins().get(output)?.drive.as_ref()?.source.clone();
    Some(Evidence {
        parts: Vec::new(),
        pins: vec![output],
        nets: Vec::new(),
        text: format!(
            "is driven by the receive output {}, high while the bus is idle",
            shown(b, output)
        ),
        fact: (
            format!("{} drive", shown(b, output)),
            "push-pull output".to_owned(),
            source,
        ),
    })
}

inventory::submit!(Registered(&Mux4));

#[cfg(test)]
mod tests {
    #[test]
    fn reset_and_boot_pins_as_gpio() {
        // PF2 of U1 pulled down as the reset of a hub, PF2 of U2 to a chip select, PF2 of U3 to an LED, PG10 of U4
        // set to its MCO function, PB8 of U5 on a CAN receiver's output. Right or not judged: U6 with a capacitor, a
        // button and a shared reset, U7 whose PF2 is a plain GPIO beside a dedicated NRST
        let found = crate::testing::fingerprints(&super::Mux4, "mux-4_reset_pin_as_gpio");
        assert_eq!(
            found,
            [
                "MUX-4:net /CAN_RX|pin U5.61",
                "MUX-4:net /CLK_OUT|pin U4.7",
                "MUX-4:net /FLASH_CS|pin U2.10",
                "MUX-4:net /HUB_RESET|pin U1.10",
                "MUX-4:net /STATUS|pin U3.10",
            ],
            "{found:?}"
        );
    }
}
