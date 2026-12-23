//! `BKF-9` Connector pins through which a device with its own supply feeds this board while it is off

use super::bkf_1::OFF_CURRENT_MAX;
use super::bkf_10::carries_supply;
use super::bkf_clamps::{Unpowered, diode_current, supply, unpowered};
use super::bkf_lines::pins_text;
use crate::dbg::debug_pins::{DebugLine, DebugPort};
use crate::dbg::{pin_reach, programmable};
use crate::lvl::level_links::Network;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf9;

static META: CheckMeta = CheckMeta {
    id: "BKF-9",
    category: "BKF",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        OFF_CURRENT_MAX,
        Param {
            name: "signals_min",
            default: 2.0,
            unit: "",
            doc: "the fewest signal nets on a connector that a device with its own supply is assumed behind; one signal beside ground may be a button or a sensor contact",
            choices: &[],
        },
        Param {
            name: "reference_ohms_max",
            default: 4700.0,
            unit: "Ω",
            doc: "the largest resistor from a rail to a contact with no other use that counts as a supply or a reference voltage for the device on the connector",
            choices: &[],
        },
    ],
};

/// What a contact's current passes on its way into a rail
enum Through {
    /// The clamp diode of an IC's pin
    Clamp(PinId),
    /// A diode or a transistor's body diode
    Diode(PartId),
}

/// The way from a contact into a rail of this board
struct Way {
    contact: PinId,
    through: Through,
    rail: NetId,
    volts: f64,
    ohms: f64,
    /// What says that there is a diode
    source: Provenance,
}

impl Way {
    fn amps(&self) -> f64 {
        diode_current(self.volts, self.ohms)
    }
}

impl Check for Bkf9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connectors without a contact on a rail, so that the device behind them has a supply of its own: the ways
    /// from their signal contacts through resistors into a rail, by the clamp diode of an input, a diode or a body
    /// diode. One finding for each connector, a warning: no source states that the device has a supply of its own.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let limit = cx.param(&META, OFF_CURRENT_MAX.name);
        let signals_min = cx.param(&META, "signals_min");
        let debug = debug_connectors(cx);
        let mut out = Vec::new();
        for connector in cx.view().fitted_components() {
            let PartClass::Connector { kind } = cx.classes().get(connector) else {
                continue;
            };
            // A card has no supply but the socket's
            if kind == Some(ConnectorKind::Card) {
                continue;
            }
            let mut contacts: BTreeMap<NetId, PinId> = BTreeMap::new();
            for pin in &b.part(connector).pins {
                if let Some(net) = b.pin(*pin).net
                    && !cx.power().is_power_net(net)
                    && net_degree(b, net) > 1
                {
                    contacts.entry(net).or_insert(*pin);
                }
            }
            if (contacts.len() as f64) < signals_min
                || carries_supply(cx, connector, &BTreeSet::new())
                || contacts.keys().any(|net| is_reference(cx, connector, *net))
            {
                continue;
            }
            let debug = debug.contains(&connector);
            let ways: Vec<Way> = contacts
                .iter()
                .filter_map(|(net, pin)| Some((*pin, Network::around(cx, *net)?, *net)))
                // A probe only pulls a reset low
                .filter(|(_, network, _)| !(debug && resets(cx, network)))
                .flat_map(|(pin, network, net)| ways(cx, &network, net, pin))
                .filter(|way| way.amps() > limit)
                .collect();
            if !ways.is_empty() {
                out.push(finding(cx, connector, debug, &ways));
            }
        }
        out
    }
}

/// Whether a rail feeds `net` through a resistor and nothing else uses the net: a supply or a reference voltage for the
/// device on the connector, such as VTref of a debug probe, whose outputs follow it. A signal with a pull-up has
/// another part on it, or a resistor that leads on.
fn is_reference(cx: &Ctx, connector: PartId, net: NetId) -> bool {
    let b = cx.board();
    let ohms_max = cx.param(&META, "reference_ohms_max");
    let unused = net_pins(b, net).all(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        part == connector
            || !cx.fitted(part)
            || class == PartClass::TestPoint
            || class.is_resistor()
            || class.is_capacitor()
            || class.is_diode()
    });
    let mut fed = false;
    for edge in cx.conduction().edges_at(net) {
        if let Element::Resistor(ohms) = edge.element {
            let far = edge.far(net);
            if !cx.power().is_power_net(far) {
                return false;
            }
            fed |= cx.power().is_rail(far) && ohms.is_some_and(|ohms| ohms <= ohms_max);
        }
    }
    unused && fed
}

