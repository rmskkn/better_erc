//! What drives a relay coil, a solenoid or a motor for `RATE-18`, and the current that driver is rated for.

use super::diode_source::{Rating, rating};
use crate::Ctx;
use crate::drv::switches_on;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

/// What switches a load
pub(super) enum Driver {
    /// A transistor with its other main terminal
    Transistor {
        part: PartId,
        far: NetId,
    },
    Pin(PinId),
}

/// The pin of a part with a pad number, when it has a net
pub(super) fn pad_net(cx: &Ctx, part: PartId, pad: &str) -> Option<(PinId, NetId)> {
    let b = cx.board();
    let mut pins = b.part(part).pins.iter().copied();
    let pin = pins.find(|p| b.pin(*p).number == pad)?;
    Some((pin, b.pin(pin).net?))
}

/// The drivers on the net a load is switched at: one IC pin, or transistors to different nets, as in a half bridge.
/// Empty when two share the current or one of unknown kind sits there.
pub(super) fn drivers(cx: &Ctx, net: NetId) -> Vec<Driver> {
    let b = cx.board();
    let switches = switches_on(cx, net);
    let mut pins = Vec::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if !cx.fitted(part) {
            continue;
        }
        let class = cx.classes().get(part);
        if class.is_transistor() && !switches.iter().any(|(p, ..)| *p == part) {
            return Vec::new();
        }
        if class.is_ic() {
            match cx.pins().drive(pin) {
                Some(Drive::Input) => {}
                Some(_) => pins.push(pin),
                None => return Vec::new(),
            }
        }
    }
    let far: BTreeSet<NetId> = switches.iter().map(|(_, _, far)| *far).collect();
    match (&pins[..], switches.len()) {
        ([pin], 0) => vec![Driver::Pin(*pin)],
        ([], count) if count == far.len() => switches
            .into_iter()
            .map(|(part, _, far)| Driver::Transistor { part, far })
            .collect(),
        _ => Vec::new(),
    }
}

impl Driver {
    /// The current it is rated for
    pub(super) fn limit(&self, cx: &Ctx) -> Option<Rating> {
        match self {
            Driver::Transistor { part, .. } => rating(cx, *part, "switch_current_max"),
            Driver::Pin(pin) => {
                let fact = cx.pins().get(*pin)?.current_max.as_ref()?;
                Some(Rating {
                    value: fact.value,
                    doc: String::new(),
                    source: fact.source.clone(),
                })
            }
        }
    }

    /// The net it pulls the load to; `None` for an IC pin, which goes to its supply or its ground
    pub(super) fn far(&self) -> Option<NetId> {
        match self {
            Driver::Transistor { far, .. } => Some(*far),
            Driver::Pin(_) => None,
        }
    }
}
