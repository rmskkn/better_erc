//! `MEM-5` SD card detect wired to the wrong pins

use super::{line_pulls, sd_pins_of};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::interface::SdPin;
use erc_analysis::pull::Pull;
use erc_model::class::ConnectorKind;
use erc_model::part_data::{CardDetect, DetectSwitch};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Mem5;

static META: CheckMeta = CheckMeta {
    id: "MEM-5",
    category: "MEM",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Mem5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The card sockets whose detect input reads the same with and without a card: the switch is bridged, leads
    /// nowhere, or closes to the level the input is pulled to. How the switch is built comes from the part data; a
    /// socket without it is judged only where every kind of switch fails.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|part| {
                matches!(
                    cx.classes().get(*part),
                    PartClass::Connector {
                        kind: Some(ConnectorKind::Card)
                    }
                )
            })
            .filter_map(|part| Socket::of(cx, part)?.judge(cx))
            .collect()
    }
}

/// A card socket with a detect contact on a signal
struct Socket<'c> {
    part: PartId,
    /// Every detect pin of the symbol
    detect: Vec<PinId>,
    /// The detect pins on a signal, with their nets
    signals: Vec<(PinId, NetId)>,
    /// The detect pins on a ground or a rail
    held: Vec<(PinId, NetId)>,
    shell: Vec<PinId>,
    switch: Option<&'c CardDetect>,
}

/// What is wrong, the pins it is about and what to do
struct Fault {
    text: String,
    pins: Vec<PinId>,
    pulls: Vec<Pull>,
    fix: &'static str,
}

