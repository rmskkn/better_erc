//! `HS-14` DisplayPort source: the AUX pulls and their side of the capacitors, hot plug detect, DP_PWR, and the
//! adaptor detect of a dual-mode port

use super::hs_12::symbol_text;
use super::hs_lines::Line;
use super::pair_links::{MAX_HOPS, line_paths};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::{and_list, designators};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_high_speed_lane;
use erc_analysis::names::Half;
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs14;

static META: CheckMeta = CheckMeta {
    id: "HS-14",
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
            default: 3.0,
            unit: "V",
            doc: "the lowest nominal voltage of the rail at the DP_PWR contact",
            choices: &[],
        },
        Param {
            name: "supply_max",
            default: 3.6,
            unit: "V",
            doc: "the highest nominal voltage of the rail at the DP_PWR contact",
            choices: &[],
        },
    ],
};

/// A contact of a DisplayPort connector the check looks at
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Contact {
    Aux(Half),
    HotPlug,
    /// CONFIG1, which a dual-mode cable adaptor pulls up
    AdaptorDetect,
    /// DP_PWR
    Supply,
}

/// What is wrong with the pull of an AUX line
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    /// AUX+ up or AUX- down
    Exchanged,
    /// Behind the coupling capacitor, seen from the connector
    OtherSide,
    Missing,
}

/// The AUX lines of a connector with one fault
#[derive(Default)]
struct AuxLines {
    contacts: Vec<PinId>,
    nets: BTreeSet<NetId>,
    pulls: BTreeSet<PartId>,
    capacitors: BTreeSet<PartId>,
}

impl Check for Hs14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// DisplayPort connectors with a main link that a transmitter on the board drives, by the contacts' names.
    /// Embedded DisplayPort, which has no such cable, is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !is_displayport(cx, part) || !is_source(cx, part) {
                continue;
            }
            out.extend(aux(cx, part));
            out.extend(hot_plug(cx, part));
            out.extend(supply(cx, part));
            out.extend(adaptor_detect(cx, part));
        }
        out
    }
}

fn is_displayport(cx: &Ctx, part: PartId) -> bool {
    let text = symbol_text(cx, part);
    let named = text.contains("displayport") || text.contains("display port");
    cx.classes().get(part).is_connector() && named && !text.contains("embedded")
}

/// What a contact is for, by its name: `AUX_CH+`, `AUX CH (n)`, `HPD`, `Hot Plug Detect`, `CONFIG1`, `DP_PWR`
fn contact_by_name(name: &str) -> Option<Contact> {
    let upper = name.to_uppercase();
    let plain: String = upper
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-'))
        .collect();
    if plain.starts_with("AUX") || plain.starts_with("DPAUX") {
        return if plain.ends_with(['+', 'P']) {
            Some(Contact::Aux(Half::Pos))
        } else {
            plain
                .ends_with(['-', 'N'])
                .then_some(Contact::Aux(Half::Neg))
        };
    }
    match plain.as_str() {
        "HPD" | "DPHPD" | "HOTPLUG" | "HOTPLUGDETECT" => Some(Contact::HotPlug),
        "CONFIG1" | "CFG1" | "CAD" => Some(Contact::AdaptorDetect),
        "DPPWR" | "PWR" => Some(Contact::Supply),
        _ => None,
    }
}

fn contact(cx: &Ctx, connector: PartId, wanted: Contact) -> Option<PinId> {
    let b = cx.board();
    b.part(connector)
        .pins
        .iter()
        .copied()
        .find(|p| contact_by_name(&b.pin(*p).name) == Some(wanted))
}

/// The net of a contact when it is connected and no rail or ground
fn signal(cx: &Ctx, contact: PinId) -> Option<NetId> {
    connected(cx, contact).filter(|n| !cx.power().is_power_net(*n))
}

fn max_hops(cx: &Ctx) -> usize {
    cx.param(&META, "max_hops") as usize
}

/// Whether a transmitter drives the main link: an IC's output, a pin named TX, or an MCU's or processor's pin
fn is_source(cx: &Ctx, connector: PartId) -> bool {
    let b = cx.board();
    b.part(connector)
        .pins
        .iter()
        .filter(|p| is_high_speed_lane(&b.pin(**p).name))
        .filter_map(|p| signal(cx, *p))
        .flat_map(|net| line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops(cx)))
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
            !word("RX")
                && (output || word("TX") || matches!(class, PartClass::Mcu | PartClass::Soc))
        })
}

fn aux(cx: &Ctx, connector: PartId) -> Vec<Finding> {
    let mut faults: BTreeMap<Fault, AuxLines> = BTreeMap::new();
    for (half, wanted, other) in [
        (Half::Pos, PullSide::Down, PullSide::Up),
        (Half::Neg, PullSide::Up, PullSide::Down),
    ] {
        let Some(pin) = contact(cx, connector, Contact::Aux(half)) else {
            continue;
        };
        let Some(net) = signal(cx, pin) else {
            continue;
        };
        aux_line(cx, connector, (pin, net), (wanted, other), &mut faults);
    }
    faults
        .into_iter()
        .map(|(fault, lines)| aux_finding(cx, connector, fault, lines))
        .collect()
}

