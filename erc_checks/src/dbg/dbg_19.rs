//! `DBG-19` Debug header VTref not wired straight to the target rail, or a header supply pin that back-powers the board

use super::debug_pins::{DebugLine, DebugPort};
use super::{pin_reach, programmable};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::part_data::ResetRole;
use erc_model::system::primary_name;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Dbg19;

static META: CheckMeta = CheckMeta {
    id: "DBG-19",
    category: "DBG",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "series_resistor_min",
            default: 100.0,
            unit: "Ω",
            doc: "a resistor in series with VTref up to this value is accepted: the probe's sense current drops next to nothing over it",
            choices: &[],
        },
        Param {
            name: "series_resistor_max",
            default: 4700.0,
            unit: "Ω",
            doc: "the largest resistor from a rail to a header pin that counts as in series with VTref; a larger one is a pull-up",
            choices: &[],
        },
        Param {
            name: "voltage_tolerance",
            default: 0.05,
            unit: "",
            doc: "how far the rail on VTref may be from the target's supply, as a fraction of the supply",
            choices: &[],
        },
    ],
};

/// A header that carries the debug port of a part
struct Header<'c, 'a> {
    cx: &'c Ctx<'a>,
    target: PartId,
    header: PartId,
    /// The nets of the target's supply pins, with those joined to them without a drop
    supplies: BTreeSet<NetId>,
    /// The header's pins that are neither ground nor on a debug line, with their nets
    others: Vec<(PinId, NetId)>,
    /// The same pins, one behind a small resistor from a rail with that rail in place of its net
    reached: Vec<(PinId, NetId)>,
}

/// What the header has for VTref
enum Vtref {
    /// The target's supply, or something that may be it
    Good,
    /// A rail through a resistor
    Behind {
        pin: PinId,
        resistor: PartId,
        rail: NetId,
    },
    /// Only rails at another voltage than each of the target's supplies
    OtherRail {
        pin: PinId,
        rail: NetId,
    },
    Missing,
}

impl Check for Dbg19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each connector that carries SWDIO and SWCLK, or TMS and TCK, of an MCU, SoC or FPGA. It needs a pin on a
    /// supply of that part, straight or behind a small resistor: a larger resistor in between, a rail of another
    /// voltage and no supply pin at all are findings. So is a pin straight on another rail that the board makes itself,
    /// on a header for debug alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for target in programmable(cx) {
            let Some(port) = DebugPort::of(cx, target) else {
                continue;
            };
            let carries = |line: DebugLine| -> BTreeSet<PartId> {
                port.of_line(line)
                    .flat_map(|pin| pin_reach(cx, pin))
                    .map(|reach| cx.board().pin(reach.pin).part)
                    .filter(|part| is_header(cx.classes().get(*part)))
                    .collect()
            };
            for header in carries(DebugLine::Data).intersection(&carries(DebugLine::Clock)) {
                let header = Header::of(cx, target, *header, &port);
                let vtref = header.vtref();
                out.extend(header.vtref_finding(&vtref));
                if matches!(vtref, Vtref::Good) {
                    out.extend(header.back_powered());
                }
            }
        }
        out
    }
}

