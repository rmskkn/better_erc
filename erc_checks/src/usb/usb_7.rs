//! `USB-7` More than one Rd or Rp on a CC line

use super::usb_vbus_ports::{CcController, cc_controllers, cc_lines};
use super::{cc_path, type_c};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::feed::LinkKind;
use erc_analysis::pull::{Pull, pulls};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Usb7;

static META: CheckMeta = CheckMeta {
    id: "USB-7",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[
        Param {
            name: "rd",
            default: 5100.0,
            unit: "ohm",
            doc: "the sink termination Rd",
            choices: &[],
        },
        Param {
            name: "tolerance",
            default: 0.2,
            unit: "",
            doc: "how far a pull-down may be from `rd` and still be an Rd, as a fraction",
            choices: &[],
        },
        Param {
            name: "rp_max",
            default: 100e3,
            unit: "ohm",
            doc: "the largest pull-up taken for an Rp (56 kΩ is the largest the standard has)",
            choices: &[],
        },
    ],
};

/// The resistors that always pull a CC line, with their values
#[derive(Default)]
struct Fixed {
    up: BTreeMap<PartId, f64>,
    down: BTreeMap<PartId, f64>,
}

/// The resistors from the nets of a CC line to a rail and to a ground. One that something switches, or whose value
/// does not read, is left out.
fn fixed(cx: &Ctx, line: &BTreeSet<NetId>) -> Fixed {
    let mut out = Fixed::default();
    let ohms = |part: PartId| Some((part, cx.values().get(part).value?));
    for net in line {
        let on = pulls(
            cx.view(),
            cx.classes(),
            cx.values(),
            cx.power(),
            cx.feeds(),
            *net,
        );
        // A pull behind a series part is on another net of the line, or behind a part the line does not pass
        let own = |p: &&Pull| p.via.is_none();
        out.up
            .extend(on.up.iter().filter(own).filter_map(|p| ohms(p.part)));
        out.down
            .extend(on.down.iter().filter(own).filter_map(|p| ohms(p.part)));
    }
    out
}

/// Whether a jumper joins two nets of the line: it may be left open, so what is behind it may not be on the line
fn over_jumper(cx: &Ctx, line: &BTreeSet<NetId>) -> bool {
    cx.feeds()
        .links
        .iter()
        .any(|l| l.kind == LinkKind::Jumper && line.contains(&l.a) && line.contains(&l.b))
}

/// Two terminations on one CC line
enum Double {
    /// A fixed Rd and the controllers that switch their own on
    Controller(Vec<PartId>, Vec<CcController>),
    /// Fixed pull-downs, with the resistance they make together
    Rd(Vec<PartId>, f64),
    /// Fixed pull-ups
    Rp(Vec<PartId>),
}

fn doubles(cx: &Ctx, line: &BTreeSet<NetId>) -> Vec<Double> {
    let (rd, tolerance) = (cx.param(&META, "rd"), cx.param(&META, "tolerance"));
    let rp_max = cx.param(&META, "rp_max");
    let pulls = fixed(cx, line);
    let mut out = Vec::new();
    let is_rd = |ohms: f64| (ohms - rd).abs() <= rd * tolerance;
    let terminations: Vec<PartId> = pulls
        .down
        .iter()
        .filter(|(_, v)| is_rd(**v))
        .map(|(p, _)| *p)
        .collect();
    let controllers = cc_controllers(cx, line);
    let together = 1.0 / pulls.down.values().map(|v| 1.0 / v).sum::<f64>();
    if !terminations.is_empty() && !controllers.is_empty() {
        out.push(Double::Controller(terminations, controllers));
    } else if !terminations.is_empty() && pulls.down.len() >= 2 && together < rd * (1.0 - tolerance)
    {
        out.push(Double::Rd(pulls.down.keys().copied().collect(), together));
    }
    let up: Vec<PartId> = pulls
        .up
        .iter()
        .filter(|(_, v)| **v <= rp_max)
        .map(|(p, _)| *p)
        .collect();
    if up.len() >= 2 {
        out.push(Double::Rp(up));
    }
    out
}