fn aux_line(
    cx: &Ctx,
    connector: PartId,
    (pin, net): (PinId, NetId),
    (wanted, other): (PullSide, PullSide),
    faults: &mut BTreeMap<Fault, AuxLines>,
) {
    let line = Line::of(cx, net, max_hops(cx));
    if !line.pulls(cx, wanted).is_empty() {
        return;
    }
    let parts = |line: &Line, side: PullSide| -> Vec<PartId> {
        line.pulls(cx, side).into_iter().map(|p| p.part).collect()
    };
    let exchanged = parts(&line, other);
    let capacitors = series_capacitors(cx, &line);
    let behind: BTreeSet<PartId> = capacitors
        .iter()
        .map(|(_, far)| Line::of(cx, *far, max_hops(cx)))
        .flat_map(|far| [parts(&far, wanted), parts(&far, other)].concat())
        .collect();
    let held = line
        .holders(cx, connector, wanted)
        .iter()
        .any(|(_, holds)| *holds != Some(false));
    let fault = if !exchanged.is_empty() {
        Fault::Exchanged
    } else if held || capacitors.is_empty() {
        // An IC on the connector's side may pull from the inside
        return;
    } else if behind.is_empty() {
        Fault::Missing
    } else {
        Fault::OtherSide
    };
    let lines = faults.entry(fault).or_default();
    lines.contacts.push(pin);
    lines.nets.insert(net);
    match fault {
        Fault::Exchanged => lines.pulls.extend(exchanged),
        Fault::OtherSide => {
            lines.pulls.extend(behind);
            lines.capacitors.extend(capacitors.iter().map(|(c, _)| *c));
        }
        Fault::Missing => {}
    }
}

/// The capacitors from a line to another signal, each with the net behind it
fn series_capacitors(cx: &Ctx, line: &Line) -> Vec<(PartId, NetId)> {
    line.nets
        .iter()
        .flat_map(|net| {
            cx.conduction()
                .edges_at(*net)
                .filter(|e| matches!(e.element, Element::Capacitor(_)))
                .map(move |e| (e.part, e.far(*net)))
        })
        .filter(|(_, far)| !cx.power().is_power_net(*far) && !line.nets.contains(far))
        .collect()
}

fn aux_finding(cx: &Ctx, connector: PartId, fault: Fault, lines: AuxLines) -> Finding {
    let b = cx.board();
    let contacts: Vec<String> = lines.contacts.iter().map(|p| shown(b, *p)).collect();
    let at = and_list(&contacts);
    let pulls = designators(cx, lines.pulls.iter().copied());
    let rule = "a sink knows a source by AUX+ pulled low and AUX- pulled high";
    let (message, fix) = match fault {
        Fault::Exchanged => (
            format!(
                "DisplayPort source with the AUX pulls the wrong way at {at} ({pulls}): {rule}"
            ),
            "100 kΩ from AUX+ to ground and from AUX- to 3.3 V",
        ),
        Fault::OtherSide => (
            format!(
                "DisplayPort source with the AUX pulls ({pulls}) behind the coupling capacitors ({}), seen from {at}: {rule}, and the capacitors block that level",
                designators(cx, lines.capacitors.iter().copied())
            ),
            "move the pulls to the connector's side of the capacitors",
        ),
        Fault::Missing => (
            format!("DisplayPort source without an AUX pull at {at}: {rule}"),
            "100 kΩ from AUX+ to ground and from AUX- to 3.3 V, between the coupling capacitors and the connector",
        ),
    };
    cx.finding(&META)
        .part(connector)
        .nets(lines.nets)
        .related_pins(lines.contacts)
        .related_parts(lines.pulls)
        .related_parts(lines.capacitors)
        .message(message)
        .fix(fix)
        .build()
}

/// A hot plug contact that is open or reaches no part that reads it, or a line that floats without a display
fn hot_plug(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let pin = contact(cx, connector, Contact::HotPlug)?;
    let unread = || {
        cx.finding(&META)
            .part(connector)
            .pin(pin)
            .message(format!(
                "DisplayPort source that does not read hot plug detect: {} reaches no input, so the source never sees a display",
                shown(b, pin)
            ))
            .fix("wire the contact to the source's HPD input, with 100 kΩ to ground")
            .build()
    };
    let Some(net) = connected(cx, pin) else {
        return Some(unread());
    };
    if cx.power().is_power_net(net) {
        return None;
    }
    let line = Line::of(cx, net, max_hops(cx));
    let readers = line.holders(cx, connector, PullSide::Down);
    if readers.is_empty() {
        // The line ends at a mechanical switch or an open jumper
        let switched = line.nets.iter().any(|n| {
            cx.conduction()
                .edges_at(*n)
                .any(|e| matches!(e.element, Element::Switch))
        });
        return (!switched).then(unread);
    }
    floating(cx, connector, &line).map(|readers| {
        cx.finding(&META)
            .part(connector)
            .net(net)
            .related_pins(readers.iter().copied().chain([pin]))
            .message(format!(
                "DisplayPort hot plug line {} from {} to {} has no pull-down: it floats while no display is attached",
                b.net(net).name,
                shown(b, pin),
                and_list(&readers.iter().map(|p| shown(b, *p)).collect::<Vec<_>>())
            ))
            .fix("a pull-down resistor of 100 kΩ or more on the source's side")
            .build()
    })
}

