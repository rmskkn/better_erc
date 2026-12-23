//! `CLK-16` RTC in use with no backup source or no 32 kHz crystal

use super::clk_parts::texts;
use crate::meta::*;
use crate::mux::mux_pins::{functions, reached, shown};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element, Mode};
use erc_analysis::feed::SourceKind;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::power::RailKind;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Clk16;

static META: CheckMeta = CheckMeta {
    id: "CLK-16",
    category: "CLK",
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
    params: &[Param {
        name: "supercap_min",
        default: 0.01,
        unit: "F",
        doc: "the least capacitance on VBAT that counts as a backup source",
        choices: &[],
    }],
};

/// The project file key that says the product keeps the time
const KEY: &str = "intent.keeps_time";

/// Most parts between VBAT and its source, and between a clock source and the oscillator pin
const PARTS_MAX: usize = 4;

/// Most converters followed from VBAT to where the board's power comes from
const CONVERTERS_MAX: usize = 4;

/// An MCU with a supply pin for its RTC
struct Rtc {
    mcu: PartId,
    vbat: PinId,
    /// The nets VBAT is supplied through, its own first, up to the rails converters make
    nets: Vec<NetId>,
    /// The input of the 32 kHz oscillator, when the symbol has it
    crystal: Option<PinId>,
}

impl Check for Clk16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MCUs with a VBAT pin. A battery that supplies nothing else shows the RTC in use: without a clock source on
    /// the 32 kHz oscillator input it is a finding. Where the project says that the product keeps the time, a missing
    /// crystal is one too, and a VBAT that only a converter's rail supplies, with no battery in front of it. A board
    /// with an RTC of its own keeps the time there. An unconnected VBAT is `RAIL-1`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let clocks = rtcs(cx);
        let kept_elsewhere = has_rtc_part(cx)
            || clocks.iter().any(|rtc| {
                rtc.battery(cx).is_some() && rtc.crystal.is_some_and(|pin| clocked(cx, pin))
            });
        let keeps_time = cx.config().intent.keeps_time == Some(true) && !kept_elsewhere;
        let mut out = Vec::new();
        for rtc in &clocks {
            let battery = rtc.battery(cx).filter(|_| rtc.is_only_load(cx));
            if let Some(pin) = rtc.crystal
                && (battery.is_some() || keeps_time)
                && !clocked(cx, pin)
            {
                out.push(no_crystal(cx, rtc, pin, battery));
            }
            if keeps_time && let Some(rail) = rtc.lost_with(cx) {
                out.push(no_backup(cx, rtc, rail));
            }
        }
        out
    }
}

fn rtcs(cx: &Ctx) -> Vec<Rtc> {
    let b = cx.board();
    let mut out = Vec::new();
    for mcu in cx.view().fitted_components() {
        if !cx.classes().get(mcu).is_programmable() {
            continue;
        }
        let vbat = cx
            .pins()
            .of_part(cx.view(), mcu, |what| what == PinUse::Supply)
            .find(|pin| b.pin(*pin).name.eq_ignore_ascii_case("VBAT"));
        let Some((vbat, net)) = vbat.and_then(|pin| Some((pin, b.pin(pin).net?))) else {
            continue;
        };
        let crystal = b.part(mcu).pins.iter().copied().find(|pin| {
            functions(cx, *pin).is_some_and(|signals| {
                signals
                    .iter()
                    .any(|s| s.peripheral == "RCC" && s.signal == "OSC32_IN")
            })
        });
        out.push(Rtc {
            mcu,
            vbat,
            nets: supplied_through(cx, net),
            crystal,
        });
    }
    out
}

/// The nets joined to `net` by resistors, diodes, ferrites and closed jumpers, up to the rails that converters make
fn supplied_through(cx: &Ctx, net: NetId) -> Vec<NetId> {
    joined(cx, net, |_, _| true)
}

