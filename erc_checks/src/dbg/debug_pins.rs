//! The debug pins of a part (SWD, JTAG), and what holds a pin's level while no probe is connected

use crate::meta::CheckMeta;
use crate::mux::pin_names;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::pins::Drive;
use erc_analysis::pull::{Pulls, pulls};
use erc_model::part_data::{PullSide, ResetRole, ResetState};
use erc_model::{Fact, NetId, PartId, PinId};
use std::collections::BTreeSet;

/// A line of a debug port. SWD and JTAG share two pins: SWDIO with TMS, SWCLK with TCK.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DebugLine {
    /// SWDIO, TMS
    Data,
    /// SWCLK, TCK
    Clock,
    Tdi,
    Tdo,
    Trst,
}

/// The debug port of a part
pub(crate) struct DebugPort {
    /// Speaks SWD: its data and clock pins are SWDIO and SWCLK, whatever JTAG adds
    pub swd: bool,
    pub pins: Vec<(PinId, DebugLine)>,
}

impl DebugPort {
    /// The debug port of a part that has a data and a clock pin, by the vendor's data and the names of its pins and
    /// their alternates
    pub(crate) fn of(cx: &Ctx, part: PartId) -> Option<DebugPort> {
        let mut port = DebugPort {
            swd: false,
            pins: Vec::new(),
        };
        for pin in &cx.board().part(part).pins {
            let Some((line, swd)) = line_of(cx, *pin) else {
                continue;
            };
            port.swd |= swd;
            port.pins.push((*pin, line));
        }
        let has = |line| port.of_line(line).next().is_some();
        (has(DebugLine::Data) && has(DebugLine::Clock)).then_some(port)
    }

    /// The pins of a line
    pub(crate) fn of_line(&self, line: DebugLine) -> impl Iterator<Item = PinId> + '_ {
        self.pins
            .iter()
            .filter(move |(_, l)| *l == line)
            .map(|(pin, _)| *pin)
    }
}

/// The debug line of a pin, and whether it is an SWD one
fn line_of(cx: &Ctx, pin: PinId) -> Option<(DebugLine, bool)> {
    let by_role = cx
        .mcu_pins()
        .at_reset(pin)
        .iter()
        .find_map(|role| match role {
            ResetRole::Swdio => Some((DebugLine::Data, true)),
            ResetRole::Swclk => Some((DebugLine::Clock, true)),
            ResetRole::Jtdi => Some((DebugLine::Tdi, false)),
            ResetRole::Jtdo => Some((DebugLine::Tdo, false)),
            ResetRole::Jtrst => Some((DebugLine::Trst, false)),
            _ => None,
        });
    by_role.or_else(|| {
        let mut named = pin_names(cx.board(), pin)
            .into_iter()
            .filter_map(named_line);
        let first = named.next()?;
        let swd = first.1 || named.any(|(_, swd)| swd);
        Some((first.0, swd))
    })
}

/// The debug line a pin name states, and whether it is an SWD one
fn named_line(name: &str) -> Option<(DebugLine, bool)> {
    let functions: Vec<PinFunction> = functions(name).into_iter().map(|f| f.function).collect();
    let states = |f: PinFunction| functions.contains(&f);
    let upper = name.to_uppercase();
    let word = |wanted: &str| {
        upper
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == wanted)
    };
    if states(PinFunction::Swdio) || word("SWD") {
        Some((DebugLine::Data, true))
    } else if states(PinFunction::Swclk) || word("SWDCLK") {
        Some((DebugLine::Clock, true))
    } else if states(PinFunction::Tms) {
        Some((DebugLine::Data, false))
    } else if states(PinFunction::Tck) {
        Some((DebugLine::Clock, false))
    } else if states(PinFunction::Tdi) {
        Some((DebugLine::Tdi, false))
    } else if states(PinFunction::Tdo) {
        Some((DebugLine::Tdo, false))
    } else if ["TRST", "NTRST", "JTRST", "NJTRST", "TRSTN"]
        .iter()
        .any(|w| word(w))
    {
        Some((DebugLine::Trst, false))
    } else {
        None
    }
}

/// The part data's statement that a pin floats from power-up on: high impedance and no internal pull. `None` for a
/// pin with a pull and for one without data.
pub(crate) fn floats_inside<'c>(cx: &'c Ctx, pin: PinId) -> Option<&'c Fact<ResetState>> {
    let model = cx.pins().get(pin)?;
    model.reset.as_ref().filter(|state| {
        model.pull.is_none() && matches!(state.value, ResetState::HighZ | ResetState::Analog)
    })
}

