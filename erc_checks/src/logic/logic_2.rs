//! `LOGIC-2` IO going to two MCUs or SoCs

use crate::meta::*;
use crate::text::{designators, first_of, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, states};
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{EcadPinType, NetId, PartId, PinId, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Logic2;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-2",
    category: "LOGIC",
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
    overlaps: &["SHORT-7"],
    params: &[Param {
        name: "series_min",
        default: 100.0,
        unit: "ohm",
        doc: "the least series resistance between two controllers that limits the current when both drive",
        choices: &[],
    }],
};

/// Most lines a message names
const LINES_SHOWN: usize = 4;

/// The nets that no more than a small resistance lies between, with the pins of the fitted parts on them
struct Line {
    nets: Vec<NetId>,
    pins: Vec<PinId>,
}

impl Check for Logic2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two cases on the lines between the pins of two controllers. A button or interrupt output that a controller
    /// reads and that also resets another one, unless the net is named as a reset: one finding per line. And lines
    /// that a further part listens to and two controllers can drive: one finding per set of controllers. A line
    /// between the controllers alone is a link between them, and I2C lines are only ever pulled low.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut shared: BTreeMap<BTreeSet<PartId>, Vec<Line>> = BTreeMap::new();
        for line in lines(cx) {
            if let Some(finding) = event_resets(cx, &line) {
                out.push(finding);
            } else if let Some(controllers) = drivers_of_shared(cx, &line) {
                shared.entry(controllers).or_default().push(line);
            }
        }
        out.extend(
            shared
                .into_iter()
                .map(|(controllers, lines)| shared_lines(cx, &controllers, &lines)),
        );
        out
    }
}

/// The lines with a pin of a controller, each once
fn lines(cx: &Ctx) -> Vec<Line> {
    let b = cx.board();
    let mut done: BTreeSet<NetId> = BTreeSet::new();
    let mut out = Vec::new();
    for start in (0..b.nets.len()).map(NetId::from_index) {
        if cx.power().is_power_net(start) || !done.insert(start) {
            continue;
        }
        let mut nets = vec![start];
        let mut next = 0;
        while let Some(&net) = nets.get(next) {
            next += 1;
            for edge in cx.conduction().edges_at(net) {
                let far = edge.far(net);
                if joins(cx, edge.element) && !cx.power().is_power_net(far) && done.insert(far) {
                    nets.push(far);
                }
            }
        }
        let pins: Vec<PinId> = nets
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .filter(|p| cx.fitted(b.pin(*p).part) && !b.pin(*p).no_connect)
            .collect();
        if pins.iter().any(|p| of_controller(cx, *p)) {
            out.push(Line { nets, pins });
        }
    }
    out
}

fn joins(cx: &Ctx, element: Element) -> bool {
    match element {
        Element::Resistor(ohms) => ohms.is_some_and(|r| r < cx.param(&META, "series_min")),
        Element::Ferrite | Element::Short => true,
        _ => false,
    }
}

fn of_controller(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    cx.classes().get(part).is_programmable()
}

/// A controller's pin that firmware or a bitstream can drive
fn is_port(cx: &Ctx, pin: PinId) -> bool {
    of_controller(cx, pin)
        && matches!(
            cx.pins().what(pin),
            None | Some(PinUse::Gpio | PinUse::Data | PinUse::ChipSelect { .. })
        )
        && matches!(
            cx.pins().drive(pin),
            Some(Drive::PushPull | Drive::Tristate | Drive::Bidirectional)
        )
}

fn parts_of(cx: &Ctx, pins: &[PinId]) -> BTreeSet<PartId> {
    pins.iter().map(|p| cx.board().pin(*p).part).collect()
}

/// A button or an interrupt output that resets one controller while another one reads it
fn event_resets(cx: &Ctx, line: &Line) -> Option<Finding> {
    let b = cx.board();
    let named_reset = line.nets.iter().any(|net| {
        let name = &b.net(*net).name;
        states(name, PinFunction::Reset) || states(name, PinFunction::Enable)
    });
    if named_reset {
        return None;
    }
    let resets: Vec<PinId> = line
        .pins
        .iter()
        .copied()
        .filter(|p| {
            of_controller(cx, *p) && matches!(cx.pins().what(*p), Some(PinUse::Reset { .. }))
        })
        .collect();
    let reset_parts = parts_of(cx, &resets);
    let readers: Vec<PinId> = line
        .pins
        .iter()
        .copied()
        .filter(|p| is_port(cx, *p) && !reset_parts.contains(&b.pin(*p).part))
        .collect();
    let first = *resets.first()?;
    if readers.is_empty() {
        return None;
    }
    let flags: Vec<PinId> = line
        .pins
        .iter()
        .copied()
        .filter(|p| {
            !of_controller(cx, *p)
                && cx.pins().what(*p) == Some(PinUse::Interrupt)
                && cx.pins().drive(*p) != Some(Drive::Input)
        })
        .collect();
    let buttons: BTreeSet<PartId> = line
        .nets
        .iter()
        .flat_map(|net| cx.conduction().edges_at(*net))
        .filter(|e| e.element == Element::Switch && cx.classes().get(e.part).is_switch())
        .map(|e| e.part)
        .collect();
    let source = if !buttons.is_empty() {
        designators(cx, buttons.iter().copied())
    } else if !flags.is_empty() {
        pin_list(cx, &flags)
    } else {
        return None;
    };
    let net = b.pin(first).net?;
    Some(
        cx.finding(&META)
            .net(net)
            .pins(resets.iter().copied())
            .pins(readers.iter().copied())
            .related_parts(buttons)
            .related_pins(flags)
            .message(format!(
                "{source} signals {} and also resets {} by {}: each signal on {} restarts {}",
                pin_list(cx, &readers),
                designators(cx, reset_parts.iter().copied()),
                pin_list(cx, &resets),
                b.net(net).name,
                designators(cx, reset_parts.iter().copied()),
            ))
            .fix("take the signal to a port of each controller and give the reset input a line of its own, or name the net as a reset when the restart is meant")
            .build(),
    )
}

