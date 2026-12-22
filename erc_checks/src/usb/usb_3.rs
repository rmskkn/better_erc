//! `USB-3` Exposed SBU with a pull-down stronger than zSBUTermination

use super::{behind_protector, connected, type_c};
use crate::meta::*;
use crate::project_file::intent::UsbUse;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits};
use erc_analysis::connector::{TypeCPin, type_c_pin, type_c_pins};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Usb3;

static META: CheckMeta = CheckMeta {
    id: "USB-3",
    category: "USB",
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
        name: "sbu_termination_min",
        default: 950e3,
        unit: "ohm",
        doc: "the least resistance from SBU to ground that a partner takes for an open contact (zSBUTermination)",
        choices: &[],
    }],
};

/// The way from a contact to ground
struct Load<'c, 'a> {
    cx: &'c Ctx<'a>,
    seen: BTreeSet<NetId>,
    /// The resistors, and the parts in series with them
    parts: BTreeSet<PartId>,
    /// The IC pins with a pull-down of their own, and its resistance
    pins: BTreeSet<PinId>,
}

impl Load<'_, '_> {
    /// The conductance from `net` to ground in siemens, over at most `depth` parts in series: resistors and what
    /// else passes a direct current, port protectors, and the pull-downs inside ICs. A rail, a switch and a value
    /// that does not read end the way.
    fn conductance(&mut self, net: NetId, depth: usize) -> f64 {
        let cx = self.cx;
        let power = cx.power();
        if power.is_ground(net) {
            return f64::INFINITY;
        }
        if depth == 0 || power.is_power_net(net) {
            return 0.0;
        }
        let mut total = 0.0;
        for edge in cx.conduction().edges_at(net) {
            let ohms = match edge.element {
                Element::Resistor(Some(ohms)) => ohms,
                Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => 0.0,
                _ => continue,
            };
            let far = edge.far(net);
            // Several resistors may end on one ground
            if !power.is_ground(far) && !self.seen.insert(far) {
                continue;
            }
            let beyond = self.conductance(far, depth - 1);
            if beyond > 0.0 {
                total += 1.0 / (ohms + 1.0 / beyond);
                self.parts.insert(edge.part);
            }
        }
        let b = cx.board();
        for pin in net_pins(b, net) {
            if let Some(ohms) = pull_down(cx, pin) {
                total += 1.0 / ohms;
                self.pins.insert(pin);
            }
            for far in behind_protector(cx, pin) {
                if !self.seen.insert(far) {
                    continue;
                }
                let beyond = self.conductance(far, depth - 1);
                if beyond > 0.0 {
                    total += beyond;
                    self.parts.insert(b.pin(pin).part);
                }
            }
        }
        total
    }
}

/// The largest resistance that the part data give the pull-down inside a pin
fn pull_down(cx: &Ctx, pin: PinId) -> Option<f64> {
    let pull = &cx.pins().get(pin)?.pull.as_ref()?.value;
    let figure = pull.ohms.as_ref().filter(|_| pull.side == PullSide::Down)?;
    figure
        .max
        .or(figure.typ)
        .or(figure.min)
        .filter(|ohms| ohms.is_finite() && *ohms > 0.0)
}

/// Whether the port may enter an alternate mode, in which SBU has terminations of its own: by the project file, else
/// by SuperSpeed contacts that are wired
fn alternate_mode(cx: &Ctx, connector: PartId) -> bool {
    let b = cx.board();
    let part = b.part(connector);
    let stated = cx
        .config()
        .connectors
        .get(&part.designator)
        .and_then(|facts| facts.usb_uses.as_ref());
    match stated {
        Some(uses) => uses.contains(&UsbUse::AlternateMode),
        None => part.pins.iter().any(|p| {
            type_c_pin(b.pin(*p)) == Some(TypeCPin::SuperSpeed) && connected(cx, *p).is_some()
        }),
    }
}

/// A contact with too strong a pull-down
struct Pulled {
    contact: PinId,
    ohms: f64,
    parts: BTreeSet<PartId>,
    pins: BTreeSet<PinId>,
}

