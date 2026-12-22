//! `ANA-26` Signal on an analog switch or mux pin beyond the switch's supply

use super::supply_span::{net_range, span_text, tolerant};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{Board, EcadPinType, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ana26;

static META: CheckMeta = CheckMeta {
    id: "ANA-26",
    category: "ANA",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[Param {
        name: "margin",
        default: 0.3,
        unit: "V",
        doc: "How far a signal may go beyond the switch's supply pins: the usual absolute maximum of a CMOS analog \
              switch is its supply plus or minus 0.3 V",
        choices: &[],
    }],
};

/// Whether a pin name is a switch channel: `COM`, `NO1`, `NC` (normally closed: a no-connect pin is told apart by its
/// type), `S1`, `S2A`, `D`, `DA`, `Y3`, `Z`, `X`, `D+`, `1D-`
fn channel_name(name: &str) -> bool {
    let n: String = name
        .trim_start_matches("~{")
        .trim_end_matches('}')
        .to_uppercase();
    let tail_ok = |t: &str| {
        t.chars().all(|c| c.is_ascii_digit())
            || (t.len() == 1 && t.chars().all(|c| c.is_ascii_alphabetic()))
    };
    if (n.contains('+') || n.contains('-'))
        && n.replace(|c: char| c.is_ascii_digit() || c == '+' || c == '-', "") == "D"
    {
        return true;
    }
    if let Some(t) = n.strip_prefix("COM") {
        return tail_ok(t);
    }
    if let Some(t) = n.strip_prefix("NO").or_else(|| n.strip_prefix("NC")) {
        return tail_ok(t);
    }
    if let Some(t) = n.strip_prefix('S') {
        let digits = t.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let letters = t.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        return (!digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
            && t.len() - digits.len() <= 1)
            || (t.len() - letters.len() == 1
                && !letters.is_empty()
                && letters.chars().all(|c| c.is_ascii_digit()));
    }
    if let Some(t) = n.strip_prefix('D') {
        return tail_ok(t);
    }
    if let Some(t) = n.strip_prefix(['X', 'Y']) {
        return tail_ok(t);
    }
    n == "Z"
}

/// Whether a pin is a supply pin: power input by type, or a supply name
fn supply_pin(b: &Board, pin: PinId) -> bool {
    let p = b.pin(pin);
    if p.etype.get() == Some(&EcadPinType::PowerIn) {
        return true;
    }
    let n = p.name.to_uppercase();
    matches!(
        n.as_str(),
        "VCC" | "VDD" | "V+" | "VSS" | "V-" | "VEE" | "GND" | "VL" | "VPOS" | "VNEG"
    )
}

/// What a switch's description says when its channels take more than its supply: fault-protected or overvoltage
/// tolerant parts, and USB data switches, whose I/O pins are commonly 5.5 V tolerant (TS3USB221A); without the
/// part's absolute maximum such a part is judged below its supply only
const TOLERANT: &[&str] = &[
    "usb",
    "tolerant",
    "fault-protected",
    "fault protected",
    "fault protection",
    "overvoltage",
    "over-voltage",
];

/// What a channel net sees: its own voltage, or one fitted resistor away from a net with one
struct Seen {
    lo: f64,
    hi: f64,
    /// The net the voltage is on
    net: NetId,
    /// The resistor between, when the voltage is one resistor away
    via: Option<PartId>,
    source: Provenance,
}

/// The voltages a channel net sees, on itself and one resistor away (following further waits for NET-10)
fn seen(cx: &Ctx, net: NetId) -> Vec<Seen> {
    if let Some((lo, hi, source)) = net_range(cx, net) {
        return vec![Seen {
            lo,
            hi,
            net,
            via: None,
            source,
        }];
    }
    let b = cx.board();
    let mut out = Vec::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        let pins = &b.part(part).pins;
        if !cx.fitted(part) || !cx.classes().get(part).is_resistor() || pins.len() != 2 {
            continue;
        }
        let Some(far) = pins.iter().find(|q| **q != pin).and_then(|q| b.pin(*q).net) else {
            continue;
        };
        if let Some((lo, hi, source)) = net_range(cx, far) {
            out.push(Seen {
                lo,
                hi,
                net: far,
                via: Some(part),
                source,
            });
        }
    }
    out
}

/// The supply span of a switch: (lowest, highest) supply voltage, with the supply nets; `None` without a rail of a
/// known voltage above ground
fn supply(cx: &Ctx, part: PartId) -> Option<(f64, f64, Vec<NetId>)> {
    let b = cx.board();
    let power = cx.power();
    let mut nets: Vec<NetId> = b
        .part(part)
        .pins
        .iter()
        .filter(|p| supply_pin(b, **p))
        .filter_map(|p| b.pin(*p).net)
        .filter(|n| power.volts(*n).is_some())
        .collect();
    nets.sort();
    nets.dedup();
    let volts: Vec<f64> = nets.iter().filter_map(|n| power.volts(*n)).collect();
    let hi = volts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let lo = volts.iter().copied().fold(f64::INFINITY, f64::min).min(0.0);
    (hi > 0.0).then_some((lo, hi, nets))
}

