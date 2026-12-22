//! `SER-20` RS-232 levels straight into MCU pins

use super::uart_links::can_be_a_link;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser20;

static META: CheckMeta = CheckMeta {
    id: "SER-20",
    category: "SER",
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
    params: &[Param {
        name: "protecting_resistor",
        default: 10e3,
        unit: "ohm",
        doc: "the least series resistance that counts as protection of the MCU's pin, as in a receiver without a transceiver",
        choices: &[],
    }],
};

/// The data pins of an RS-232 port on a DE-9
const DE9_DATA: [&str; 2] = ["2", "3"];

/// Why a connector counts as an RS-232 port
#[derive(Clone, Copy, PartialEq, Eq)]
enum Port {
    /// Its value or symbol says RS-232
    Named,
    /// A 9-pin D-sub, which other interfaces use too
    De9,
}

/// A contact of the connector wired to an MCU's pin
struct Wire {
    contact: PinId,
    mcu_pin: PinId,
    nets: Vec<NetId>,
    parts: Vec<PartId>,
}

impl Check for Ser20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connectors that say RS-232, and the 9-pin D-subs whose pins 2 and 3 go to pins of one MCU that can be the TX
    /// and RX of one UART: contacts wired to the MCU directly or over resistors, ferrites, fuses and ties. A series
    /// resistor large enough to protect the pin, one with a clamp diode behind it, and a connector that says TTL or
    /// CMOS are left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for connector in cx.view().fitted_components() {
            if !cx.classes().get(connector).is_connector() {
                continue;
            }
            let Some(port) = port(cx, connector) else {
                continue;
            };
            let mut by_mcu: BTreeMap<PartId, Vec<Wire>> = BTreeMap::new();
            for contact in &b.part(connector).pins {
                if port == Port::De9 && !DE9_DATA.contains(&b.pin(*contact).number.as_str()) {
                    continue;
                }
                for wire in wires(cx, *contact) {
                    let mcu = b.pin(wire.mcu_pin).part;
                    by_mcu.entry(mcu).or_default().push(wire);
                }
            }
            for (mcu, wires) in by_mcu {
                if port == Port::Named || is_uart(cx, &wires) {
                    out.push(finding(cx, connector, mcu, port, &wires));
                }
            }
        }
        out
    }
}

/// The words of the connector's value, symbol and footprint, upper case
fn words(cx: &Ctx, part: PartId) -> Vec<String> {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        p.lib_id.as_str(),
        cx.view().value_text(part).unwrap_or(""),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
        p.field("Footprint").unwrap_or(""),
    ]
    .iter()
    .flat_map(|text| text.split(|c: char| !c.is_ascii_alphanumeric()))
    .filter(|w| !w.is_empty())
    .map(str::to_uppercase)
    .collect()
}

/// What kind of RS-232 port a connector's words make it; none for one that states logic levels
fn port(cx: &Ctx, connector: PartId) -> Option<Port> {
    port_of(&words(cx, connector))
}

/// Whether a connector is a 9-pin D-sub that does not say RS-232
pub(super) fn is_de9(cx: &Ctx, connector: PartId) -> bool {
    port(cx, connector) == Some(Port::De9)
}

fn port_of(words: &[String]) -> Option<Port> {
    let has = |sequence: &[&str]| {
        words
            .windows(sequence.len())
            .any(|w| w.iter().zip(sequence).all(|(a, b)| a == b))
    };
    // `DE9`, `DE9M`, not `DE90`
    let starts = |prefix: &str| {
        words.iter().any(|w| {
            w.strip_prefix(prefix)
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
        })
    };
    if words
        .iter()
        .any(|w| w.contains("TTL") || w.contains("CMOS"))
    {
        return None;
    }
    let named = ["RS232", "EIA232", "TIA232"].iter().any(|p| starts(p))
        || ["RS", "EIA", "TIA"].iter().any(|p| has(&[*p, "232"]));
    if named {
        return Some(Port::Named);
    }
    let de9 = ["DE9", "DB9", "DSUB9", "SUBD9"].iter().any(|p| starts(p))
        || has(&["DE", "9"])
        || has(&["DB", "9"])
        || has(&["DSUB", "9"])
        || has(&["D", "SUB", "9"])
        || has(&["9", "PIN", "D", "SUB"])
        || has(&["9", "PIN", "DSUB"]);
    de9.then_some(Port::De9)
}