/// The finding on a doubled termination of the CC contact `contact` on `net`
fn finding(cx: &Ctx, (contact, net): (PinId, NetId), double: Double) -> Finding {
    let b = cx.board();
    let name = &b.net(net).name;
    let port = b.pin(contact).part;
    let mut f = cx
        .finding(&META)
        .net(net)
        .related_parts([port])
        .related_pins([contact]);
    let j = &b.part(port).designator;
    let rd = format_si(cx.param(&META, "rd"), Unit::Ohm);
    let (resistors, message, fix, params) = match double {
        Double::Controller(resistors, controllers) => {
            let pins: Vec<PinId> = controllers.iter().map(|c| c.pin).collect();
            for c in &controllers {
                let source = if c.ucpd {
                    Provenance::Derived {
                        rule: "a UCPD switches its own Rd onto its CC pins".into(),
                    }
                } else {
                    Provenance::Assumed {
                        rule: "an IC's pin named CC terminates the line itself".into(),
                    }
                };
                f = f.part(c.part).related_pins([c.pin]).fact(
                    format!("{} termination", b.pin_name(c.pin)),
                    "Rd",
                    source,
                );
            }
            let message = format!(
                "{name} of Type-C {j} has the fixed Rd {} beside {}, which switches on an Rd of its own: two in \
                 parallel are about half of {rd}, and a source may take the port for a powered cable",
                designators(cx, resistors.iter().copied()),
                pin_list(cx, &pins),
            );
            (
                resistors,
                message,
                "no fixed Rd where a controller terminates CC; its dead-battery Rd covers the unpowered board",
                &["rd", "tolerance"][..],
            )
        }
        Double::Rd(resistors, together) => {
            let message = format!(
                "{name} of Type-C {j} has the pull-downs {}, together {}, where {rd} is the whole Rd: a source may \
                 take the port for a powered cable",
                designators(cx, resistors.iter().copied()),
                format_si(together, Unit::Ohm),
            );
            (
                resistors,
                message,
                "one 5.1 kΩ resistor from each CC pin to GND",
                &["rd", "tolerance"][..],
            )
        }
        Double::Rp(resistors) => {
            let message = format!(
                "{name} of Type-C {j} has the pull-ups {}: together they advertise more current than either is \
                 meant to",
                designators(cx, resistors.iter().copied()),
            );
            (
                resistors,
                message,
                "one Rp on each CC pin, for the current the port can give",
                &["rp_max"][..],
            )
        }
    };
    f = f.parts(resistors.iter().copied()).message(message).fix(fix);
    for part in &resistors {
        let value = cx.values().get(*part);
        if let (Some(ohms), Some(source)) = (value.value, &value.source) {
            f = f.fact(
                &b.part(*part).designator,
                format_si(ohms, Unit::Ohm),
                source.clone(),
            );
        }
    }
    for param in params {
        let value = cx.param(&META, param);
        let shown = if *param == "tolerance" {
            value.to_string()
        } else {
            format_si(value, Unit::Ohm)
        };
        f = f.fact(*param, shown, cx.param_source(&META, param));
    }
    f.build()
}

impl Check for Usb7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each CC line of a Type-C connector, through series resistors and port protectors: a fixed Rd beside an IC pin
    /// that terminates CC itself, several pull-downs that make less than an Rd, or two pull-ups. One finding per
    /// line, also where it joins two connectors. A pull-up beside a pull-down is `IO-16`'s to judge.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut done: BTreeSet<NetId> = BTreeSet::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            for (contact, net) in cc_lines(cx, connector) {
                if done.contains(&net) {
                    continue;
                }
                let line = cc_path(cx, net);
                done.extend(&line);
                if over_jumper(cx, &line) {
                    continue;
                }
                out.extend(
                    doubles(cx, &line)
                        .into_iter()
                        .map(|double| finding(cx, (contact, net), double)),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Usb7));

#[cfg(test)]
mod tests {
    #[test]
    fn doubled_terminations() {
        // J1 has a fixed Rd beside U1's UCPD, J2 two Rd on CC1, J3 two Rp on CC1, J9 a fixed Rd beside U9's
        // UCPD behind the port protector U10; J4 (one Rd), J5 (UCPD alone), J6
        // (one Rp) and J7 with J8 (one line with an Rp and an Rd) quiet
        let found = crate::testing::fingerprints(&super::Usb7, "usb-7_two_terminations");
        assert_eq!(
            found,
            [
                "USB-7:net /CC1_1|part R11|part U1",
                "USB-7:net /CC1_2|part R21|part R23",
                "USB-7:net /CC1_3|part R31|part R33",
                "USB-7:net /CC1_9|part R91|part U9",
                "USB-7:net /CC2_1|part R12|part U1"
            ],
            "{found:?}"
        );
    }
}