impl Check for Ana26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted analog switch or multiplexer with a supply of known voltage: a channel pin (COM, NO, NC, S, D,
    /// Y, Z, D+) whose net, or a net one resistor away, carries a voltage beyond the lowest or highest supply by
    /// more than `margin`; a tolerant part (see [`TOLERANT`]) only below its lowest supply
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let margin = cx.param(&META, "margin");
        let mut out = Vec::new();
        for part in cx
            .view()
            .fitted_components()
            .filter(|p| cx.classes().get(*p) == PartClass::AnalogSwitch)
        {
            let Some((lo, hi, supplies)) = supply(cx, part) else {
                continue;
            };
            let mut by_net: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
            for pin in &b.part(part).pins {
                let p = b.pin(*pin);
                let kind = p.etype.get().copied();
                let control = matches!(
                    kind,
                    Some(
                        EcadPinType::Input
                            | EcadPinType::Output
                            | EcadPinType::PowerIn
                            | EcadPinType::PowerOut
                            | EcadPinType::NoConnect
                    )
                );
                if let Some(net) = p
                    .net
                    .filter(|_| !control && !p.no_connect && channel_name(&p.name))
                {
                    by_net.entry(net).or_default().push(*pin);
                }
            }
            let tolerant = tolerant(b, part, TOLERANT);
            let u = &b.part(part).designator;
            let supply_text = format!("{} ({})", span_text(lo, hi), net_names(cx, &supplies));
            for (net, pins) in by_net {
                for s in seen(cx, net) {
                    let over = !tolerant && s.hi > hi + margin;
                    let under = s.lo < lo - margin;
                    if !over && !under {
                        continue;
                    }
                    let way = match s.via {
                        Some(r) => format!(
                            " through {} from {}",
                            designators(cx, [r]),
                            b.net(s.net).name
                        ),
                        None => String::new(),
                    };
                    let harm = match (over, under) {
                        (true, true) => {
                            "its ESD diodes to both supplies conduct, back-power the rails and let the signal leak into \
                             the other channels"
                        }
                        (true, false) => {
                            "its ESD diode to the positive supply conducts, back-powers that rail and lets the signal \
                             leak into the other channels"
                        }
                        _ => {
                            "its ESD diode to the negative supply conducts and the switch leaks into the other channels \
                             or latches up"
                        }
                    };
                    let mut f = cx
                        .finding(&META)
                        .part(part)
                        .pins(pins.iter().copied())
                        .net(net)
                        .related_nets(supplies.iter().copied())
                        .message(format!(
                            "{} sees {}{way}, beyond {u}'s supply {supply_text}: {harm}",
                            pin_list(cx, &pins),
                            span_text(s.lo, s.hi),
                        ))
                        .fact(
                            format!("voltage of {}", b.net(s.net).name),
                            span_text(s.lo, s.hi),
                            s.source.clone(),
                        )
                        .fact(
                            "margin",
                            format_si(margin, Unit::Volt),
                            cx.param_source(&META, "margin"),
                        )
                        .fix(
                            "keep the signal within the switch's supply: a fault-protected switch, supplies that span \
                             the signal, or a clamp or divider before the switch",
                        );
                    if let Some(r) = s.via {
                        f = f.related_parts([r]).related_nets([s.net]);
                    }
                    out.push(f.build());
                }
            }
        }
        out
    }
}

/// `+3V3, GND`: nets by name
fn net_names(cx: &Ctx, nets: &[NetId]) -> String {
    let names: Vec<&str> = nets
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    names.join(", ")
}

inventory::submit!(Registered(&Ana26));

#[cfg(test)]
mod tests {
    use super::channel_name;

    #[test]
    fn channel_names() {
        for n in [
            "COM", "COM1", "NO", "NO2", "NC", "NC1", "S1", "S2A", "SA1", "D", "DA", "D1", "Y3",
            "Z", "X", "D+", "1D-", "D2+",
        ] {
            assert!(channel_name(n), "{n}");
        }
        for n in ["S", "SEL", "EN", "IN1", "VDD", "A0", "OE", "~{OE}"] {
            assert!(!channel_name(n), "{n}");
        }
    }

    #[test]
    fn switch_supply() {
        // U1 NO through R1 from +12V and NC on -12V, U2 COM on FAULT (-20 to 20 V) and NC through R3 from INJ (7 V),
        // U4 (USB switch) 1D- on -12V; U1 COM on MEAS, U2 NO, U3 (+-15 V supply), U4 D+ through R5 from +5V (5.5 V
        // tolerant) and U5 (supply of unknown voltage) quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Ana26, "ana-26_switch_supply"),
            [
                "ANA-26:net -12V|part U1|pin U1.6",
                "ANA-26:net -12V|part U4|pin U4.8",
                "ANA-26:net /FAULT|part U2|pin U2.4",
                "ANA-26:net /NC_2|part U2|pin U2.6",
                "ANA-26:net /NO_1|part U1|pin U1.5"
            ]
        );
    }
}
