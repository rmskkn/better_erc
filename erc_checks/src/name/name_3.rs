//! `NAME-3` Power net names without voltage when it's clearly fixed

use super::named_nets;
use crate::meta::*;
use crate::usb::usb_vbus::cc_pulls;
use crate::usb::{cc_path, connected, pin};
use crate::{Ctx, Finding};
use erc_analysis::connector::{TypeCPin, is_plug};
use erc_analysis::graph::net_pins;
use erc_analysis::power::name_voltage;
use erc_analysis::power_tree::VoltageBy;
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Name3;

static META: CheckMeta = CheckMeta {
    id: "NAME-3",
    category: "NAME",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "digits_tolerance",
            default: 0.05,
            unit: "",
            doc: "how far digits in a name (`VDD33`) may be from the voltage and still state it, as a fraction of it",
            choices: &[],
        },
        Param {
            name: "rd",
            default: 5100.0,
            unit: "ohm",
            doc: "the sink termination Rd of a Type-C port without power delivery",
            choices: &[],
        },
        Param {
            name: "rd_tolerance",
            default: 0.2,
            unit: "",
            doc: "how far a CC pull-down may be from `rd` and still be an Rd, as a fraction",
            choices: &[],
        },
    ],
};

/// VBUS of a port that nothing negotiates another voltage for
const USB_VOLTS: f64 = 5.0;

/// The one voltage of a rail and what fixes it
struct Fixed {
    volts: f64,
    by: PartId,
    /// `U1 makes it`, `J1 is a USB port without power delivery`
    why: String,
    source: Provenance,
}

impl Check for Name3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The named nets that a regulator of known output makes, or that the VBUS contacts of a USB port without power
    /// delivery are on, and whose name states no voltage. A voltage in the project file is known to every check, so
    /// such a net is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        named_nets(cx)
            .filter(|n| name_voltage(&cx.board().net(*n).name, false).is_none())
            .filter_map(|net| {
                let fixed = regulated(cx, net).or_else(|| usb(cx, net))?;
                (!digits_state(cx, net, fixed.volts)).then(|| unsaid(cx, net, &fixed))
            })
            .collect()
    }
}

/// The voltage of a rail that a regulator's own output or its divider fixes
fn regulated(cx: &Ctx, net: NetId) -> Option<Fixed> {
    let fact = cx.power_tree().voltage(net)?;
    let (span, by) = fact.value;
    let (VoltageBy::FixedOutput(part) | VoltageBy::Divider(part)) = by else {
        return None;
    };
    Some(Fixed {
        volts: span.nominal,
        by: part,
        why: format!("{} makes it", cx.board().part(part).designator),
        source: fact.source.clone(),
    })
}

/// The 5 V of a net that VBUS of a USB port without power delivery is on, unless something states its voltage
fn usb(cx: &Ctx, net: NetId) -> Option<Fixed> {
    if cx.power().is_ground(net) || cx.power_tree().voltages.contains_key(&net) {
        return None;
    }
    let b = cx.board();
    let port = net_pins(b, net)
        .map(|p| b.pin(p))
        .filter(|p| cx.fitted(p.part) && p.name.to_uppercase().starts_with("VBUS"))
        .map(|p| p.part)
        .find(|p| five_volts_only(cx, *p))?;
    Some(Fixed {
        volts: USB_VOLTS,
        by: port,
        why: format!(
            "{} is a USB port without power delivery",
            b.part(port).designator
        ),
        source: Provenance::Derived {
            rule: "VBUS without a power delivery controller".into(),
        },
    })
}

/// Whether a connector is a USB device port that only ever gets 5 V: USB-B and micro USB, and a Type-C port with
/// nothing but Rd on its CC contacts
fn five_volts_only(cx: &Ctx, part: PartId) -> bool {
    match cx.classes().get(part) {
        PartClass::Connector {
            kind: Some(ConnectorKind::UsbB | ConnectorKind::UsbMicro),
        } => true,
        PartClass::Connector {
            kind: Some(ConnectorKind::UsbC),
        } => only_rd(cx, part),
        _ => false,
    }
}