/// The connectors that carry the data and the clock line of a part's debug port
fn debug_connectors(cx: &Ctx) -> BTreeSet<PartId> {
    let b = cx.board();
    let mut out = BTreeSet::new();
    for target in programmable(cx) {
        let Some(port) = DebugPort::of(cx, target) else {
            continue;
        };
        let carries = |line: DebugLine| -> BTreeSet<PartId> {
            port.of_line(line)
                .flat_map(|pin| pin_reach(cx, pin))
                .map(|reach| b.pin(reach.pin).part)
                .filter(|part| cx.classes().get(*part).is_connector())
                .collect()
        };
        out.extend(carries(DebugLine::Data).intersection(&carries(DebugLine::Clock)));
    }
    out
}

/// Whether a reset input is on the network
fn resets(cx: &Ctx, network: &Network) -> bool {
    let b = cx.board();
    network
        .nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .any(|pin| {
            matches!(cx.pins().what(pin), Some(PinUse::Reset { .. }))
                || cx.mcu_pins().at_reset(pin).contains(&ResetRole::Reset)
                || functions(&b.pin(pin).name)
                    .iter()
                    .any(|f| f.function == PinFunction::Reset)
        })
}

/// The ways from a contact on `net` into the rails, with every rail of the board at 0 V
fn ways(cx: &Ctx, network: &Network, net: NetId, contact: PinId) -> Vec<Way> {
    let b = cx.board();
    // The high level of a device that suits the pin is that of the pin's rail
    let level = |at: NetId, rail: NetId| {
        let high = cx.power_tree().volts(rail)?;
        network.level_with(cx, Some((net, high)), at, &|_| Some(0.0))
    };
    let mut out = Vec::new();
    for &at in &network.nets {
        for pin in net_pins(b, at) {
            if matches!(
                cx.pins().drive(pin),
                Some(Drive::PushPull | Drive::Tristate)
            ) {
                continue;
            }
            let Some(rail) = supply(cx, pin).map(|fact| fact.value) else {
                continue;
            };
            let Some((volts, ohms)) = level(at, rail) else {
                continue;
            };
            if let Some(diode) = unpowered(cx, pin, volts)
                && diode.value == Unpowered::Clamps
            {
                out.push(Way {
                    contact,
                    through: Through::Clamp(pin),
                    rail,
                    volts,
                    ohms,
                    source: diode.source,
                });
            }
        }
        for edge in cx.conduction().edges_at(at) {
            let forward = matches!(edge.element, Element::Diode | Element::BodyDiode)
                && edge.a == at
                && cx.power().is_rail(edge.b);
            if !forward {
                continue;
            }
            if let Some((volts, ohms)) = level(at, edge.b) {
                out.push(Way {
                    contact,
                    through: Through::Diode(edge.part),
                    rail: edge.b,
                    volts,
                    ohms,
                    source: Provenance::Derived {
                        rule: "the diode's direction in the schematic".to_owned(),
                    },
                });
            }
        }
    }
    out
}