impl<'c, 'a> Header<'c, 'a> {
    fn of(cx: &'c Ctx<'a>, target: PartId, header: PartId, port: &DebugPort) -> Self {
        let b = cx.board();
        let supply_nets: Vec<NetId> = cx
            .pins()
            .of_part(cx.view(), target, |u| u == PinUse::Supply)
            .filter_map(|pin| b.pin(pin).net)
            .filter(|net| b.net(*net).kind != NetKind::Unconnected)
            .collect();
        let contacts = |line: DebugLine| -> Vec<PinId> {
            port.of_line(line)
                .flat_map(|pin| pin_reach(cx, pin))
                .map(|reach| reach.pin)
                .filter(|pin| b.pin(*pin).part == header)
                .collect()
        };
        let mut debug = [DebugLine::Data, DebugLine::Clock].map(contacts).concat();
        // On a part with SWD, one JTAG pin alone on the header is a port used for something else
        let jtag = [DebugLine::Tdi, DebugLine::Tdo].map(contacts);
        if !port.swd || jtag.iter().all(|pins| !pins.is_empty()) {
            debug.extend(jtag.concat());
            debug.extend(contacts(DebugLine::Trst));
        }
        let others = b
            .part(header)
            .pins
            .iter()
            .filter(|pin| !debug.contains(pin))
            .filter_map(|pin| Some((*pin, b.pin(*pin).net?)))
            .filter(|(_, net)| !cx.power().is_ground(*net))
            .collect();
        let mut header = Header {
            cx,
            target,
            header,
            supplies: joined(cx, supply_nets),
            others,
            reached: Vec::new(),
        };
        let accepted = cx.param(&META, "series_resistor_min");
        header.reached = header
            .others
            .iter()
            .map(|(pin, net)| match header.behind_resistor(*net) {
                Some((_, ohms, rail)) if ohms <= accepted => (*pin, rail),
                _ => (*pin, *net),
            })
            .collect();
        header
    }

    fn vtref(&self) -> Vtref {
        let cx = self.cx;
        let on_supply = |(_, net): &(PinId, NetId)| self.supplies.contains(net);
        if self.supplies.is_empty() || self.reached.iter().any(on_supply) {
            return Vtref::Good;
        }
        let behind = self.reached.iter().find_map(|(pin, net)| {
            let (resistor, _, rail) = self.behind_resistor(*net)?;
            Some(Vtref::Behind {
                pin: *pin,
                resistor,
                rail,
            })
        });
        let direct: Vec<(PinId, NetId)> = self
            .reached
            .iter()
            .copied()
            .filter(|(_, net)| cx.power().is_rail(*net) && self.behind_resistor(*net).is_none())
            .collect();
        if direct.iter().any(|(_, net)| !self.differs(*net)) {
            return Vtref::Good;
        }
        if let Some(behind) = behind {
            return behind;
        }
        // Another net may be a supply the analysis does not know as one
        if !self.debug_only() {
            return Vtref::Good;
        }
        match direct.first().copied() {
            Some((pin, rail)) => Vtref::OtherRail { pin, rail },
            None => Vtref::Missing,
        }
    }

    /// The resistor that alone feeds a header pin's net from a rail, its ohms, and that rail. The net must have no
    /// other use: a reset or boot line with a pull-up has the target on it.
    fn behind_resistor(&self, net: NetId) -> Option<(PartId, f64, NetId)> {
        let (cx, b) = (self.cx, self.cx.board());
        if !functions(self.short_name(net)).is_empty() {
            return None;
        }
        let used = net_pins(b, net).any(|pin| {
            let part = b.pin(pin).part;
            let class = cx.classes().get(part);
            cx.fitted(part)
                && part != self.header
                && class != PartClass::TestPoint
                && !class.is_resistor()
                && !class.is_capacitor()
                && !class.is_diode()
        });
        if used {
            return None;
        }
        let ohms_max = cx.param(&META, "series_resistor_max");
        cx.conduction().edges_at(net).find_map(|edge| {
            let rail = edge.far(net);
            match edge.element {
                Element::Resistor(Some(ohms))
                    if ohms > 0.0 && ohms <= ohms_max && cx.power().is_rail(rail) =>
                {
                    Some((edge.part, ohms, rail))
                }
                _ => None,
            }
        })
    }

    /// Whether a rail's voltage is known, and is none of the target's supplies', all of them known
    fn differs(&self, rail: NetId) -> bool {
        let tree = self.cx.power_tree();
        let tolerance = self.cx.param(&META, "voltage_tolerance");
        let Some(volts) = tree.volts(rail) else {
            return false;
        };
        self.supplies.iter().all(|supply| {
            tree.volts(*supply)
                .is_some_and(|s| (s - volts).abs() > tolerance * s.abs())
        })
    }

