//! `HS-13` HDMI source: +5 V, the DDC lines and hot plug detect

use super::hs_hdmi::{HdmiContact, hdmi_contact, is_hdmi_connector};
use super::hs_lines::{Line, LinePull};
use super::pair_links::{MAX_HOPS, line_paths};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::{and_list, designators};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::{EcadPinType, NetId, NetKind, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs13;

static META: CheckMeta = CheckMeta {
    id: "HS-13",
    category: "HS",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinThresholds,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        MAX_HOPS,
        Param {
            name: "supply_min",
            default: 4.5,
            unit: "V",
            doc: "the lowest nominal voltage of a rail that counts as 5 V, at the +5V contact and for the DDC pull-ups",
            choices: &[],
        },
        Param {
            name: "supply_max",
            default: 5.5,
            unit: "V",
            doc: "the highest nominal voltage of a rail at the +5V contact",
            choices: &[],
        },
        Param {
            name: "series_max",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistor that can feed the +5V contact",
            choices: &[],
        },
    ],
};

/// What is wrong with a DDC line on the connector's side
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ddc {
    /// Pulled up to a rail below 5 V only
    LowPull,
    /// Pulled up above what an IC's pin on it takes
    Overvoltage,
    NoPull,
}

/// The faulty DDC lines of a connector with one fault
#[derive(Default)]
struct DdcLines {
    contacts: Vec<PinId>,
    nets: BTreeSet<NetId>,
    pulls: BTreeSet<LinePull>,
    /// The IC pins that see too much, each with its limit in volts and where that is from
    over: Vec<(PinId, f64, Provenance)>,
}

impl Check for Hs13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// HDMI connectors with a TMDS pair that a transmitter on the board drives, by the contacts' names
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if is_hdmi_connector(cx, part) && is_source(cx, part) {
                out.extend(supply(cx, part));
                out.extend(ddc(cx, part));
                out.extend(hot_plug(cx, part));
            }
        }
        out
    }
}

fn contacts(cx: &Ctx, connector: PartId, wanted: HdmiContact) -> Vec<PinId> {
    cx.board()
        .part(connector)
        .pins
        .iter()
        .copied()
        .filter(|p| hdmi_contact(cx, *p) == Some(wanted))
        .collect()
}

/// Whether a transmitter drives a TMDS contact: a pin named TX, an output named for TMDS or HDMI, or an MCU's pin
fn is_source(cx: &Ctx, connector: PartId) -> bool {
    let b = cx.board();
    let max_hops = cx.param(&META, "max_hops") as usize;
    contacts(cx, connector, HdmiContact::Tmds)
        .into_iter()
        .filter_map(|p| connected(cx, p))
        .flat_map(|net| line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops))
        .flat_map(|path| net_pins(b, path.end))
        .any(|pin| {
            let p = b.pin(pin);
            let class = cx.classes().get(p.part);
            if class.is_connector() || !cx.fitted(p.part) {
                return false;
            }
            let name = p.name.to_uppercase();
            let word = |start: &str| {
                name.split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|w| w.starts_with(start))
            };
            let output = matches!(p.etype.get(), Some(EcadPinType::Output));
            let sends = word("TX") || (output && (word("TMDS") || word("HDMI")));
            !word("RX") && (sends || matches!(class, PartClass::Mcu | PartClass::Soc))
        })
}

/// A +5V contact left open, fed by nothing, or on a rail that is not 5 V
fn supply(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let pins = contacts(cx, connector, HdmiContact::Supply);
    let &first = pins.first()?;
    let finding = |message: String| {
        cx.finding(&META)
            .part(connector)
            .pin(first)
            .message(message)
            .fix("feed the contact with 5 V over a current limiter that blocks reverse current")
    };
    let nets: BTreeSet<NetId> = pins.iter().filter_map(|p| connected(cx, *p)).collect();
    let name = shown(b, first);
    let Some(&net) = nets.first() else {
        return Some(
            finding(format!(
                "HDMI source without +5 V: {name} is not connected, and the display's EDID and hot plug answer run from it"
            ))
            .build(),
        );
    };
    if !nets.iter().any(|n| is_fed(cx, connector, *n)) {
        return Some(
            finding(format!(
                "HDMI source without +5 V: nothing on {} feeds {name}, and the display's EDID and hot plug answer run from it",
                b.net(net).name
            ))
            .related_nets([net])
            .build(),
        );
    }
    let stated = cx.power_tree().voltage(net)?;
    let volts = stated.value.0.nominal;
    let fits = (cx.param(&META, "supply_min")..=cx.param(&META, "supply_max")).contains(&volts);
    (!fits).then(|| {
        let has = format_si(volts, Unit::Volt);
        finding(format!(
            "HDMI source with {has} on {name} ({}): the contact carries 5 V to the display",
            b.net(net).name
        ))
        .related_nets([net])
        .fact(b.net(net).name.clone(), has, stated.source.clone())
        .input("supply", volts)
        .build()
    })
}

