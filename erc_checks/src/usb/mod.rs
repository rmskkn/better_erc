//! `USB` - USB and Type-C: CC terminations, shield terminations, CC pins tied, Rd on a plug's VCONN, USB 2.0 rows,
//! VBUS and ground contacts, UCPD dead-battery straps; Type-C contacts by number or name ([`erc_analysis::connector`])

mod usb_1;
mod usb_10;
mod usb_11;
mod usb_12;
mod usb_13;
mod usb_14;
mod usb_15;
mod usb_16;
mod usb_17;
mod usb_18;
mod usb_19;
mod usb_2;
mod usb_20;
mod usb_3;
mod usb_4;
mod usb_5;
mod usb_6;
mod usb_7;
mod usb_8;
mod usb_9;
pub(crate) mod usb_vbus;
pub(crate) mod usb_vbus_ports;

use crate::Ctx;
use crate::text::designators;
use erc_analysis::access::series_neighbours;
use erc_analysis::connector::{TypeCPin, is_plug, type_c_pins};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::pull::pulls;
use erc_model::class::ConnectorKind;
use erc_model::{Board, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The fitted Type-C connectors: receptacles (`plugs` false) or plugs
pub(crate) fn type_c(cx: &Ctx, plugs: bool) -> Vec<PartId> {
    cx.view()
        .fitted_components()
        .filter(|p| {
            cx.classes().get(*p)
                == PartClass::Connector {
                    kind: Some(ConnectorKind::UsbC),
                }
        })
        .filter(|p| is_plug(cx.board(), *p) == plugs)
        .collect()
}

/// The one pin of a Type-C connector with `role` (the first, where a symbol has it twice)
pub(crate) fn pin(cx: &Ctx, part: PartId, role: TypeCPin) -> Option<PinId> {
    type_c_pins(cx.board(), part, role).into_iter().next()
}

/// A pin's net when the pin is connected to something: no no-connect flag, on a net with another component pin
pub(crate) fn connected(cx: &Ctx, pin: PinId) -> Option<NetId> {
    let b = cx.board();
    let p = b.pin(pin);
    if p.no_connect {
        return None;
    }
    p.net.filter(|n| net_degree(b, *n) >= 2)
}

/// The nets a Type-C connector's VBUS contacts are connected to, for a message that names VBUS
pub(crate) fn vbus_nets(cx: &Ctx, part: PartId) -> Vec<NetId> {
    let mut nets: Vec<NetId> = type_c_pins(cx.board(), part, TypeCPin::Vbus)
        .into_iter()
        .filter_map(|p| connected(cx, p))
        .collect();
    nets.sort();
    nets.dedup();
    nets
}

/// What a Type-C port does with VBUS, as its circuit shows it
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PortRole {
    /// On-board power reaches VBUS (a regulator, load switch or power-output pin, or a switch in front of one),
    /// or a CC line has a pull-up (Rp)
    pub sources: bool,
    /// VBUS feeds a regulator or load switch input, or a bidirectional switch drives it; VBUS is not itself an
    /// on-board rail
    pub sinks: bool,
    /// The parts that show it: the regulator or switch on VBUS, the Rp, the regulator VBUS feeds
    pub parts: Vec<PartId>,
    /// One phrase per kind of evidence, for a message (`U3 drives VBUS`, `VBUS feeds U4`)
    pub why: Vec<String>,
}

/// The role of Type-C connector `connector` whose CC line runs over `cc_nets`: its VBUS contacts and the power
/// links around them (resistors up to [`MAX_FEED_OHMS`]), and the pull-ups on the CC nets. A VBUS fed by a
/// regulator with no switch on the way is an on-board rail: the port sources, and the loads on that rail say
/// nothing about sinking.
pub(crate) fn port_role(cx: &Ctx, connector: PartId, cc_nets: &BTreeSet<NetId>) -> PortRole {
    let b = cx.board();
    let feeds = cx.feeds();
    let classes = cx.classes();
    let vbus = vbus_nets(cx, connector);
    let pass =
        |l: &Link| l.kind != LinkKind::Resistor || l.ohms.is_some_and(|o| o <= MAX_FEED_OHMS);
    let mut role = PortRole::default();
    let mut rail = false;
    for (net, _) in feeds.region(vbus.iter().copied(), &pass) {
        for s in feeds.sources_on(net) {
            if s.part == connector
                || !matches!(
                    s.kind,
                    SourceKind::Regulator | SourceKind::LoadSwitch | SourceKind::PowerOut
                )
            {
                continue;
            }
            let reached = feeds.reach([net], &pass);
            let Some(path) = vbus.iter().find_map(|v| reached.get(v)) else {
                continue;
            };
            let switched = s.kind == SourceKind::LoadSwitch
                || path.iter().any(|p| {
                    let c = classes.get(*p);
                    c.is_transistor() || matches!(c, PartClass::Switch { .. })
                });
            rail |= !switched;
            let shown = path
                .iter()
                .rev()
                .copied()
                .find(|p| {
                    let c = classes.get(*p);
                    c.is_transistor() || matches!(c, PartClass::Switch { .. })
                })
                .unwrap_or(s.part);
            if role.parts.contains(&shown) {
                continue;
            }
            role.parts.push(shown);
            role.sources = true;
            if two_way(b, s.part) {
                role.sinks = true;
                role.why.push(format!(
                    "{} passes VBUS both ways",
                    b.part(shown).designator
                ));
            } else {
                role.why
                    .push(format!("{} drives VBUS", b.part(shown).designator));
            }
        }
    }
    let mut rp = Vec::new();
    for net in cc_nets {
        let pulls = pulls(cx.view(), classes, cx.values(), cx.power(), feeds, *net);
        rp.extend(
            pulls
                .up
                .iter()
                .chain(&pulls.switched)
                .map(|p| p.part)
                .filter(|p| !role.parts.contains(p)),
        );
    }
    if !rp.is_empty() {
        role.why
            .push(format!("Rp {} on CC", designators(cx, rp.iter().copied())));
        role.parts.extend(rp);
        role.sources = true;
    }
    if rail {
        return role;
    }
    for net in feeds.reach(vbus.iter().copied(), &pass).into_keys() {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if !cx.fitted(part)
                || !matches!(
                    classes.get(part),
                    PartClass::Regulator { .. } | PartClass::LoadSwitch
                )
                || feeds.sources_on(net).iter().any(|s| s.pin == pin)
            {
                continue;
            }
            if !role.parts.contains(&part) {
                role.parts.push(part);
                role.why
                    .push(format!("VBUS feeds {}", b.part(part).designator));
            }
            role.sinks = true;
        }
    }
    role
}