/// The pins that read a line when nothing holds it low: no pull-down, and each reader is known to have none inside
fn floating(cx: &Ctx, connector: PartId, line: &Line) -> Option<Vec<PinId>> {
    let readers = line.holders(cx, connector, PullSide::Down);
    let bare = !readers.is_empty()
        && readers.iter().all(|(_, holds)| *holds == Some(false))
        && line.pulls(cx, PullSide::Down).is_empty();
    bare.then(|| readers.into_iter().map(|(pin, _)| pin).collect())
}

/// A DP_PWR contact that is open or on a rail that is not 3.3 V
fn supply(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let pin = contact(cx, connector, Contact::Supply)?;
    let name = shown(b, pin);
    let finding = |message: String| {
        cx.finding(&META)
            .part(connector)
            .pin(pin)
            .message(message)
            .fix("feed the contact with 3.3 V over a current limiter")
    };
    let Some(net) = connected(cx, pin) else {
        return Some(
            finding(format!(
                "DisplayPort source without DP_PWR: {name} is not connected, and cable adaptors run from it"
            ))
            .build(),
        );
    };
    let stated = cx.power_tree().voltage(net)?;
    let volts = stated.value.0.nominal;
    let fits = (cx.param(&META, "supply_min")..=cx.param(&META, "supply_max")).contains(&volts);
    (!fits).then(|| {
        let has = format_si(volts, Unit::Volt);
        finding(format!(
            "DisplayPort source with {has} on {name} ({}): the contact carries 3.3 V to cable adaptors",
            b.net(net).name
        ))
        .related_nets([net])
        .fact(b.net(net).name.clone(), has, stated.source.clone())
        .input("supply", volts)
        .build()
    })
}

/// A dual-mode port whose adaptor detect line floats without an adaptor
fn adaptor_detect(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let pin = contact(cx, connector, Contact::AdaptorDetect)?;
    let net = signal(cx, pin)?;
    let line = Line::of(cx, net, max_hops(cx));
    let readers = floating(cx, connector, &line)?;
    Some(
        cx.finding(&META)
            .part(connector)
            .net(net)
            .related_pins(readers.iter().copied().chain([pin]))
            .message(format!(
                "DisplayPort adaptor detect line {} from {} to {} has no pull-down: without an adaptor it floats, and the source may switch to HDMI signals",
                b.net(net).name,
                shown(b, pin),
                and_list(&readers.iter().map(|p| shown(b, *p)).collect::<Vec<_>>())
            ))
            .fix("1 MΩ from the contact to ground")
            .build(),
    )
}

inventory::submit!(Registered(&Hs14));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts() {
        for (name, contact) in [
            ("AUX_CH+", Some(Contact::Aux(Half::Pos))),
            ("AUX CH (n)", Some(Contact::Aux(Half::Neg))),
            ("AUX_P", Some(Contact::Aux(Half::Pos))),
            ("Hot Plug Detect", Some(Contact::HotPlug)),
            ("CONFIG1", Some(Contact::AdaptorDetect)),
            ("CONFIG2", None),
            ("DP_PWR", Some(Contact::Supply)),
            ("DP_PWR_RTN", None),
            ("ML_LANE0+", None),
        ] {
            assert_eq!(contact_by_name(name), contact, "{name}");
        }
    }

    #[test]
    fn source_side() {
        // J1 with the pulls behind the capacitors, hot plug and DP_PWR open; J2 with the pulls exchanged, hot plug
        // on a bare gate and 5 V on DP_PWR; J3 without pulls and with a floating adaptor detect. Right: J4, and the
        // sink J5
        let found = crate::testing::fingerprints(&Hs14, "hs-14_source_side");
        assert_eq!(
            found,
            [
                "HS-14:net /A_AUX_N|net /A_AUX_P|part J1",
                "HS-14:net /B_AUX_N|net /B_AUX_P|part J2",
                "HS-14:net /B_HPD|part J2",
                "HS-14:net /C_AUX_N|net /C_AUX_P|part J3",
                "HS-14:net /C_CAD|part J3",
                "HS-14:part J1|pin J1.18",
                "HS-14:part J1|pin J1.20",
                "HS-14:part J2|pin J2.20",
            ],
            "{found:?}"
        );
    }
}