/// Whether something other than the connector can feed a net: a power symbol, a converter, an IC or transistor, or a
/// part that passes current from another net
fn is_fed(cx: &Ctx, connector: PartId, net: NetId) -> bool {
    let b = cx.board();
    if b.net(net).kind == NetKind::Power || cx.power_tree().made_by(net).is_some() {
        return true;
    }
    let series_max = cx.param(&META, "series_max");
    net_pins(b, net).any(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        if part == connector
            || !cx.fitted(part)
            || class.is_capacitor()
            || class.is_mechanical()
            || class == PartClass::TestPoint
        {
            return false;
        }
        let mut edges = cx
            .conduction()
            .edges_at(net)
            .filter(|e| e.part == part)
            .peekable();
        edges.peek().is_none()
            || edges.any(|e| {
                let passes = match e.element {
                    Element::Resistor(ohms) => ohms.is_none_or(|o| o <= series_max),
                    Element::Capacitor(_) | Element::Clamp | Element::Zener => false,
                    _ => true,
                };
                passes && !cx.power().is_ground(e.far(net))
            })
    })
}

fn ddc(cx: &Ctx, connector: PartId) -> Vec<Finding> {
    let supplies: BTreeSet<NetId> = contacts(cx, connector, HdmiContact::Supply)
        .into_iter()
        .filter_map(|p| connected(cx, p))
        .collect();
    let mut faults: BTreeMap<Ddc, DdcLines> = BTreeMap::new();
    for wanted in [HdmiContact::Scl, HdmiContact::Sda] {
        for contact in contacts(cx, connector, wanted) {
            ddc_line(cx, connector, contact, &supplies, &mut faults);
        }
    }
    faults
        .into_iter()
        .map(|(fault, lines)| ddc_finding(cx, connector, fault, lines))
        .collect()
}

fn ddc_line(
    cx: &Ctx,
    connector: PartId,
    contact: PinId,
    supplies: &BTreeSet<NetId>,
    faults: &mut BTreeMap<Ddc, DdcLines>,
) {
    let Some(net) = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n)) else {
        return;
    };
    let supply_min = cx.param(&META, "supply_min");
    let line = Line::of(cx, net, cx.param(&META, "max_hops") as usize);
    let pulls = line.pulls(cx, PullSide::Up);
    // A +5V contact that no symbol types as a supply is a net of the line behind the pull-up
    let to_contact = !supplies.is_disjoint(&line.nets);
    let volts: Vec<Option<f64>> = pulls
        .iter()
        .map(|p| {
            let stated = cx.power_tree().volts(p.to);
            stated.or_else(|| supplies.contains(&p.to).then_some(5.0))
        })
        .collect();
    let highest = volts
        .iter()
        .flatten()
        .copied()
        .chain(to_contact.then_some(5.0))
        .reduce(f64::max);
    let holders = line.holders(cx, connector, PullSide::Up);
    let unheld = |(pin, holds): &(PinId, Option<bool>)| {
        // The pull-ups inside an MCU or FPGA are far weaker than the 2 kΩ of a source
        *holds == Some(false)
            || cx
                .classes()
                .get(cx.board().pin(*pin).part)
                .is_programmable()
    };
    let mut over = Vec::new();
    let fault = if pulls.is_empty() && !to_contact {
        (!holders.is_empty() && holders.iter().all(unheld)).then_some(Ddc::NoPull)
    } else if highest.is_some_and(|v| v < supply_min) && volts.iter().all(Option::is_some) {
        Some(Ddc::LowPull)
    } else {
        let highest = highest.unwrap_or_default();
        over = holders
            .iter()
            .filter(|(pin, _)| !to_contact || cx.board().pin(*pin).net == Some(net))
            .filter_map(|(pin, _)| {
                let model = cx.pins().get(*pin)?;
                let limit = model.abs_max.as_ref()?;
                let supply = model
                    .supply
                    .as_ref()
                    .and_then(|s| cx.power_tree().volts(s.value));
                let most = limit.value.volts(supply)?;
                (most < highest).then(|| (*pin, most, limit.source.clone()))
            })
            .collect();
        (!over.is_empty()).then_some(Ddc::Overvoltage)
    };
    if let Some(fault) = fault {
        let lines = faults.entry(fault).or_default();
        lines.contacts.push(contact);
        lines.nets.insert(net);
        lines.pulls.extend(pulls);
        lines.over.extend(over);
    }
}

