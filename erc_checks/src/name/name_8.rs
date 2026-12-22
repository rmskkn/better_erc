//! `NAME-8` Fixed-voltage name on a net that is not fixed

use crate::meta::*;
use crate::text::{and_list, designators};
use crate::usb::usb_vbus_ports::{PD_VBUS_MAX, PortVbus, VBUS_MAX, port_vbus};
use crate::usb::{port_role, type_c, vbus_nets};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::divider::{Divider, Leg};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::power::{NameRole, RailKind, name_voltage, read_name};
use erc_analysis::power_tree::{Converter, ConverterKind, VoltageBy};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Name8;

static META: CheckMeta = CheckMeta {
    id: "NAME-8",
    category: "NAME",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["RAIL-3"],
    params: &[
        Param {
            name: "voltage_tolerance",
            default: 0.1,
            unit: "",
            doc: "how far a rail may move from the voltage in its name, as a fraction of that voltage",
            choices: &[],
        },
        VBUS_MAX,
        PD_VBUS_MAX,
    ],
};

/// The rails named for a voltage, with it
type Named = BTreeMap<NetId, f64>;

impl Check for Name8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The rails whose name states a voltage and whose source does not hold it: a range in the project file, the VBUS
    /// of a Type-C port with a Power Delivery controller, a battery, or a regulator whose feedback the board moves.
    /// One finding per source; a rail is reported for the first that applies.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut named: Named = cx
            .power()
            .rails
            .keys()
            .filter_map(|net| Some((*net, name_voltage(&cx.board().net(*net).name, false)?)))
            .collect();
        let mut out = declared(cx, &mut named);
        // What the project states as one voltage is fixed, whatever feeds it
        named.retain(|net, _| {
            cx.power_tree()
                .voltage(*net)
                .is_none_or(|fact| fact.value.1 != VoltageBy::Project)
        });
        out.extend(ports(cx, &mut named));
        out.extend(batteries(cx, &mut named));
        out.extend(steered(cx, &named));
        out
    }
}

/// Whether a voltage is off the named one by more than the tolerance
fn off(cx: &Ctx, named: f64, volts: f64) -> bool {
    (volts - named).abs() > cx.param(&META, "voltage_tolerance") * named.abs()
}

/// Takes the rails that `wanted` picks out of `named`
fn take(named: &mut Named, wanted: impl Fn(NetId, f64) -> bool) -> Vec<(NetId, f64)> {
    let taken: Vec<(NetId, f64)> = named
        .iter()
        .map(|(net, volts)| (*net, *volts))
        .filter(|(net, volts)| wanted(*net, *volts))
        .collect();
    for (net, _) in &taken {
        named.remove(net);
    }
    taken
}

/// The rails that the project file gives a range, and those it passes on to
fn declared(cx: &Ctx, named: &mut Named) -> Vec<Finding> {
    let tree = cx.power_tree();
    let mut origins: BTreeSet<NetId> = BTreeSet::new();
    let mut origin_of: BTreeMap<NetId, NetId> = BTreeMap::new();
    for net in named.keys() {
        if let Some(origin) = range_origin(cx, *net) {
            origins.insert(origin);
            origin_of.insert(*net, origin);
        }
    }
    let mut out = Vec::new();
    for origin in origins {
        let Some(range) = tree.voltage(origin) else {
            continue;
        };
        let span = range.value.0;
        let nets = take(named, |net, volts| {
            origin_of.get(&net) == Some(&origin)
                && (off(cx, volts, span.min) || off(cx, volts, span.max))
        });
        if nets.is_empty() {
            continue;
        }
        let from = &cx.board().net(origin).name;
        let (min, max) = (
            format_si(span.min, Unit::Volt),
            format_si(span.max, Unit::Volt),
        );
        let subject = if nets.len() == 1 && nets[0].0 == origin {
            "it".to_owned()
        } else {
            from.clone()
        };
        out.push(
            finding(cx, &nets)
                .related_nets([origin])
                .message(format!(
                    "{}, but the project file says {subject} moves between {min} and {max}",
                    named_for(cx, &nets)
                ))
                .fact(
                    format!("{from} voltage"),
                    format!("{min} to {max}"),
                    range.source.clone(),
                )
                .input("min", span.min)
                .input("max", span.max)
                .build(),
        );
    }
    out
}