/// The controllers that can drive a line a further part listens to, when there are two or more
fn drivers_of_shared(cx: &Ctx, line: &Line) -> Option<BTreeSet<PartId>> {
    let ports: Vec<PinId> = line
        .pins
        .iter()
        .copied()
        .filter(|p| is_port(cx, *p))
        .collect();
    let controllers = parts_of(cx, &ports);
    let i2c = cx
        .i2c()
        .buses
        .iter()
        .any(|bus| line.nets.contains(&bus.scl) || line.nets.contains(&bus.sda));
    if controllers.len() < 2 || i2c {
        return None;
    }
    let others: Vec<Drive> = line
        .pins
        .iter()
        .filter(|p| {
            let class = cx.classes().get(cx.board().pin(**p).part);
            class.is_ic() && !class.is_programmable()
        })
        .filter_map(|p| cx.pins().drive(*p))
        .collect();
    let listens = |d: &Drive| matches!(d, Drive::Input | Drive::Bidirectional);
    (!others.is_empty() && others.iter().all(listens)).then_some(controllers)
}

/// The lines several controllers can drive at once
fn shared_lines(cx: &Ctx, controllers: &BTreeSet<PartId>, lines: &[Line]) -> Finding {
    let b = cx.board();
    let names: Vec<&str> = lines
        .iter()
        .filter_map(|line| Some(b.net(*line.nets.first()?).name.as_str()))
        .collect();
    let mut f = cx
        .finding(&META)
        .parts(controllers.iter().copied())
        .related_nets(lines.iter().flat_map(|line| line.nets.iter().copied()))
        .message(format!(
            "{} can each drive {}, which other parts listen to, with less than {} Ω between them: two that drive at once short their outputs together",
            designators(cx, controllers.iter().copied()),
            first_of(&names, LINES_SHOWN),
            cx.param(&META, "series_min"),
        ))
        .fix("one controller that owns the lines, a series resistor in front of each other one, or a buffer whose output enable decides who drives");
    for name in names {
        f = f.input("line", name);
    }
    for net in lines.iter().flat_map(|line| &line.nets) {
        f = f.covers(shorted_ios(cx, *net));
    }
    f.build()
}

/// The subjects of `SHORT-7` on a net: the net and the IO pins of the controllers on it, by their type
fn shorted_ios(cx: &Ctx, net: NetId) -> Vec<Subject> {
    let b = cx.board();
    let io = net_pins(b, net).filter(|p| {
        cx.fitted(b.pin(*p).part)
            && of_controller(cx, *p)
            && matches!(
                b.pin(*p).etype.get(),
                Some(EcadPinType::Bidirectional | EcadPinType::TriState)
            )
    });
    std::iter::once(Subject::Net(cx.board_id, net))
        .chain(io.map(|p| Subject::Pin(cx.board_id, p)))
        .collect()
}

inventory::submit!(Registered(&Logic2));

#[cfg(test)]
mod tests {
    #[test]
    fn lines_of_two_controllers() {
        // The button SW1 also resets U2, the interrupt of U3 also resets U5, and U1 and U2 both drive the clock and
        // data of U4. Right: the button SW2 on ports of both, SW3 on a net named as a reset, a link between U1 and U2
        // alone, and a latch line with 330 Ω in front of U2
        let found = crate::testing::fingerprints(&super::Logic2, "logic-2_two_controllers");
        assert_eq!(
            found,
            [
                "LOGIC-2:net /MOTION|pin U1.5|pin U5.3",
                "LOGIC-2:net /WAKE|pin U1.4|pin U2.3",
                "LOGIC-2:part U1|part U2"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn covers_the_shorted_ios_of_its_lines() {
        // The clock and data of U4 are in the finding on U1 and U2; `SHORT-7` keeps the button's line and the link
        let schematic = "logic-2_two_controllers";
        let opts = crate::RunOptions {
            only: vec!["LOGIC-2".to_owned(), "SHORT-7".to_owned()],
            ..crate::testing::with_project(schematic)
        };
        let report = crate::run(&crate::testing::design(schematic), &opts).unwrap();
        let on = |check: &str| -> Vec<(&str, &[String])> {
            report
                .findings
                .iter()
                .filter(|f| f.check == check)
                .map(|f| (f.fingerprint.as_str(), &f.also[..]))
                .collect()
        };
        assert!(
            on("LOGIC-2").contains(&("LOGIC-2:part U1|part U2", &["SHORT-7".to_owned()][..])),
            "{report:?}"
        );
        assert_eq!(
            on("SHORT-7"),
            [
                ("SHORT-7:net /LAMP_KEY|pin U1.8|pin U2.6", &[][..]),
                ("SHORT-7:net /LINK|pin U1.10|pin U2.8", &[][..]),
            ]
        );
    }
}