/// The MCU pins a contact is wired to over parts that let RS-232 levels through
fn wires(cx: &Ctx, contact: PinId) -> Vec<Wire> {
    let b = cx.board();
    let power = cx.power();
    let graph = cx.conduction();
    let Some(start) = b.pin(contact).net.filter(|n| !power.is_power_net(*n)) else {
        return Vec::new();
    };
    // Each way's nets, parts and resistance
    let mut ways: Vec<(Vec<NetId>, Vec<PartId>, f64)> = vec![(vec![start], Vec::new(), 0.0)];
    for path in graph.reach(power, start, Mode::Dc, Limits::default()) {
        let passes = path.edges.iter().all(|i| {
            matches!(
                graph.edges[*i].element,
                Element::Resistor(_)
                    | Element::Inductor
                    | Element::Ferrite
                    | Element::Short
                    | Element::Fuse
            )
        });
        let Some(ohms) = path
            .ohms
            .filter(|_| passes && !power.is_power_net(path.end))
        else {
            continue;
        };
        let mut nets = vec![start];
        let mut at = start;
        for i in &path.edges {
            at = graph.edges[*i].far(at);
            nets.push(at);
        }
        ways.push((nets, graph.parts(&path).collect(), ohms));
    }
    let protecting = cx.param(&META, "protecting_resistor");
    let mut out = Vec::new();
    for (nets, parts, ohms) in ways {
        if ohms >= protecting || ohms > 0.0 && nets.iter().any(|n| is_clamped(cx, *n)) {
            continue;
        }
        let Some(end) = nets.last() else { continue };
        let mcu_pins = net_pins(b, *end).filter(|p| {
            let part = b.pin(*p).part;
            cx.fitted(part) && cx.classes().get(part).is_programmable()
        });
        out.extend(mcu_pins.map(|mcu_pin| Wire {
            contact,
            mcu_pin,
            nets: nets.clone(),
            parts: parts.clone(),
        }));
    }
    out
}

/// Whether a diode or Zener diode ties the net to a rail or ground; a TVS stands off more than an MCU's pin does
fn is_clamped(cx: &Ctx, net: NetId) -> bool {
    cx.conduction().edges_at(net).any(|e| {
        matches!(e.element, Element::Diode | Element::Zener) && cx.power().is_power_net(e.far(net))
    })
}

/// Whether both data pins of a DE-9 go to pins that can be the two ends of one UART
fn is_uart(cx: &Ctx, wires: &[Wire]) -> bool {
    let b = cx.board();
    let of = |number: &'static str| {
        wires
            .iter()
            .filter(move |w| b.pin(w.contact).number == number)
    };
    let [two, three] = DE9_DATA;
    of(two).any(|x| of(three).any(|y| can_be_a_link(cx, x.mcu_pin, y.mcu_pin)))
}

fn finding(cx: &Ctx, connector: PartId, mcu: PartId, port: Port, wires: &[Wire]) -> Finding {
    let reference = &cx.board().part(connector).designator;
    let pins = |of: fn(&Wire) -> PinId| -> Vec<PinId> {
        let set: BTreeSet<PinId> = wires.iter().map(of).collect();
        set.into_iter().collect()
    };
    let (contacts, mcu_pins) = (pins(|w| w.contact), pins(|w| w.mcu_pin));
    let verb = if contacts.len() == 1 { "goes" } else { "go" };
    let (value, source) = match port {
        Port::Named => (
            "RS-232",
            Provenance::Derived {
                rule: "the connector's value or symbol says RS-232".into(),
            },
        ),
        Port::De9 => (
            "a DE-9 with a UART on pins 2 and 3",
            Provenance::Assumed {
                rule: "a DE-9 with a UART is an RS-232 port".into(),
            },
        ),
    };
    cx.finding(&META)
        .parts([connector, mcu])
        .related_pins(contacts.iter().chain(&mcu_pins).copied())
        .related_nets(wires.iter().flat_map(|w| w.nets.iter().copied()))
        .related_parts(wires.iter().flat_map(|w| w.parts.iter().copied()))
        .message(format!(
            "RS-232 port {reference}: {} {verb} to {} without a transceiver; its levels go below ground and above the supply of the pins, and are inverted",
            pin_list(cx, &contacts),
            pin_list(cx, &mcu_pins),
        ))
        .fact(format!("{reference} port"), value, source)
        .fix("an RS-232 transceiver between the connector and the MCU, or a connector no serial cable fits, marked as TTL")
        .build()
}

inventory::submit!(Registered(&Ser20));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_without_a_transceiver() {
        // J1 is a DE-9 behind 1 kΩ, J3 a terminal block marked RS-232. Right: J2 behind a transceiver, J4 a DE-9 with
        // no UART, J5 marked TTL, J6 behind 22 kΩ
        let found = crate::testing::fingerprints(&Ser20, "ser-20_rs232_into_mcu");
        assert_eq!(
            found,
            ["SER-20:part J1|part U1", "SER-20:part J3|part U1"],
            "{found:?}"
        );
    }

    #[test]
    fn connector_words() {
        let port = |text: &str| {
            let words: Vec<String> = text
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(str::to_uppercase)
                .collect();
            port_of(&words)
        };
        for text in [
            "DE9_Plug",
            "D-SUB 9, female",
            "9-pin D-SUB connector",
            "DB-9",
        ] {
            assert!(port(text) == Some(Port::De9), "{text}");
        }
        for text in ["RS-232", "DE9 RS232", "Conn_01x03 EIA-232"] {
            assert!(port(text) == Some(Port::Named), "{text}");
        }
        for text in ["Conn_01x09", "RS232 TTL", "DB90", "RS-485"] {
            assert!(port(text).is_none(), "{text}");
        }
    }
}