/// The nets joined to `net` as in [`supplied_through`], through the diodes that `passes` accepts from the net on
/// their one side
fn joined(cx: &Ctx, net: NetId, passes: impl Fn(NetId, &Edge) -> bool) -> Vec<NetId> {
    let mut nets = vec![(net, 0)];
    let mut next = 0;
    while let Some(&(net, parts)) = nets.get(next) {
        next += 1;
        if parts >= PARTS_MAX || cx.power_tree().made_by(net).is_some() {
            continue;
        }
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            let joins = match edge.element {
                Element::Resistor(_)
                | Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse => true,
                Element::Diode => passes(net, edge),
                _ => false,
            };
            if joins && !cx.power().is_ground(far) && nets.iter().all(|(n, _)| *n != far) {
                nets.push((far, parts + 1));
            }
        }
    }
    nets.into_iter().map(|(net, _)| net).collect()
}

/// The battery on a net
fn battery_on(cx: &Ctx, net: NetId) -> Option<PartId> {
    cx.feeds()
        .sources_on(net)
        .iter()
        .find(|s| s.kind == SourceKind::Battery && cx.fitted(s.part))
        .map(|s| s.part)
}

impl Rtc {
    fn battery(&self, cx: &Ctx) -> Option<PartId> {
        self.nets.iter().find_map(|net| battery_on(cx, *net))
    }

    /// Whether VBAT is all that its battery supplies: no converter and no other part takes power on the way. A rail
    /// that a diode keeps the battery's current out of is not on the way.
    fn is_only_load(&self, cx: &Ctx) -> bool {
        let tree = cx.power_tree();
        let Some(cell) = self.nets.iter().find(|n| battery_on(cx, **n).is_some()) else {
            return false;
        };
        joined(cx, *cell, |net, diode| diode.a == net)
            .iter()
            .filter(|net| tree.made_by(**net).is_none())
            .all(|net| {
                tree.converters.iter().all(|c| !c.inputs.contains(net))
                    && tree
                        .loads
                        .get(net)
                        .is_none_or(|pins| pins.iter().all(|pin| *pin == self.vbat))
            })
    }

    /// The converter's rail that VBAT depends on, when the power it is made from may go and nothing else holds VBAT.
    /// `None` too where a connector or a rail of unknown origin may bring a battery.
    fn lost_with(&self, cx: &Ctx) -> Option<NetId> {
        let b = cx.board();
        let tree = cx.power_tree();
        let mut rail = None;
        for &net in &self.nets {
            if battery_on(cx, net).is_some() || self.has_supercap(cx, net) {
                return None;
            }
            if tree.made_by(net).is_some() {
                if behind_battery(cx, net) {
                    return None;
                }
                rail = rail.or(Some(net));
                continue;
            }
            let from_outside = net_pins(b, net).any(|pin| {
                let part = b.pin(pin).part;
                cx.fitted(part) && cx.classes().get(part).is_connector()
            });
            if from_outside {
                return None;
            }
        }
        rail
    }

    fn has_supercap(&self, cx: &Ctx, net: NetId) -> bool {
        let least = cx.param(&META, "supercap_min");
        cx.conduction()
            .edges_at(net)
            .any(|edge| match edge.element {
                Element::Capacitor(farads) => farads.is_none_or(|f| f >= least),
                _ => false,
            })
    }
}

/// Whether a battery, or a rail named or stated as one, supplies the converters that make a rail
fn behind_battery(cx: &Ctx, rail: NetId) -> bool {
    let is_battery = |net: NetId| {
        battery_on(cx, net).is_some()
            || cx
                .power()
                .rails
                .get(&net)
                .is_some_and(|r| r.kind == RailKind::Battery)
    };
    let mut seen = BTreeSet::from([rail]);
    let mut rails = vec![rail];
    for _ in 0..CONVERTERS_MAX {
        let inputs: BTreeSet<NetId> = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| c.output.is_some_and(|net| rails.contains(&net)))
            .flat_map(|c| c.inputs.iter().copied())
            .flat_map(|net| supplied_through(cx, net))
            .filter(|net| seen.insert(*net))
            .collect();
        if inputs.iter().any(|net| is_battery(*net)) {
            return true;
        }
        rails = inputs.into_iter().collect();
    }
    false
}