/// The net whose range in the project file sets the voltage of `net`: itself, or one that passes its voltage on
fn range_origin(cx: &Ctx, net: NetId) -> Option<NetId> {
    let mut seen = BTreeSet::new();
    let mut at = net;
    while seen.insert(at) {
        let (span, by) = cx.power_tree().voltage(at)?.value;
        match by {
            VoltageBy::Project => return (span.min < span.max).then_some(at),
            VoltageBy::Passed(from) => at = from,
            VoltageBy::Name | VoltageBy::FixedOutput(_) | VoltageBy::Divider(_) => return None,
        }
    }
    None
}

/// The rails on the VBUS of a Type-C port that a Power Delivery controller can raise
fn ports(cx: &Ctx, named: &mut Named) -> Vec<Finding> {
    let mut out = Vec::new();
    for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
        let vbus = port_vbus(cx, connector, &META);
        if vbus.controllers.is_empty() {
            continue;
        }
        let reached = behind_vbus(cx, connector);
        let nets = take(named, |net, volts| {
            reached.contains_key(&net) && vbus.volts > volts && off(cx, volts, vbus.volts)
        });
        if !nets.is_empty() {
            out.push(port_finding(cx, connector, &vbus, &nets, &reached));
        }
    }
    out
}

/// The nets that carry a port's VBUS, each with the parts on the way. Where on-board power may drive VBUS, a switch
/// may pass either way, so only what is joined to the contacts without one counts.
fn behind_vbus(cx: &Ctx, connector: PartId) -> BTreeMap<NetId, Vec<PartId>> {
    let role = port_role(cx, connector, &BTreeSet::new());
    let made: BTreeSet<NetId> = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| c.kind != ConverterKind::LoadSwitch)
        .flat_map(|c| c.output.into_iter().chain(c.switch_node))
        .collect();
    let mut found: BTreeMap<NetId, Vec<PartId>> = vbus_nets(cx, connector)
        .into_iter()
        .filter(|net| !made.contains(net))
        .map(|net| (net, Vec::new()))
        .collect();
    let mut queue: Vec<NetId> = found.keys().copied().collect();
    while let Some(net) = queue.pop() {
        let links = cx
            .feeds()
            .links_at(net)
            .filter(|l| carries(l) || !role.sources && switches(l))
            .filter_map(|l| Some((l.part, l.other(net)?)));
        let load_switches = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| !role.sources && c.kind == ConverterKind::LoadSwitch)
            .filter(|c| c.power_input == Some(net))
            .filter_map(|c| Some((c.part, c.output?)));
        let next: Vec<(PartId, NetId)> = links
            .chain(load_switches)
            .filter(|(_, far)| !made.contains(far) && !found.contains_key(far))
            .collect();
        for (part, far) in next {
            let mut path = found[&net].clone();
            path.push(part);
            if found.insert(far, path).is_none() {
                queue.push(far);
            }
        }
    }
    found
}

/// Whether a link carries a supply on whatever the board does. A jumper may be open.
fn carries(link: &Link) -> bool {
    match link.kind {
        LinkKind::Ferrite
        | LinkKind::Inductor
        | LinkKind::Fuse
        | LinkKind::NetTie
        | LinkKind::Internal => true,
        LinkKind::Resistor => link.ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
        LinkKind::Diode | LinkKind::Jumper | LinkKind::Switch | LinkKind::Transistor => false,
    }
}

/// Whether a link carries a supply on while it conducts
fn switches(link: &Link) -> bool {
    matches!(
        link.kind,
        LinkKind::Diode | LinkKind::Switch | LinkKind::Transistor
    )
}

