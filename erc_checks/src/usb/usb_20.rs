//! `USB-20` STM32 UCPD dead-battery pins wired against the port's role

use super::{PortRole, cc_contact, cc_path, connected, port_role, vbus_nets};
use crate::meta::*;
use crate::mux::pin_names;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::net_pins;
use erc_analysis::pull::pulls;
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Usb20;

static META: CheckMeta = CheckMeta {
    id: "USB-20",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// A pin function of a UCPD peripheral: `UCPD1_CC2` or `UCPD1_DBCC2`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UcpdFunction {
    instance: u32,
    dead_battery: bool,
    /// 0 for CC1, 1 for CC2
    line: usize,
}

/// The UCPD function one of a pin's names states (`PA9-DBC/UCPD1_DBCC1`, an alternate `UCPD1_CC1`)
fn ucpd_function(name: &str) -> Option<UcpdFunction> {
    name.split('/').find_map(|alternate| {
        let upper = alternate.trim().to_uppercase();
        let rest = upper.strip_prefix("UCPD")?;
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let instance = rest[..digits].parse().unwrap_or(1);
        let rest = rest[digits..].strip_prefix('_')?;
        let (dead_battery, cc) = match rest.strip_prefix("DB") {
            Some(cc) => (true, cc),
            None => (false, rest),
        };
        let line = match cc {
            "CC1" => 0,
            "CC2" => 1,
            _ => return None,
        };
        Some(UcpdFunction {
            instance,
            dead_battery,
            line,
        })
    })
}

/// The CC and DBCC pins of one UCPD of a part, by line
#[derive(Clone, Debug, Default)]
struct Ucpd {
    cc: [Option<PinId>; 2],
    dbcc: [Option<PinId>; 2],
}

/// The UCPD peripherals of the fitted ICs with dead-battery pins, by part and instance
fn ucpds(cx: &Ctx) -> BTreeMap<(PartId, u32), Ucpd> {
    let b = cx.board();
    let mut out: BTreeMap<(PartId, u32), Ucpd> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        let class = cx.classes().get(part);
        if !class.is_ic() && !class.is_programmable() {
            continue;
        }
        for pin in &b.part(part).pins {
            let Some(f) = pin_names(b, *pin).into_iter().find_map(ucpd_function) else {
                continue;
            };
            let u = out.entry((part, f.instance)).or_default();
            let slot = if f.dead_battery {
                &mut u.dbcc[f.line]
            } else {
                &mut u.cc[f.line]
            };
            slot.get_or_insert(*pin);
        }
    }
    out.retain(|_, u| u.dbcc.iter().any(Option::is_some));
    out
}

/// How a DBCC pin is strapped
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strap {
    /// On its own CC line, or one resistor from it
    Tied,
    /// On a ground, or pulled down only
    Ground,
    /// Connected to nothing
    Floating,
    /// On the other CC line
    Crossed(NetId),
    /// On some other net
    Elsewhere(NetId),
}

/// The strap of DBCC pin `dbcc` whose own CC line runs over `own` and the other line over `other`
fn strap(cx: &Ctx, dbcc: PinId, own: &BTreeSet<NetId>, other: &BTreeSet<NetId>) -> Strap {
    let Some(net) = connected(cx, dbcc) else {
        return Strap::Floating;
    };
    let near = |line: &BTreeSet<NetId>| {
        line.contains(&net)
            || series_neighbours(cx.view(), cx.classes(), cx.power(), net)
                .iter()
                .any(|(_, far)| line.contains(far))
    };
    if near(own) {
        return Strap::Tied;
    }
    if near(other) {
        return Strap::Crossed(net);
    }
    if cx.power().is_ground(net) {
        return Strap::Ground;
    }
    let pulls = pulls(
        cx.view(),
        cx.classes(),
        cx.values(),
        cx.power(),
        cx.feeds(),
        net,
    );
    if !pulls.down.is_empty() && !pulls.pulled_up() {
        Strap::Ground
    } else {
        Strap::Elsewhere(net)
    }
}

/// Whether a port protector on the CC line `path` shows Rd to the port while the board is unpowered
fn shows_rd(cx: &Ctx, path: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    path.iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|pin| b.pin(pin))
        .filter(|pin| cx.fitted(pin.part))
        .any(|pin| {
            cx.part_data().get(pin.part).is_some_and(|entry| {
                entry.data.pins.iter().any(|data| {
                    data.dead_battery_rd == Some(true) && data.names.contains(&pin.name)
                })
            })
        })
}

/// What a line of a UCPD wants of its DBCC pin, when the port's role says
fn wanted(role: &PortRole) -> Option<Strap> {
    if role.sinks {
        Some(Strap::Tied)
    } else if role.sources {
        Some(Strap::Ground)
    } else {
        None
    }
}

/// One CC line of a UCPD that goes to a Type-C connector
struct Line {
    cc: PinId,
    dbcc: PinId,
    strap: Strap,
}

/// The fix for a role
fn fix(role: &PortRole) -> &'static str {
    match wanted(role) {
        Some(Strap::Tied) => "tie each DBCC pin to its own CC pin (DBCC1 to CC1, DBCC2 to CC2)",
        Some(_) => "tie both DBCC pins to GND",
        None => {
            "tie each DBCC pin to its own CC pin for a sink or dual-role port, both to GND for a source-only port"
        }
    }
}

