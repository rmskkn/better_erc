//! `HS-8` Protection part with too much capacitance for the line it is on

use super::hs_12::{Bus, lane};
use super::hs_hdmi::{HdmiContact, hdmi_contact};
use super::pair_links::{MAX_HOPS, UsbPort, is_usb_connector, line_paths, usb_ports};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::connector::{TypeCPin, type_c_pin};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs8;

static META: CheckMeta = CheckMeta {
    id: "HS-8",
    category: "HS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        MAX_HOPS,
        Param {
            name: "series_max",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistance between a USB transceiver and a protection part on its line",
            choices: &[],
        },
        Param {
            name: "high_speed_rate",
            default: 480e6,
            unit: "bit/s",
            doc: "the bit rate from which a USB 2.0 port is judged",
            choices: &[],
        },
        Param {
            name: "usb2_max",
            default: 4e-12,
            unit: "F",
            doc: "the highest capacitance a protection part may add to a line of a USB 2.0 high-speed port",
            choices: &[],
        },
        Param {
            name: "hdmi_max",
            default: 1.2e-12,
            unit: "F",
            doc: "the highest capacitance a protection part may add to a TMDS line of HDMI",
            choices: &[],
        },
        Param {
            name: "lane_max",
            default: 0.5e-12,
            unit: "F",
            doc: "the highest capacitance a protection part may add to a line of a USB 3 or PCIe lane",
            choices: &[],
        },
    ],
};

/// The bus a net belongs to, the setting with its limit, and the connector or IC its line goes to
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Line {
    bus: &'static str,
    limit: &'static str,
    at: Option<PartId>,
}

/// Protection parts of one database entry on the lines of one port
#[derive(Default)]
struct Load {
    parts: BTreeSet<PartId>,
    nets: BTreeSet<NetId>,
}

impl Check for Hs8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Parts whose data states the capacitance they add to a line, on USB 2.0 ports known to run at high speed, HDMI
    /// pairs, and USB 3 and PCIe lanes
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let usb = usb_lines(cx);
        let mut loads: BTreeMap<(Line, &str), (&Figure, Load)> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            let Some(entry) = cx.part_data().get(part) else {
                continue;
            };
            let Some(figure) = entry.data.figures.get("line_capacitance") else {
                continue;
            };
            let Some(farads) = figure.typ.or(figure.max) else {
                continue;
            };
            let nets: BTreeSet<NetId> = b
                .part(part)
                .pins
                .iter()
                .filter_map(|p| b.pin(*p).net)
                .filter(|n| !cx.power().is_power_net(*n))
                .collect();
            for net in nets {
                let line = usb.get(&net).copied().or_else(|| lane_line(cx, net, part));
                let Some(line) = line.filter(|l| farads > cx.param(&META, l.limit)) else {
                    continue;
                };
                let (_, load) = loads
                    .entry((line, entry.entry.as_str()))
                    .or_insert_with(|| (figure, Load::default()));
                load.parts.insert(part);
                load.nets.insert(net);
            }
        }
        loads
            .into_iter()
            .map(|((line, entry), (figure, load))| finding(cx, line, entry, figure, load))
            .collect()
    }
}

/// The lines of the USB 2.0 ports that run at high speed, by the project file's speed of a line, else by the part
/// data of the transceivers
fn usb_lines(cx: &Ctx) -> BTreeMap<NetId, Line> {
    let max_hops = cx.param(&META, "max_hops") as usize;
    let series_max = cx.param(&META, "series_max");
    let mut out = BTreeMap::new();
    for port in usb_ports(cx, max_hops) {
        let nets: BTreeSet<NetId> = port
            .lines
            .iter()
            .flat_map(|l| line_paths(cx, l.net, &[Mode::Logic], max_hops))
            .filter(|p| p.ohms.is_none_or(|o| o <= series_max))
            .map(|p| p.end)
            .collect();
        let fast = rate(cx, &port, &nets).is_some_and(|r| r >= cx.param(&META, "high_speed_rate"));
        if !fast {
            continue;
        }
        for net in nets {
            out.entry(net).or_insert(Line {
                bus: "USB 2.0 high-speed",
                limit: "usb2_max",
                at: Some(port.far),
            });
        }
    }
    out
}