fn port_finding(
    cx: &Ctx,
    connector: PartId,
    vbus: &PortVbus,
    nets: &[(NetId, f64)],
    reached: &BTreeMap<NetId, Vec<PartId>>,
) -> Finding {
    let on_the_way: BTreeSet<PartId> = nets
        .iter()
        .filter_map(|(net, _)| reached.get(net))
        .flatten()
        .copied()
        .collect();
    let behind = if on_the_way.is_empty() {
        String::new()
    } else {
        format!(" behind {}", designators(cx, on_the_way.iter().copied()))
    };
    let highest = format_si(vbus.volts, Unit::Volt);
    finding(cx, nets)
        .part(connector)
        .related_parts(on_the_way)
        .related_parts(vbus.controllers.iter().copied())
        .message(format!(
            "{}, but it is the VBUS of {}{behind}: {} can negotiate up to {highest}",
            named_for(cx, nets),
            designators(cx, [connector]),
            designators(cx, vbus.controllers.iter().copied())
        ))
        .fact(
            format!("{} VBUS", designators(cx, [connector])),
            format!("up to {highest}"),
            vbus.source.clone(),
        )
        .input("max", vbus.volts)
        .build()
}

/// The rails that are a battery's terminal, under a name that does not say so
fn batteries(cx: &Ctx, named: &mut Named) -> Vec<Finding> {
    let feeds = cx.feeds();
    let mut on: BTreeMap<PartId, BTreeSet<NetId>> = BTreeMap::new();
    for (net, sources) in &feeds.sources {
        for source in sources.iter().filter(|s| s.kind == SourceKind::Battery) {
            on.entry(source.part).or_default().insert(*net);
        }
    }
    let mut out = Vec::new();
    for (battery, terminals) in on {
        let reached = feeds.reach(terminals, &carries);
        let regulated = reached.keys().any(|net| {
            feeds
                .sources_on(*net)
                .iter()
                .any(|s| s.kind == SourceKind::Regulator)
        });
        if regulated {
            continue;
        }
        let nets = take(named, |net, _| {
            reached.contains_key(&net)
                && read_name(&cx.board().net(net).name, false).role
                    != NameRole::Rail(RailKind::Battery)
        });
        if nets.is_empty() {
            continue;
        }
        let who = designators(cx, [battery]);
        out.push(
            finding(cx, &nets)
                .part(battery)
                .message(format!(
                    "{}, but it is the terminal of the battery {who}, whose voltage falls as it empties",
                    named_for(cx, &nets)
                ))
                .build(),
        );
    }
    out
}

/// The rails of regulators whose feedback something on the board moves
fn steered(cx: &Ctx, named: &Named) -> Vec<Finding> {
    let mut out = Vec::new();
    for c in &cx.power_tree().converters {
        let Some((output, steer)) = c.output.zip(steering(cx, c)) else {
            continue;
        };
        let reached = cx.feeds().reach([output], &carries);
        let nets: Vec<(NetId, f64)> = named
            .iter()
            .filter(|(net, _)| reached.contains_key(net))
            .map(|(net, volts)| (*net, *volts))
            .collect();
        if nets.is_empty() {
            continue;
        }
        let (who, by) = (
            designators(cx, [c.part]),
            designators(cx, steer.parts.iter().copied()),
        );
        let percent = (steer.share * 100.0).round();
        out.push(
            finding(cx, &nets)
                .part(c.part)
                .related_parts(steer.parts)
                .related_parts(steer.resistors)
                .message(format!(
                    "{}, but {by} moves the feedback of {who}, which raises the output by {percent} % or more",
                    named_for(cx, &nets)
                ))
                .fact(
                    "output change",
                    format!("{percent} %"),
                    Provenance::Derived {
                        rule: "NAME-8: a feedback branch pulled to ground, Rtop·Rbottom / (Rbranch·(Rtop + Rbottom))"
                            .into(),
                    },
                )
                .input("share", steer.share)
                .build(),
        );
    }
    out
}

/// What moves a regulator's output
struct Steering {
    /// The transistors and ICs at the far ends of the branches off the feedback divider
    parts: BTreeSet<PartId>,
    resistors: BTreeSet<PartId>,
    /// How much the output rises, as a share of what the divider sets, with the largest branch pulled to ground
    share: f64,
}