/// Whether every CC contact of a Type-C connector ends on an Rd, with no pull-up and no IC on the line
fn only_rd(cx: &Ctx, connector: PartId) -> bool {
    let b = cx.board();
    let roles: &[TypeCPin] = if is_plug(b, connector) {
        &[TypeCPin::Cc1]
    } else {
        &[TypeCPin::Cc1, TypeCPin::Cc2]
    };
    let mut lines: BTreeSet<NetId> = BTreeSet::new();
    for role in roles {
        let Some(net) = pin(cx, connector, *role).and_then(|p| connected(cx, p)) else {
            return false;
        };
        lines.extend(cc_path(cx, net));
    }
    let controlled = lines
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .map(|p| b.pin(p).part)
        .any(|p| cx.fitted(p) && p != connector && !is_passive(cx.classes().get(p)));
    if controlled {
        return false;
    }
    let (rd, tolerance) = (cx.param(&META, "rd"), cx.param(&META, "rd_tolerance"));
    let pulls = cc_pulls(cx, connector);
    pulls.up.is_empty()
        && pulls.down.len() >= roles.len()
        && pulls
            .down
            .values()
            .all(|r| r.is_some_and(|r| (r - rd).abs() <= rd * tolerance))
}

/// Whether a part on a CC line negotiates nothing
fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_dc_tie()
        || matches!(class, PartClass::Diode { .. } | PartClass::TestPoint)
}

/// Whether the digits of a name spell the voltage in a form the power name grammar does not read: `VDD33` for
/// 3.3 V, `VCC5` for 5 V
fn digits_state(cx: &Ctx, net: NetId, volts: f64) -> bool {
    let name = &cx.board().net(net).name;
    let leaf = name.rsplit('/').next().unwrap_or(name);
    spells(leaf, volts.abs(), cx.param(&META, "digits_tolerance"))
}

/// Whether some group of digits, with the decimal point at any place in it, is the voltage within the tolerance
fn spells(name: &str, volts: f64, tolerance: f64) -> bool {
    name.split(|c: char| !c.is_ascii_digit())
        .filter_map(|group| Some((group.parse::<f64>().ok()?, group.len())))
        .any(|(number, digits)| {
            std::iter::successors(Some(number), |n| Some(n / 10.0))
                .take(digits)
                .any(|n| (n - volts).abs() <= tolerance * volts)
        })
}

fn unsaid(cx: &Ctx, net: NetId, fixed: &Fixed) -> Finding {
    let name = &cx.board().net(net).name;
    let volts = format_si(fixed.volts, Unit::Volt);
    cx.finding(&META)
        .net(net)
        .part(fixed.by)
        .message(format!(
            "{name} is always {volts} ({}), but its name does not say so",
            fixed.why
        ))
        .fact(format!("{name} voltage"), &volts, fixed.source.clone())
        .fix("the voltage in the name, as in `+3V3_MCU` or `VBUS_5V0`")
        .build()
}

inventory::submit!(Registered(&Name3));

#[cfg(test)]
mod tests {
    #[test]
    fn fixed_rails_without_a_voltage() {
        // U1's fixed output, U3's divider, the VBUS of J2 with only Rd on CC. Right or not judged: U2 on +3V3, U4 on
        // VDD18, U5's rail with its voltage in the project file, J3 with an IC on CC, J4 on +5V0_USB
        let found = crate::testing::fingerprints(&super::Name3, "name-3_unnamed_voltage");
        assert_eq!(
            found,
            [
                "NAME-3:net VBUS|part J2",
                "NAME-3:net VCORE|part U3",
                "NAME-3:net VDD_MCU|part U1"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn digits_that_state_a_voltage() {
        let spells = |name, volts| super::spells(name, volts, 0.05);
        assert!(spells("VDD33", 3.318));
        assert!(spells("VCC5", 5.0));
        assert!(spells("V12IN", 12.0));
        assert!(!spells("VDD1", 3.3));
        assert!(!spells("VDD_MCU", 3.3));
    }
}