impl<'c> Socket<'c> {
    /// `None` for a socket whose detect contacts reach no signal: detection is not used
    fn of(cx: &'c Ctx, part: PartId) -> Option<Socket<'c>> {
        let b = cx.board();
        let detect = sd_pins_of(cx, part, &|f| {
            f.contains(&SdPin::CardDetect) && !f.iter().any(|f| matches!(f, SdPin::Dat(_)))
        });
        let on_net = detect
            .iter()
            .filter_map(|pin| Some((*pin, connected(cx, *pin)?)));
        let (held, signals): (Vec<_>, Vec<_>) =
            on_net.partition(|(_, net)| cx.power().is_power_net(*net));
        if signals.is_empty() {
            return None;
        }
        Some(Socket {
            part,
            detect,
            signals,
            held,
            shell: b
                .part(part)
                .pins
                .iter()
                .copied()
                .filter(|pin| is_shell_pin(b.pin(*pin)))
                .collect(),
            switch: cx
                .part_data()
                .get(part)
                .and_then(|entry| entry.data.card_detect.as_ref()),
        })
    }

    fn judge(&self, cx: &Ctx) -> Option<Finding> {
        let fault = match self.switch.map(|s| (s.closes_to, usize::from(s.pads))) {
            Some((DetectSwitch::Shell, pads)) => self.to_shell(cx, pads),
            Some((DetectSwitch::Contact, _)) => self.to_contact(cx),
            None => None,
        };
        let fault = fault.or_else(|| self.same_level(cx))?;
        let mut f = cx
            .finding(&META)
            .part(self.part)
            .pins(fault.pins.iter().copied())
            .related_pins(self.signals.iter().map(|(pin, _)| *pin))
            .nets(self.signals.iter().map(|(_, net)| *net))
            .related_nets(self.held.iter().map(|(_, net)| *net))
            .related_parts(fault.pulls.iter().map(|p| p.part))
            .related_nets(fault.pulls.iter().map(|p| p.to))
            .message(format!(
                "{}: the detect input reads the same with and without a card",
                fault.text
            ))
            .fix(fault.fix);
        if let Some(switch) = self.switch {
            let kind = match switch.closes_to {
                DetectSwitch::Shell => "closes to the shell",
                DetectSwitch::Contact => "between two contacts",
            };
            f = f
                .fact(
                    format!("{} detect switch", cx.board().part(self.part).designator),
                    kind,
                    Provenance::Datasheet {
                        doc: switch.doc.clone(),
                    },
                )
                .input("detect switch", kind);
        }
        Some(f.build())
    }

    /// The faults of a switch between the detect contact and the shell. With a pad for each detect pin of the
    /// symbol, those pins are the one contact.
    fn to_shell(&self, cx: &Ctx, pads: usize) -> Option<Fault> {
        let signals: Vec<PinId> = self.signals.iter().map(|(pin, _)| *pin).collect();
        if self.detect.len() == pads
            && let Some((held, net)) = self.held.first()
        {
            return Some(Fault {
                text: format!(
                    "{} is on {}, but the switch of this socket closes to the shell and {} is the same contact",
                    pin_list(cx, &[*held]),
                    cx.board().net(*net).name,
                    pin_list(cx, &signals)
                ),
                pins: self.detect.clone(),
                pulls: Vec::new(),
                fix: "every pad of the detect contact on the input with its pull-up, the shell on ground",
            });
        }
        let open = |pin: &PinId| connected(cx, *pin).is_none();
        if !self.shell.is_empty() && self.shell.iter().all(open) {
            return Some(Fault {
                text: format!(
                    "the switch of {} closes to the shell, and {} is connected to nothing",
                    pin_list(cx, &signals),
                    pin_list(cx, &self.shell)
                ),
                pins: self.shell.clone(),
                pulls: Vec::new(),
                fix: "the shell on ground",
            });
        }
        let grounded = |pin: &PinId| connected(cx, *pin).is_some_and(|n| cx.power().is_ground(n));
        if !self.shell.iter().any(grounded) {
            return None;
        }
        let (pin, pulls) = self.pulled_only(cx, false)?;
        Some(Fault {
            text: format!(
                "{} is pulled down by {}, and its switch closes to the grounded shell",
                pin_list(cx, &[pin]),
                designators(cx, pulls.iter().map(|p| p.part))
            ),
            pins: vec![pin],
            pulls,
            fix: "a pull-up to the supply of the input in place of the pull-down",
        })
    }

    /// The faults of a switch between the two detect pins
    fn to_contact(&self, cx: &Ctx) -> Option<Fault> {
        let [a, b] = self.detect[..] else {
            return None;
        };
        let (net_a, net_b) = (connected(cx, a), connected(cx, b));
        let text = match (net_a, net_b) {
            (Some(x), Some(y)) if x == y => format!(
                "{} are the two sides of the switch, both on {}",
                pin_list(cx, &[a, b]),
                cx.board().net(x).name
            ),
            (Some(_), None) | (None, Some(_)) => {
                let open = if net_a.is_none() { a } else { b };
                format!(
                    "{} is one side of the switch and is connected to nothing",
                    pin_list(cx, &[open])
                )
            }
            _ => return None,
        };
        Some(Fault {
            text,
            pins: vec![a, b],
            pulls: Vec::new(),
            fix: "one contact on ground, the other on the input with a pull-up",
        })
    }

    /// One detect pin held at a level and the other one pulled to the same: wrong whether the switch lies between
    /// the two or they are one contact
    fn same_level(&self, cx: &Ctx) -> Option<Fault> {
        let (held, net) = *self.held.first()?;
        let up = !cx.power().is_ground(net);
        let alike = |(_, other): &(PinId, NetId)| cx.power().is_ground(*other) != up;
        if !self.held.iter().all(alike) {
            return None;
        }
        let (pin, pulls) = self.pulled_only(cx, up)?;
        Some(Fault {
            text: format!(
                "{} is pulled {} by {}, and the switch closes it to {} on {}",
                pin_list(cx, &[pin]),
                if up { "up" } else { "down" },
                designators(cx, pulls.iter().map(|p| p.part)),
                pin_list(cx, &[held]),
                cx.board().net(net).name
            ),
            pins: vec![pin, held],
            pulls,
            fix: "a pull to the opposite level, a pull-up for a switch to ground",
        })
    }

    /// The one signal of the socket with its pulls, when they all go up, or all down
    fn pulled_only(&self, cx: &Ctx, up: bool) -> Option<(PinId, Vec<Pull>)> {
        let nets: BTreeSet<NetId> = self.signals.iter().map(|(_, net)| *net).collect();
        let (pin, net) = *self.signals.first()?;
        let pulls = line_pulls(cx, net, up);
        (nets.len() == 1 && !pulls.is_empty() && line_pulls(cx, net, !up).is_empty())
            .then_some((pin, pulls))
    }
}

inventory::submit!(Registered(&Mem5));

#[cfg(test)]
mod tests {
    #[test]
    fn detect_switches() {
        // J1: a pad of the one contact on ground. J3: the shell open. J4: both sides of the switch on one net. J6
        // and J7: pulled down with the other side on ground. J8: one side open. Right: J2, both pads of the
        // contact on the input, and J5, a switch to a grounded contact.
        let found = crate::testing::fingerprints(&super::Mem5, "mem-5_card_detect_switch");
        assert_eq!(
            found,
            [
                "MEM-5:net /DET1|part J1|pin J1.10|pin J1.9",
                "MEM-5:net /DET3|part J3|pin J3.11",
                "MEM-5:net /DET4|part J4|pin J4.10|pin J4.9",
                "MEM-5:net /DET6|part J6|pin J6.10|pin J6.9",
                "MEM-5:net /DET7|part J7|pin J7.9",
                "MEM-5:net /DET8|part J8|pin J8.10|pin J8.9",
            ],
            "{found:?}"
        );
    }
}