/// The branches of a converter's feedback divider that a transistor or an output of another IC drives, when they move
/// the output by more than the tolerance
fn steering(cx: &Ctx, c: &Converter) -> Option<Steering> {
    let tap = cx.board().pin(c.feedback?).net?;
    let d = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), tap)?;
    let (top, bottom) = (d.top.ohms(), d.bottom.ohms());
    let mut out = Steering {
        parts: BTreeSet::new(),
        resistors: BTreeSet::new(),
        share: 0.0,
    };
    for branch in &d.branches {
        let drivers = drivers(cx, branch, c.part);
        let share = top * bottom / (branch.ohms() * (top + bottom));
        if drivers.is_empty() || share <= cx.param(&META, "voltage_tolerance") {
            continue;
        }
        out.parts.extend(drivers);
        out.resistors.extend(branch.resistors().map(|r| r.part));
        out.share = out.share.max(share);
    }
    (!out.parts.is_empty()).then_some(out)
}

/// The transistors with a channel at a branch's far end, and the ICs other than the regulator with an output there
fn drivers(cx: &Ctx, branch: &Leg, regulator: PartId) -> BTreeSet<PartId> {
    let b = cx.board();
    let channels = cx
        .conduction()
        .edges_at(branch.end)
        .filter(|edge| {
            matches!(edge.element, Element::Transistor { control: Some(net) } if net != branch.end)
        })
        .map(|edge| edge.part);
    let outputs = net_pins(b, branch.end)
        .filter(|pin| cx.pins().what(*pin) != Some(PinUse::AnalogInput))
        .filter(|pin| {
            cx.pins()
                .drive(*pin)
                .is_some_and(|d| !matches!(d, Drive::Input | Drive::OpenSource))
        })
        .map(|pin| b.pin(pin).part)
        .filter(|part| *part != regulator && cx.classes().get(*part).is_ic());
    channels.chain(outputs).collect()
}

/// A finding on the rails `nets` with the voltages of their names
fn finding<'c, 'a>(
    cx: &'c Ctx<'a>,
    nets: &[(NetId, f64)],
) -> crate::finding::FindingBuilder<'c, 'a> {
    let mut f = cx
        .finding(&META)
        .nets(nets.iter().map(|(net, _)| *net))
        .fix("a name that says what the net is and no voltage (VBUS_SW, VBAT, VIN), on the net and the silkscreen, and parts rated for the full range");
    for (net, volts) in nets {
        let name = &cx.board().net(*net).name;
        f = f
            .fact(
                format!("{name} voltage by name"),
                format_si(*volts, Unit::Volt),
                Provenance::Derived {
                    rule: "voltage from the net name".into(),
                },
            )
            .input(format!("{name}.name"), volts);
    }
    f
}

/// `+5V is named for 5 V and +5V_A for 5 V`
fn named_for(cx: &Ctx, nets: &[(NetId, f64)]) -> String {
    let items: Vec<String> = nets
        .iter()
        .enumerate()
        .map(|(i, (net, volts))| {
            let is_named = if i == 0 { " is named" } else { "" };
            format!(
                "{}{is_named} for {}",
                cx.board().net(*net).name,
                format_si(*volts, Unit::Volt)
            )
        })
        .collect();
    and_list(&items)
}

inventory::submit!(Registered(&Name8));

#[cfg(test)]
mod tests {
    #[test]
    fn names_of_moving_rails() {
        // J1 with the Power Delivery controller U1: +5V_HDR behind Q1. BT1 is +3V0_RTC; U3's feedback is moved by Q2;
        // +12V has a range in the project file, and +12V_F behind FB1. Right: +5V_USB of J2 without Power Delivery,
        // +9V behind J1 but held by U4, VBAT_3V7 that says battery, U5 whose branch moves too little, and +24V with
        // one voltage in the project file
        let found = crate::testing::fingerprints(&super::Name8, "name-8_moving_rails");
        assert_eq!(
            found,
            [
                "NAME-8:net /+12V|net /+12V_F",
                "NAME-8:net /+1V2|part U3",
                "NAME-8:net /+3V0_RTC|part BT1",
                "NAME-8:net /+5V_HDR|part J1"
            ],
            "{found:?}"
        );
    }
}