/// The finding for the floating debug pins of a part: those that lack a pull-up and those that lack any pull.
/// `None` when no pin is left.
pub(crate) fn floating_pins(
    cx: &Ctx,
    meta: &'static CheckMeta,
    part: PartId,
    no_pull_up: &[PinId],
    no_pull: &[PinId],
    consequence: &str,
) -> Option<Finding> {
    let b = cx.board();
    let missing: Vec<String> = [(no_pull_up, "no pull-up"), (no_pull, "no pull resistor")]
        .into_iter()
        .filter(|(pins, _)| !pins.is_empty())
        .map(|(pins, what)| format!("{what} on {}", pin_list(cx, pins)))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let pins: Vec<PinId> = no_pull_up.iter().chain(no_pull).copied().collect();
    let mut f = cx
        .finding(meta)
        .part(part)
        .pins(pins.iter().copied())
        .related_nets(pins.iter().filter_map(|pin| b.pin(*pin).net))
        .message(format!(
            "{}, and none inside the part: {consequence}",
            and_list(&missing)
        ));
    for pin in pins {
        if let Some(state) = floats_inside(cx, pin) {
            let value = match &state.note {
                Some(doc) => format!("high impedance ({doc})"),
                None => "high impedance".to_owned(),
            };
            f = f.fact(
                format!("{} at reset", b.pin_name(pin)),
                value,
                state.source.clone(),
            );
        }
    }
    Some(f.fix(
        "a resistor at the part, 1-100 kΩ: SWDIO, TMS and TDI up to the IO supply, SWCLK and TCK down or to the side the datasheet names, nTRST down where a probe drives it and up where none does",
    )
    .build())
}

/// What holds a pin's net from outside
pub(crate) struct Held {
    pulls: Pulls,
    /// Tied to a rail or a ground, or driven by another part
    fixed: bool,
}

impl Held {
    pub(crate) fn of(cx: &Ctx, pin: PinId) -> Held {
        let Some(net) = cx.board().pin(pin).net else {
            return Held {
                pulls: Pulls::default(),
                fixed: false,
            };
        };
        Held {
            pulls: pulls(
                cx.view(),
                cx.classes(),
                cx.values(),
                cx.power(),
                cx.feeds(),
                net,
            ),
            fixed: cx.power().is_power_net(net) || driven(cx, pin, net),
        }
    }

    /// Whether anything gives the net a level, or a pull on `side` does where one is named
    pub(crate) fn has_level(&self, side: Option<PullSide>) -> bool {
        self.fixed
            || match side {
                Some(PullSide::Up) => self.pulls.pulled_up(),
                Some(PullSide::Down) => !self.pulls.down.is_empty(),
                None => !self.pulls.is_empty(),
            }
    }
}

/// Whether an output or I/O pin of another IC is on the net or one series part away: an on-board probe, or the TDO
/// of the device before in a chain
fn driven(cx: &Ctx, pin: PinId, net: NetId) -> bool {
    let b = cx.board();
    let own = b.pin(pin).part;
    let nets: BTreeSet<NetId> = series_neighbours(cx.view(), cx.classes(), cx.power(), net)
        .into_iter()
        .map(|(_, far)| far)
        .chain([net])
        .collect();
    nets.into_iter().flat_map(|n| net_pins(b, n)).any(|p| {
        let part = b.pin(p).part;
        part != own
            && cx.fitted(part)
            && cx.classes().get(part).is_ic()
            && matches!(
                cx.pins().drive(p),
                Some(Drive::PushPull | Drive::Bidirectional | Drive::Tristate)
            )
    })
}

#[cfg(test)]
mod tests {
    use super::{DebugLine, named_line};

    #[test]
    fn lines_by_name() {
        for (name, line) in [
            ("PA13/JTMS-SWDIO", Some((DebugLine::Data, true))),
            ("DEBUG_JTCK-SWCLK", Some((DebugLine::Clock, true))),
            ("SWD", Some((DebugLine::Data, true))),
            ("SWDCLK", Some((DebugLine::Clock, true))),
            ("TMS", Some((DebugLine::Data, false))),
            ("TCK", Some((DebugLine::Clock, false))),
            ("PA15/JTDI", Some((DebugLine::Tdi, false))),
            ("~{TRST}", Some((DebugLine::Trst, false))),
            ("PB4(NJTRST)", Some((DebugLine::Trst, false))),
            ("PA13", None),
            ("RST", None),
        ] {
            assert_eq!(named_line(name), line, "{name}");
        }
    }
}