fn finding(cx: &Ctx, connector: PartId, debug: bool, ways: &[Way]) -> Finding {
    let b = cx.board();
    let mut pins: BTreeSet<PinId> = BTreeSet::new();
    let mut diodes: BTreeSet<PartId> = BTreeSet::new();
    let mut rails: BTreeSet<NetId> = BTreeSet::new();
    for way in ways {
        rails.insert(way.rail);
        match way.through {
            Through::Clamp(pin) => {
                pins.insert(pin);
            }
            Through::Diode(part) => {
                diodes.insert(part);
            }
        }
    }
    let contacts: BTreeSet<PinId> = ways.iter().map(|way| way.contact).collect();
    let mut through = Vec::new();
    if !pins.is_empty() {
        through.push(format!(
            "the clamp diodes of {}",
            pins_text(cx, pins.iter().copied())
        ));
    }
    if !diodes.is_empty() {
        through.push(format!(
            "the diodes of {}",
            designators(cx, diodes.iter().copied())
        ));
    }
    let rail_names: Vec<&str> = rails.iter().map(|net| b.net(*net).name.as_str()).collect();
    let who = designators(cx, [connector]);
    let amps = ways.iter().map(Way::amps).fold(0.0, f64::max);
    let current = if amps.is_finite() {
        format!("up to {} a line", format_si(amps, Unit::Ampere))
    } else {
        "with no resistor in the way".to_owned()
    };
    let why = if debug {
        format!(
            "{who} carries a debug port without a reference voltage, so a probe cannot tell that this board is off"
        )
    } else {
        format!("{who} carries no supply, so the device on it has one of its own")
    };
    let fix = if debug {
        "a contact on the supply of the debug pins (VTref), so that the probe's outputs follow it"
    } else {
        "inputs that stand a voltage without supply (Ioff), larger series resistors, or pull-up switches of two transistors back to back"
    };
    let mut f = cx
        .finding(&META)
        .severity(Severity::Warning)
        .part(connector)
        .related_pins(contacts.iter().copied())
        .related_pins(pins.iter().copied())
        .related_parts(pins.iter().map(|pin| b.pin(*pin).part))
        .related_parts(diodes.iter().copied())
        .related_nets(rails.iter().copied())
        .message(format!(
            "{why}: while this board is off, a high level on {} feeds {} through {}, {current}",
            pins_text(cx, contacts.iter().copied()),
            and_list(&rail_names),
            and_list(&through),
        ))
        .fact(
            format!("supply behind {who}"),
            "its own",
            Provenance::Assumed {
                rule: "a device on a connector without a supply contact has a supply of its own"
                    .to_owned(),
            },
        );
    for way in ways {
        let name = match way.through {
            Through::Clamp(pin) => b.pin_name(pin),
            Through::Diode(part) => b.part(part).designator.clone(),
        };
        f = f
            .fact(
                format!("{name} diode"),
                format!("to {}", b.net(way.rail).name),
                way.source.clone(),
            )
            .input(format!("{name}.volts"), way.volts)
            .input(format!("{name}.ohms"), way.ohms);
    }
    f.fact(
        OFF_CURRENT_MAX.name,
        format_si(cx.param(&META, OFF_CURRENT_MAX.name), Unit::Ampere),
        cx.param_source(&META, OFF_CURRENT_MAX.name),
    )
    .fix(fix)
    .build()
}

inventory::submit!(Registered(&Bkf9));

#[cfg(test)]
mod tests {
    use crate::meta::Severity;
    use crate::testing::{fingerprints, report_with, with_project};

    const SCHEMATIC: &str = "bkf-9_driven_while_off";

    #[test]
    fn contacts_into_rails() {
        // J2 leads to an op-amp input behind 1 kΩ, with a pull-up on the contact, and to a pull-up MOSFET behind
        // 10 kΩ. J8 is a debug connector without a reference voltage. Right: J3 (carries a rail), J4 (behind 100 kΩ),
        // J5 (Ioff inputs), J6 (one signal beside ground, such as a button), J7 (a debug connector with a rail behind
        // 49.9 Ω)
        let found = fingerprints(&super::Bkf9, SCHEMATIC);
        assert_eq!(found, ["BKF-9:part J2", "BKF-9:part J8"], "{found:?}");
    }

    #[test]
    fn warnings_without_resets() {
        let report = report_with(&super::Bkf9, SCHEMATIC, &with_project(SCHEMATIC));
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.severity == Severity::Warning),
            "{:?}",
            report.findings
        );
        let debug = report
            .findings
            .iter()
            .find(|f| f.message.starts_with("J8 "))
            .expect("J8 is found");
        assert!(debug.message.contains("SWDIO"), "{}", debug.message);
        assert!(!debug.message.contains("NRST"), "{}", debug.message);
    }
}