/// A switch whose symbol or description says it conducts both ways (`Bidirectional Load Switch`): a port behind it
/// may sink as well as source
fn two_way(b: &Board, part: PartId) -> bool {
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ]
    .iter()
    .any(|t| {
        let t = t.to_lowercase();
        t.contains("bidirectional") || t.contains("bi-directional")
    })
}

/// The largest series resistor a CC line is followed through: a protection resistor in front of a controller pin,
/// not a pull or a divider
pub(crate) const CC_SERIES_OHMS_MAX: f64 = 1000.0;

/// The pin names a port protector may give the other side of the CC or SBU line whose pin is `name`: `C_CC1` and
/// `CC1`, `CC1C` and `CC1S`, or `CC1c` and `CC1` (TCPP01), for connector and system side
fn other_sides(name: &str) -> Vec<String> {
    let name = name.to_uppercase();
    let is_line = |line: &str| line.starts_with("CC") || line.starts_with("SBU");
    let is_numbered = |line: &str| matches!(line, "CC1" | "CC2" | "SBU1" | "SBU2");
    if let Some(line) = name.strip_prefix("C_") {
        return if is_line(line) {
            vec![line.to_owned()]
        } else {
            Vec::new()
        };
    }
    if let Some(line) = name.strip_suffix('C').filter(|line| is_numbered(line)) {
        return vec![format!("{line}S"), line.to_owned()];
    }
    if let Some(line) = name.strip_suffix('S').filter(|line| is_numbered(line)) {
        return vec![format!("{line}C")];
    }
    if is_numbered(&name) {
        return vec![format!("C_{name}"), format!("{name}C")];
    }
    if is_line(&name) {
        vec![format!("C_{name}")]
    } else {
        Vec::new()
    }
}

