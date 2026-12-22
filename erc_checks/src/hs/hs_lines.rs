//! What `HS-11` and `HS-13` share: a slow line beside a high-speed link, the resistors that pull it, and whether a
//! part on it may hold it from the inside

use super::pair_links::line_paths;
use crate::Ctx;
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

/// A line and the nets it goes on to through series parts, up to a translator or a switch
pub(super) struct Line {
    pub start: NetId,
    pub nets: BTreeSet<NetId>,
}

/// A resistor from a line to a rail or a ground
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct LinePull {
    pub part: PartId,
    pub to: NetId,
}

impl Line {
    pub(super) fn of(cx: &Ctx, start: NetId, max_hops: usize) -> Line {
        let edges = &cx.conduction().edges;
        let nets = line_paths(cx, start, &[Mode::Logic], max_hops)
            .into_iter()
            .filter(|path| {
                path.edges
                    .iter()
                    .all(|i| !matches!(edges[*i].element, Element::PassGate | Element::Switch))
            })
            .map(|path| path.end)
            .collect();
        Line { start, nets }
    }

    /// The pins of fitted parts on the line
    pub(super) fn pins(&self, cx: &Ctx) -> Vec<PinId> {
        let b = cx.board();
        self.nets
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .filter(|pin| cx.fitted(b.pin(*pin).part))
            .collect()
    }

    /// The resistors to rails (`PullSide::Up`) or to grounds, those without a readable value included
    pub(super) fn pulls(&self, cx: &Ctx, side: PullSide) -> Vec<LinePull> {
        let power = cx.power();
        let mut out: Vec<LinePull> = self
            .nets
            .iter()
            .flat_map(|net| {
                cx.conduction()
                    .edges_at(*net)
                    .map(move |edge| (edge, edge.far(*net)))
            })
            .filter(|(edge, to)| {
                let resistor = matches!(edge.element, Element::Resistor(ohms) if ohms != Some(0.0));
                let wanted = match side {
                    PullSide::Up => power.is_rail(*to),
                    PullSide::Down => power.is_ground(*to),
                };
                resistor && wanted
            })
            .map(|(edge, to)| LinePull {
                part: edge.part,
                to,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The pins of ICs, transistors, connectors and parts of unknown class on the line, `except` left out, each with
    /// whether it holds the line to `side` from the inside: `None` when nothing tells
    pub(super) fn holders(
        &self,
        cx: &Ctx,
        except: PartId,
        side: PullSide,
    ) -> Vec<(PinId, Option<bool>)> {
        let b = cx.board();
        self.pins(cx)
            .into_iter()
            .filter(|pin| {
                let part = b.pin(*pin).part;
                part != except && !is_passive(cx.classes().get(part))
            })
            .map(|pin| (pin, self.holds(cx, pin, side)))
            .collect()
    }

    fn holds(&self, cx: &Ctx, pin: PinId, side: PullSide) -> Option<bool> {
        let b = cx.board();
        let class = cx.classes().get(b.pin(pin).part);
        let model = cx.pins().get(pin);
        if let Some(pull) = model.and_then(|p| p.pull.as_ref()) {
            return Some(pull.value.side == side);
        }
        if class.is_transistor() {
            // Behind a resistor it may switch a pull
            let control = matches!(cx.pins().what(pin), Some(PinUse::Gate | PinUse::Base));
            return (control || b.pin(pin).net == Some(self.start)).then_some(false);
        }
        if matches!(class, PartClass::Logic { .. }) {
            return Some(false);
        }
        if class.is_programmable() || class.is_translator() {
            return None;
        }
        // Its limits were read in a datasheet, and the entry names no pull
        let described = model.is_some_and(|p| {
            [&p.abs_max, &p.operating_max, &p.vih]
                .into_iter()
                .flatten()
                .any(|limit| matches!(limit.source, Provenance::PartDb { .. }))
        });
        described.then_some(false)
    }
}

fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_thermistor()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_dc_tie()
        || class.is_fuse()
        || class.is_switch()
        || class.is_mechanical()
        || matches!(class, PartClass::Inductor | PartClass::TestPoint)
}