impl Pulled {
    /// `J1.A8 (SBU1) has 100 kΩ to ground over R1 and U2`
    fn shown(&self, cx: &Ctx) -> String {
        let b = cx.board();
        let contact = format!(
            "{} ({})",
            b.pin_name(self.contact),
            b.pin(self.contact).name
        );
        let through = self
            .parts
            .iter()
            .copied()
            .chain(self.pins.iter().map(|p| b.pin(*p).part));
        let over = designators(cx, through);
        if over.is_empty() {
            format!("{contact} is on ground")
        } else {
            let ohms = format_si(self.ohms, Unit::Ohm);
            format!("{contact} has {ohms} to ground over {over}")
        }
    }
}

fn finding(cx: &Ctx, connector: PartId, pulled: &[Pulled]) -> Finding {
    let b = cx.board();
    let min = cx.param(&META, "sbu_termination_min");
    let list: Vec<String> = pulled.iter().map(|p| p.shown(cx)).collect();
    let mut f = cx
        .finding(&META)
        .part(connector)
        .pins(pulled.iter().map(|p| p.contact))
        .message(format!(
            "Type-C {}: {}; below {} a partner that looks at SBU sees a load or liquid, not an open contact",
            b.part(connector).designator,
            and_list(&list),
            format_si(min, Unit::Ohm),
        ));
    for p in pulled {
        f = f
            .related_parts(p.parts.iter().copied())
            .related_pins(p.pins.iter().copied())
            .related_parts(p.pins.iter().map(|q| b.pin(*q).part))
            .input(b.pin_name(p.contact), p.ohms);
        for part in &p.parts {
            let value = cx.values().get(*part);
            if let (Some(ohms), Some(source)) = (value.value, &value.source) {
                f = f.fact(
                    &b.part(*part).designator,
                    format_si(ohms, Unit::Ohm),
                    source.clone(),
                );
            }
        }
        for pin in &p.pins {
            let pull = cx.pins().get(*pin).and_then(|model| model.pull.as_ref());
            if let (Some(ohms), Some(pull)) = (pull_down(cx, *pin), pull) {
                f = f.fact(
                    format!("{} pull-down", b.pin_name(*pin)),
                    format!("{} ({})", format_si(ohms, Unit::Ohm), pull.value.doc),
                    pull.source.clone(),
                );
            }
        }
    }
    f.fact(
        "sbu_termination_min",
        format_si(min, Unit::Ohm),
        cx.param_source(&META, "sbu_termination_min"),
    )
    .input("sbu_termination_min", min)
    .fix("SBU open, a switch in front of the circuit that is off by default, or a pull-down of 1 MΩ or more")
    .build()
}

impl Check for Usb3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The SBU contacts of each Type-C connector that enters no alternate mode: a resistance to ground below
    /// `sbu_termination_min`, over resistors, port protectors and the pull-downs inside IC pins, is a finding, one
    /// per connector
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let min = cx.param(&META, "sbu_termination_min");
        let mut out = Vec::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            if alternate_mode(cx, connector) {
                continue;
            }
            let mut pulled = Vec::new();
            for role in [
                TypeCPin::Sbu { row_b: false },
                TypeCPin::Sbu { row_b: true },
            ] {
                for contact in type_c_pins(cx.board(), connector, role) {
                    let Some(net) = connected(cx, contact) else {
                        continue;
                    };
                    let mut load = Load {
                        cx,
                        seen: BTreeSet::from([net]),
                        parts: BTreeSet::new(),
                        pins: BTreeSet::new(),
                    };
                    let ohms = 1.0 / load.conductance(net, Limits::default().parts_max);
                    if ohms < min {
                        pulled.push(Pulled {
                            contact,
                            ohms,
                            parts: load.parts,
                            pins: load.pins,
                        });
                    }
                }
            }
            if !pulled.is_empty() {
                out.push(finding(cx, connector, &pulled));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Usb3));

#[cfg(test)]
mod tests {
    #[test]
    fn strong_pull_downs() {
        // J1 (100 kΩ, and 10 kΩ behind 200 Ω) and J2 (100 kΩ behind a port protector); J3 (1 MΩ), J4 (open), J5
        // (alternate mode by the project file) and J6 (behind an analog switch) quiet
        let found = crate::testing::fingerprints(&super::Usb3, "usb-3_sbu_pull_downs");
        assert_eq!(
            found,
            [
                "USB-3:part J1|pin J1.A8|pin J1.B8",
                "USB-3:part J2|pin J2.A8"
            ],
            "{found:?}"
        );
    }
}