/// The nets behind a port protector from its CC or SBU pin `pin`, on whichever side the pin is. Empty for a pin of
/// any other part.
pub(crate) fn behind_protector(cx: &Ctx, pin: PinId) -> Vec<NetId> {
    let b = cx.board();
    let p = b.pin(pin);
    if !cx.fitted(p.part) || !cx.classes().get(p.part).is_ic() {
        return Vec::new();
    }
    let others = other_sides(&p.name);
    b.part(p.part)
        .pins
        .iter()
        .map(|q| b.pin(*q))
        .filter(|q| others.iter().any(|o| q.name.eq_ignore_ascii_case(o)))
        .filter_map(|q| q.net)
        .collect()
}

/// The nets a CC line runs over from `net`: through series resistors up to [`CC_SERIES_OHMS_MAX`], ferrites, jumpers
/// and net ties, and through a port protector ([`behind_protector`])
pub(crate) fn cc_path(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let b = cx.board();
    let classes = cx.classes();
    let mut seen = BTreeSet::from([net]);
    let mut queue = vec![net];
    while let Some(n) = queue.pop() {
        let mut next: Vec<NetId> = series_neighbours(cx.view(), classes, cx.power(), n)
            .into_iter()
            .filter(|(part, _)| {
                classes.get(*part).is_dc_tie()
                    || cx
                        .values()
                        .get(*part)
                        .value
                        .is_some_and(|v| v <= CC_SERIES_OHMS_MAX)
            })
            .map(|(_, far)| far)
            .collect();
        next.extend(net_pins(b, n).flat_map(|pin| behind_protector(cx, pin)));
        for far in next {
            if seen.insert(far) {
                queue.push(far);
            }
        }
    }
    seen
}

/// The CC contact of a Type-C connector on one of `nets`: a receptacle's CC1 or CC2, a plug's CC
pub(crate) fn cc_contact(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<(PartId, PinId)> {
    let b = cx.board();
    for (part, plugs) in type_c(cx, false)
        .into_iter()
        .map(|p| (p, false))
        .chain(type_c(cx, true).into_iter().map(|p| (p, true)))
    {
        let roles: &[TypeCPin] = if plugs {
            &[TypeCPin::Cc1]
        } else {
            &[TypeCPin::Cc1, TypeCPin::Cc2]
        };
        for role in roles {
            if let Some(pin) = type_c_pins(b, part, *role)
                .into_iter()
                .find(|p| b.pin(*p).net.is_some_and(|n| nets.contains(&n)))
            {
                return Some((part, pin));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::Config;
    use erc_model::BoardId;

    #[test]
    fn protector_pin_names() {
        for (name, others) in [
            ("C_CC1", &["CC1"][..]),
            ("CC2", &["C_CC2", "CC2C"]),
            ("CC1c", &["CC1S", "CC1"]),
            ("CC2S", &["CC2C"]),
            ("SBU1C", &["SBU1S", "SBU1"]),
            ("C_SBU2", &["SBU2"]),
        ] {
            assert_eq!(other_sides(name), others, "{name}");
        }
        for name in ["VCC", "C_FLT", "RPD_G1", "SCL"] {
            assert!(other_sides(name).is_empty(), "{name}");
        }
    }

    #[test]
    fn cc_path_through_a_protector_with_c_and_s_pins() {
        // U2 joins J2's CC1 to the system side, where R21 pulls it down
        let design = crate::testing::design("usb-3_sbu_pull_downs");
        let config = Config::default();
        let cx = Ctx::new(&design, BoardId(0), None, &config);
        let b = cx.board();
        let net = |name: &str| {
            b.nets
                .iter()
                .position(|n| n.name == name)
                .map(NetId::from_index)
                .unwrap()
        };
        let line = cc_path(&cx, net("/CC1_2"));
        assert_eq!(line, BTreeSet::from([net("/CC1_2"), net("/CC1_S2")]));
        assert_eq!(cc_path(&cx, net("/CC1_S2")), line);
    }
}
