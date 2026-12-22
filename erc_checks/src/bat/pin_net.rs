//! What holds a pin that only resistors, capacitors and direct connections reach: `BAT-2` on a thermistor pin,
//! `BAT-6` on an enable

use crate::Ctx;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The passive parts around a pin
pub(super) struct Held {
    /// The pin's net and those joined to it without resistance; empty for a pin on no net
    pub nets: BTreeSet<NetId>,
    /// The resistors on these nets, each with its ohms and the net it leads to; none when the pin sits on an `end`
    pub resistors: Vec<(PartId, Option<f64>, NetId)>,
}

impl Held {
    /// The resistance of the resistors that lead to an `end`, in parallel; `None` when there is none or a value
    /// does not read
    pub fn ohms_to(&self, end: impl Fn(NetId) -> bool) -> Option<f64> {
        let ohms: Option<Vec<f64>> = self
            .resistors
            .iter()
            .filter(|(_, _, far)| end(*far))
            .map(|(_, ohms, _)| ohms.filter(|r| *r > 0.0))
            .collect();
        let ohms = ohms.filter(|o| !o.is_empty())?;
        Some(1.0 / ohms.iter().map(|r| 1.0 / r).sum::<f64>())
    }
}

/// What holds `pin`, followed up to the nets that are an `end` (a ground, a rail). `None` when any other part is on
/// the way: a connector, a thermistor, another pin of an IC.
pub(super) fn held(cx: &Ctx, pin: PinId, end: &dyn Fn(NetId) -> bool) -> Option<Held> {
    let b = cx.board();
    let mut held = Held {
        nets: BTreeSet::new(),
        resistors: Vec::new(),
    };
    let own = b.pin(pin).net;
    let Some(own) = own.filter(|n| b.net(*n).kind != NetKind::Unconnected) else {
        return Some(held);
    };
    held.nets.insert(own);
    let mut todo = vec![own];
    while let Some(net) = todo.pop() {
        if end(net) {
            return Some(held);
        }
        for edge in cx.conduction().edges_at(net) {
            let direct = matches!(edge.element, Element::Short | Element::Resistor(Some(0.0)));
            if direct && held.nets.insert(edge.far(net)) {
                todo.push(edge.far(net));
            }
        }
    }
    for net in &held.nets {
        for other in net_pins(b, *net) {
            let part = b.pin(other).part;
            let class = cx.classes().get(part);
            if other == pin
                || !cx.fitted(part)
                || class.is_capacitor()
                || class == PartClass::TestPoint
            {
                continue;
            }
            let edge = cx
                .conduction()
                .edges_at(*net)
                .find(|e| e.part == part && e.pin_at(*net) == other)?;
            match edge.element {
                Element::Short => {}
                Element::Resistor(ohms) if class.is_resistor() => {
                    let far = edge.far(*net);
                    if !held.nets.contains(&far) {
                        held.resistors.push((part, ohms, far));
                    }
                }
                _ => return None,
            }
        }
    }
    Some(held)
}