fn ddc_finding(cx: &Ctx, connector: PartId, fault: Ddc, lines: DdcLines) -> Finding {
    let b = cx.board();
    let names = and_list(
        &lines
            .contacts
            .iter()
            .map(|p| shown(b, *p))
            .collect::<Vec<_>>(),
    );
    let resistors: BTreeSet<PartId> = lines.pulls.iter().map(|p| p.part).collect();
    let rails: BTreeSet<NetId> = lines.pulls.iter().map(|p| p.to).collect();
    let up_to = and_list(
        &rails
            .iter()
            .map(|n| b.net(*n).name.as_str())
            .collect::<Vec<_>>(),
    );
    let (message, fix) = match fault {
        Ddc::LowPull => (
            format!(
                "HDMI DDC lines at {names} are pulled up to {up_to} ({}): DDC is a 5 V bus on the cable",
                designators(cx, resistors.iter().copied())
            ),
            "put a level translator between the source and the connector, with about 2 kΩ to 5 V on the connector's side",
        ),
        Ddc::Overvoltage => {
            let pins: Vec<String> = lines
                .over
                .iter()
                .map(|(p, most, _)| format!("{} ({})", shown(b, *p), format_si(*most, Unit::Volt)))
                .collect();
            (
                format!(
                    "HDMI DDC lines at {names} are pulled up to 5 V without level translation, above the absolute maximum of {}",
                    and_list(&pins)
                ),
                "put a level translator between the IC and the connector",
            )
        }
        Ddc::NoPull => (
            format!("HDMI DDC lines at {names} have no pull-ups on the connector's side"),
            "add about 2 kΩ from each line to the 5 V of the connector",
        ),
    };
    let mut finding = cx
        .finding(&META)
        .part(connector)
        .nets(lines.nets)
        .related_pins(lines.contacts)
        .related_pins(lines.over.iter().map(|(p, ..)| *p))
        .related_parts(resistors)
        .related_nets(rails)
        .message(message)
        .fix(fix);
    for (pin, most, source) in lines.over {
        finding = finding
            .fact(
                format!("{} absolute maximum", b.pin_name(pin)),
                format_si(most, Unit::Volt),
                source,
            )
            .input(format!("{}.abs_max", b.pin_name(pin)), most);
    }
    finding.build()
}

/// A hot plug line that ends at parts known to have no pull inside, without a resistor to ground
fn hot_plug(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let contact = *contacts(cx, connector, HdmiContact::HotPlug).first()?;
    let net = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n))?;
    let line = Line::of(cx, net, cx.param(&META, "max_hops") as usize);
    let holders = line.holders(cx, connector, PullSide::Down);
    let bare = !holders.is_empty() && holders.iter().all(|(_, holds)| *holds == Some(false));
    if !bare || !line.pulls(cx, PullSide::Down).is_empty() {
        return None;
    }
    let readers: Vec<String> = holders.iter().map(|(p, _)| shown(b, *p)).collect();
    Some(
        cx.finding(&META)
            .part(connector)
            .net(net)
            .related_pins(holders.iter().map(|(p, _)| *p).chain([contact]))
            .message(format!(
                "HDMI hot plug line {} from {} to {} has no pull-down: it floats while no display is attached",
                b.net(net).name,
                shown(b, contact),
                and_list(&readers)
            ))
            .fix("add a pull-down resistor on the source's side, 100 kΩ for example")
            .build(),
    )
}

inventory::submit!(Registered(&Hs13));

#[cfg(test)]
mod tests {
    #[test]
    fn source_side() {
        // J1 without +5V, DDC on 3.3 V pull-ups and hot plug on a bare gate; J2 with nothing behind its +5V net and
        // DDC without pull-ups at the translating transistors; J3 on 3.3 V, its DDC at 5 V on U8, which takes 4 V.
        // Right: J4, and the sink J5
        let found = crate::testing::fingerprints(&super::Hs13, "hs-13_source_side");
        assert_eq!(
            found,
            [
                "HS-13:net /A_HPD|part J1",
                "HS-13:net /A_SCL|net /A_SDA|part J1",
                "HS-13:net /B_SCL|net /B_SDA|part J2",
                "HS-13:net /C_SCL|net /C_SDA|part J3",
                "HS-13:part J1|pin J1.18",
                "HS-13:part J2|pin J2.18",
                "HS-13:part J3|pin J3.18",
            ],
            "{found:?}"
        );
    }
}