    /// A net's name without its sheet path
    fn short_name(&self, net: NetId) -> &'c str {
        let name = primary_name(&self.cx.board().net(net).name);
        name.rsplit('/').next().unwrap_or(name)
    }

    /// Whether the header carries the debug port and power, and nothing else
    fn debug_only(&self) -> bool {
        self.reached
            .iter()
            .all(|(_, net)| self.cx.power().is_rail(*net) || self.is_open_or_control(*net))
    }

    /// Whether a header pin's net leads nowhere, or is one a debug header carries beside the port: reset, boot, trace
    /// output or console, by its name or the target's pin on it or one series part away
    fn is_open_or_control(&self, net: NetId) -> bool {
        let (cx, b) = (self.cx, self.cx.board());
        if b.net(net).kind == NetKind::Unconnected || net_degree(b, net) < 2 {
            return true;
        }
        let states_control = |name: &str| {
            name.to_uppercase().contains("BOOT")
                || functions(name).iter().any(|f| {
                    f.function == PinFunction::Reset
                        || f.function.is_debug()
                        || f.function.is_uart()
                })
        };
        states_control(self.short_name(net))
            || series_neighbours(cx.view(), cx.classes(), cx.power(), net)
                .into_iter()
                .map(|(_, far)| far)
                .chain([net])
                .flat_map(|n| net_pins(b, n))
                .filter(|pin| b.pin(*pin).part == self.target)
                .any(|pin| {
                    let sampled = |role: &ResetRole| !role.is_debug();
                    cx.mcu_pins().at_reset(pin).iter().any(sampled)
                        || states_control(&b.pin(pin).name)
                })
    }

    fn vtref_finding(&self, vtref: &Vtref) -> Option<Finding> {
        let (cx, b) = (self.cx, self.cx.board());
        let who = &b.part(self.header).designator;
        let target = &b.part(self.target).designator;
        let f = cx.finding(&META).parts([self.header, self.target]);
        let f = match vtref {
            Vtref::Good => return None,
            Vtref::Behind {
                pin,
                resistor,
                rail,
            } => {
                let value = cx.values().get(*resistor).value;
                let ohms = value.map(|v| format!(" ({})", format_si(v, Unit::Ohm)));
                f.pin(*pin)
                    .related_parts([*resistor])
                    .related_nets([*rail])
                    .message(format!(
                        "debug header {who} has VTref ({}) on {} through {}{}: the probe's sense current shifts the level it reads",
                        b.pin_name(*pin),
                        b.net(*rail).name,
                        b.part(*resistor).designator,
                        ohms.unwrap_or_default()
                    ))
                    .fix(format!(
                        "VTref straight on the target's supply, or through {} at most",
                        format_si(cx.param(&META, "series_resistor_min"), Unit::Ohm)
                    ))
            }
            Vtref::OtherRail { pin, rail } => {
                let mut f = f
                    .pin(*pin)
                    .related_nets([*rail])
                    .related_nets(self.supplies.iter().copied())
                    .message(format!(
                        "debug header {who} has VTref ({}) on {}, which is no supply of {target}: the probe drives its lines at that level",
                        b.pin_name(*pin),
                        b.net(*rail).name
                    ));
                for net in self.supplies.iter().chain([rail]) {
                    if let Some(volts) = cx.power_tree().voltage(*net) {
                        f = f
                            .fact(
                                format!("{} voltage", b.net(*net).name),
                                format_si(volts.value.0.nominal, Unit::Volt),
                                volts.source.clone(),
                            )
                            .input(&b.net(*net).name, volts.value.0.nominal);
                    }
                }
                f.fix("VTref on the supply of the target's debug pins")
            }
            Vtref::Missing => f
                .message(format!(
                    "debug header {who} has no pin on a supply of {target}: the probe gets no VTref to see the target's power and level"
                ))
                .fix("VTref (pin 1 of the ARM connectors) straight on the target's supply"),
        };
        Some(f.build())
    }

    /// The header's pins straight on another rail that the board makes or takes from elsewhere: a probe that gives
    /// power there feeds the board. A header that carries more than the debug port is no probe's alone.
    fn back_powered(&self) -> Option<Finding> {
        let (cx, b) = (self.cx, self.cx.board());
        if !self.debug_only() {
            return None;
        }
        let fed = |net: NetId| {
            cx.power_tree().made_by(net).is_some()
                || net_pins(b, net).any(|pin| {
                    let part = b.pin(pin).part;
                    part != self.header && cx.fitted(part) && cx.classes().get(part).is_connector()
                })
        };
        let pins: Vec<(PinId, NetId)> = self
            .others
            .iter()
            .copied()
            .filter(|(_, net)| {
                cx.power().is_rail(*net) && !self.supplies.contains(net) && fed(*net)
            })
            .collect();
        let (_, rail) = *pins.first()?;
        let named: Vec<String> = pins
            .iter()
            .map(|(pin, net)| format!("{} on {}", b.pin_name(*pin), b.net(*net).name))
            .collect();
        Some(
            cx.finding(&META)
                .part(self.header)
                .pins(pins.iter().map(|(pin, _)| *pin))
                .related_nets(pins.iter().map(|(_, net)| *net))
                .message(format!(
                    "debug header {} has {}: a probe that gives power there feeds {} against the board's own source",
                    designators(cx, [self.header]),
                    crate::text::and_list(&named),
                    b.net(rail).name
                ))
                .fix("leave the probe's supply pin open; a board powered from the probe takes it through a diode or a load switch")
                .build(),
        )
    }
}