/// Whether something that may clock the oscillator pin is on its line
fn clocked(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let own = b.pin(pin).part;
    b.pin(pin)
        .net
        .into_iter()
        .flat_map(|net| reached(cx, net, Mode::Ac, PARTS_MAX))
        .flat_map(|net| net_pins(b, net))
        .map(|p| b.pin(p).part)
        .any(|part| {
            let class = cx.classes().get(part);
            part != own
                && cx.fitted(part)
                && (class == PartClass::Crystal || class.is_ic() || class.is_connector())
        })
}

/// Whether the board has an RTC beside the MCU's own
fn has_rtc_part(cx: &Ctx) -> bool {
    cx.view().fitted_components().any(|part| {
        let class = cx.classes().get(part);
        class.is_ic()
            && !class.is_programmable()
            && texts(cx, part).iter().any(|(text, _)| {
                let text = text.to_lowercase();
                text.contains("real-time clock")
                    || text.contains("real time clock")
                    || text
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|word| word == "rtc")
            })
    })
}

/// The project file's statement that the product keeps the time
fn stated(cx: &Ctx) -> Provenance {
    Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: KEY.to_owned(),
    }
}

fn no_crystal(cx: &Ctx, rtc: &Rtc, pin: PinId, battery: Option<PartId>) -> Finding {
    let b = cx.board();
    let mcu = &b.part(rtc.mcu).designator;
    let f = cx.finding(&META).pin(pin).related_pins([rtc.vbat]);
    let f = match battery {
        Some(battery) => f
            .related_parts([battery])
            .message(format!(
                "{} backs up the RTC of {mcu}, which has no 32.768 kHz crystal on {}",
                designators(cx, [battery]),
                shown(b, pin)
            ))
            .fact(
                format!("{} backup source", shown(b, rtc.vbat)),
                &b.part(battery).designator,
                Provenance::Derived {
                    rule: "battery that supplies nothing else".to_owned(),
                },
            ),
        None => f
            .message(format!(
                "the product keeps the time, but the RTC of {mcu} has no 32.768 kHz crystal on {}",
                shown(b, pin)
            ))
            .fact("keeps time", "yes", stated(cx)),
    };
    f.fix("a 32.768 kHz crystal on the low-speed oscillator pins; the internal RC oscillator is off by percent")
        .build()
}

fn no_backup(cx: &Ctx, rtc: &Rtc, rail: NetId) -> Finding {
    let b = cx.board();
    cx.finding(&META)
        .pin(rtc.vbat)
        .related_nets([rail])
        .message(format!(
            "the product keeps the time, but only {} supplies {}: the RTC loses it when the power goes",
            b.net(rail).name,
            shown(b, rtc.vbat)
        ))
        .fact("keeps time", "yes", stated(cx))
        .fix("a coin cell or a supercapacitor on VBAT, or an RTC part with one")
        .build()
}

inventory::submit!(Registered(&Clk16));

#[cfg(test)]
mod tests {
    #[test]
    fn backed_up_without_a_crystal() {
        // BT1 keeps U1's RTC, whose oscillator pins are open. Right: U2 with a crystal, U3 whose cell also runs a
        // regulator, U4 with VBAT on +3V3. BT4 keeps U6's RTC through D1, and D2 brings the +3V6 of J1 to it, which
        // the cell cannot supply
        let found = crate::testing::fingerprints(&super::Clk16, "clk-16_rtc_without_crystal");
        assert_eq!(found, ["CLK-16:pin U1.3", "CLK-16:pin U6.3"], "{found:?}");
    }

    #[test]
    fn time_lost_without_power() {
        // The project keeps the time: U1 has VBAT on the regulator's +3V3 and no crystal
        let found = crate::testing::fingerprints(&super::Clk16, "clk-16_time_lost");
        assert_eq!(found, ["CLK-16:pin U1.1", "CLK-16:pin U1.3"], "{found:?}");
    }
}