/// The bit rate a port may run at; `None` when an IC at one end does not state it
fn rate(cx: &Ctx, port: &UsbPort, nets: &BTreeSet<NetId>) -> Option<f64> {
    let stated = nets
        .iter()
        .filter_map(|n| cx.project_net(*n)?.speed)
        .reduce(f64::max);
    if stated.is_some() {
        return stated;
    }
    let of = |part: PartId| cx.part_data().get(part)?.data.figures.get("usb_rate")?.max;
    let own = of(port.phy)?;
    if cx.classes().get(port.far).is_connector() {
        Some(own)
    } else {
        Some(own.min(of(port.far)?))
    }
}

/// The HDMI pair or lane a net is one line of, by an HDMI connector's contact, the net's name or the name of a pin on
/// it that is not the protection part's
fn lane_line(cx: &Ctx, net: NetId, protection: PartId) -> Option<Line> {
    let b = cx.board();
    let max_hops = cx.param(&META, "max_hops") as usize;
    let others = || net_pins(b, net).filter(move |p| b.pin(*p).part != protection);
    let name = b.net(net).name.rsplit('/').next().unwrap_or_default();
    let superspeed = others().any(|p| {
        is_usb_connector(cx.classes().get(b.pin(p).part))
            && type_c_pin(b.pin(p)) == Some(TypeCPin::SuperSpeed)
    });
    let (bus, limit) = if others().any(|p| hdmi_contact(cx, p) == Some(HdmiContact::Tmds)) {
        ("HDMI", "hdmi_max")
    } else if superspeed {
        ("USB 3", "lane_max")
    } else {
        let (bus, _) = lane(name).or_else(|| others().find_map(|p| lane(&b.pin(p).name)))?;
        if bus == Bus::Sata {
            return None;
        }
        (bus.name(), "lane_max")
    };
    let at = line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops)
        .iter()
        .flat_map(|path| net_pins(b, path.end))
        .map(|p| b.pin(p).part)
        .find(|p| *p != protection && cx.fitted(*p) && cx.classes().get(*p).is_connector());
    Some(Line { bus, limit, at })
}

fn finding(cx: &Ctx, line: Line, entry: &str, figure: &Figure, load: Load) -> Finding {
    let b = cx.board();
    let limit = cx.param(&META, line.limit);
    let farads = figure.typ.or(figure.max).unwrap_or_default();
    let (has, most) = (
        format_si(farads, Unit::Farad),
        format_si(limit, Unit::Farad),
    );
    let at = line.at.map_or_else(String::new, |part| {
        format!(" at {}", b.part(part).designator)
    });
    let names = designators(cx, load.parts.iter().copied());
    cx.finding(&META)
        .parts(load.parts)
        .nets(load.nets)
        .related_parts(line.at)
        .message(format!(
            "{names} ({entry}): {has} on each protected line of the {} link{at}, over the {most} that such a line takes",
            line.bus
        ))
        .fact(
            format!("{entry} line capacitance"),
            &has,
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        )
        .fact(
            format!("{} limit", line.bus),
            most,
            cx.param_source(&META, line.limit),
        )
        .input(format!("{entry}.line_capacitance"), farads)
        .input(line.limit, limit)
        .fix(format!(
            "take a protection part that its datasheet rates for {}, and place it at the connector",
            line.bus
        ))
        .build()
}

inventory::submit!(Registered(&Hs8));

#[cfg(test)]
mod tests {
    #[test]
    fn protection_capacitance() {
        // 152 pF parts on the high-speed ports J1 (by U1's data) and J4 (by the project file) and on a pair of the
        // HDMI connector J5, 0.8 pF on the USB 3 lane at J6. Right: 0.8 pF at J2 and on the other HDMI pairs, and
        // 152 pF at the full-speed port J3
        let found = crate::testing::fingerprints(&super::Hs8, "hs-8_line_capacitance");
        assert_eq!(
            found,
            [
                "HS-8:net /A_DM|net /A_DP|part D1|part D2",
                "HS-8:net /D_DM|net /D_DP|part D6|part D7",
                "HS-8:net /E_D0_N|net /E_D0_P|part D8|part D9",
                "HS-8:net /F_TX_N|net /F_TX_P|part D11",
            ],
            "{found:?}"
        );
    }
}