/// A connector a debug probe may plug into. Debug lines on the spare contacts of a USB connector have no VTref.
fn is_header(class: PartClass) -> bool {
    class.is_connector()
        && !matches!(
            class,
            PartClass::Connector {
                kind: Some(
                    ConnectorKind::UsbA
                        | ConnectorKind::UsbB
                        | ConnectorKind::UsbMicro
                        | ConnectorKind::UsbC
                )
            }
        )
}

/// Nets with those joined to them by parts that drop no voltage worth the name
fn joined(cx: &Ctx, nets: Vec<NetId>) -> BTreeSet<NetId> {
    let pass = |link: &Link| {
        matches!(
            link.kind,
            LinkKind::Ferrite | LinkKind::Inductor | LinkKind::Fuse
        ) || link.transparent()
    };
    cx.feeds().region(nets, &pass).into_keys().collect()
}

inventory::submit!(Registered(&Dbg19));

#[cfg(test)]
mod tests {
    #[test]
    fn target_voltage_pins() {
        // J1: VTref behind 1k. J2: VTref on +3V3, the target on +1V8. J3: no supply pin. J4: right, but pin 6 is on +5V. Right:
        // J5 (VTref behind a ferrite), J6 (10k is a pull-up beside a good VTref), J7 (an expansion header), J8 (VTref
        // behind 100 Ω)
        let found = crate::testing::fingerprints(&super::Dbg19, "dbg-19_target_voltage");
        assert_eq!(
            found,
            [
                "DBG-19:part J1|part U1|pin J1.1",
                "DBG-19:part J2|part U2|pin J2.1",
                "DBG-19:part J3|part U3",
                "DBG-19:part J4|pin J4.6",
            ],
            "{found:?}"
        );
    }

    /// 100 Ω is over a limit of 47 Ω, and its rail counts as VTref only up to the limit
    #[test]
    fn accepted_resistor_is_a_setting() {
        let mut opts = crate::RunOptions::default();
        opts.config
            .params
            .insert("DBG-19.series_resistor_min".into(), 47.0);
        let found =
            crate::testing::fingerprints_with(&super::Dbg19, "dbg-19_target_voltage", &opts);
        assert!(
            found.contains(&"DBG-19:part J8|part U8|pin J8.1".to_owned()),
            "{found:?}"
        );
    }
}