impl Check for Usb20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each UCPD with dead-battery pins whose CC pins reach a Type-C connector's CC contact (through series
    /// resistors and port protectors): each DBCC pin must be tied to its own CC line when the port sinks, to a ground
    /// when it only sources, and never left open or on another net.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for ((part, instance), ucpd) in ucpds(cx) {
            let paths: [BTreeSet<NetId>; 2] = ucpd.cc.map(|cc| {
                cc.and_then(|p| connected(cx, p))
                    .map(|n| cc_path(cx, n))
                    .unwrap_or_default()
            });
            let Some((connector, contact)) = paths.iter().find_map(|p| cc_contact(cx, p)) else {
                continue;
            };
            let cc_nets: BTreeSet<NetId> = paths.iter().flatten().copied().collect();
            let role = port_role(cx, connector, &cc_nets);
            let want = wanted(&role);
            let lines: Vec<Line> = (0..2)
                .filter_map(|i| {
                    let cc = ucpd.cc[i].filter(|_| cc_contact(cx, &paths[i]).is_some())?;
                    let dbcc = ucpd.dbcc[i]?;
                    if shows_rd(cx, &paths[i]) {
                        return None;
                    }
                    Some(Line {
                        cc,
                        dbcc,
                        strap: strap(cx, dbcc, &paths[i], &paths[1 - i]),
                    })
                })
                .collect();
            let u = &b.part(part).designator;
            let j = &b.part(connector).designator;
            let base = |line: &Line| {
                let mut f = cx
                    .finding(&META)
                    .part(part)
                    .pin(line.dbcc)
                    .related_parts([connector])
                    .related_parts(role.parts.iter().copied())
                    .related_pins([line.cc, contact])
                    .related_nets(vbus_nets(cx, connector));
                if let Some(net) = connected(cx, line.dbcc).filter(|n| !cx.power().is_ground(*n)) {
                    f = f.net(net);
                }
                f
            };
            let why = if role.why.is_empty() {
                String::new()
            } else {
                format!(" ({})", role.why.join("; "))
            };
            for line in &lines {
                let dbcc = pin_list(cx, &[line.dbcc]);
                let cc = pin_list(cx, &[line.cc]);
                let message = match (line.strap, want) {
                    (Strap::Floating, _) => format!(
                        "{u} UCPD{instance}: {dbcc} is not connected while {cc} goes to Type-C {j}: \
                         the dead-battery Rd on that CC line is left to chance while the MCU is unpowered"
                    ),
                    (Strap::Crossed(net), _) => format!(
                        "{u} UCPD{instance}: {dbcc} is on {}, the other CC line: the dead-battery Rd on {cc} \
                         follows the wrong line while the MCU is unpowered",
                        b.net(net).name
                    ),
                    (Strap::Elsewhere(net), _) => format!(
                        "{u} UCPD{instance}: {dbcc} is on {}, neither its CC line {cc} nor a ground: the \
                         dead-battery Rd on {cc} follows that net while the MCU is unpowered",
                        b.net(net).name
                    ),
                    (Strap::Ground, Some(Strap::Tied)) => format!(
                        "Type-C {j} sinks VBUS{why}, but {u} UCPD{instance}'s {dbcc} is strapped low, not to \
                         {cc}: an unpowered or unflashed MCU shows no Rd there and a source never turns VBUS on"
                    ),
                    (Strap::Tied, Some(Strap::Ground)) => format!(
                        "Type-C {j} only sources VBUS{why}, but {u} UCPD{instance}'s {dbcc} is tied to {cc}: \
                         in reset or unflashed the MCU shows its dead-battery Rd and the port looks like a sink"
                    ),
                    _ => continue,
                };
                out.push(base(line).message(message).fix(fix(&role)).build());
            }
            if want.is_none()
                && let [a, c] = lines.as_slice()
                && matches!(
                    (a.strap, c.strap),
                    (Strap::Tied, Strap::Ground) | (Strap::Ground, Strap::Tied)
                )
            {
                let (tied, low) = if a.strap == Strap::Tied {
                    (a, c)
                } else {
                    (c, a)
                };
                out.push(
                    base(tied)
                        .pin(low.dbcc)
                        .related_pins([low.cc])
                        .message(format!(
                            "{u} UCPD{instance}: {} is tied to its CC line but {} is strapped low: an unpowered \
                             MCU shows Rd on one CC line only and works in one plug orientation",
                            pin_list(cx, &[tied.dbcc]),
                            pin_list(cx, &[low.dbcc])
                        ))
                        .fix(fix(&role))
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Usb20));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_names() {
        let f = |n| ucpd_function(n).map(|f| (f.instance, f.dead_battery, f.line));
        assert_eq!(f("PA9-DBC/UCPD1_DBCC1"), Some((1, true, 0)));
        assert_eq!(f("PB15-DB/UCPD1_CC2"), Some((1, false, 1)));
        assert_eq!(f("UCPD2_CC1"), Some((2, false, 0)));
        assert_eq!(f("PA2/UCPD1_FRSTX1"), None);
        assert_eq!(f("CC1"), None);
    }

    #[test]
    fn dead_battery() {
        // U1 (sink) strapped low, U3 (source only) tied, U5 DBCC1 open, U7 (role unknown) one line each way; U2
        // (sink, through series and strap resistors), U4 (source, low), U6 (GPIO) and U8 (bidirectional switch) quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Usb20, "usb-20_dead_battery"),
            [
                "USB-20:net /CC1_3|part U3|pin U3.5",
                "USB-20:net /CC1_7|part U7|pin U7.5|pin U7.6",
                "USB-20:net /CC2_3|part U3|pin U3.6",
                "USB-20:part U1|pin U1.5",
                "USB-20:part U1|pin U1.6",
                "USB-20:part U5|pin U5.5"
            ]
        );
    }
}
