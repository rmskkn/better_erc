//! The roles as the rules find them, each with its source and reason

use super::circuit::Circuit;
use super::{Assignment, PassiveRole};
use crate::conduction::{Edge, Element};
use crate::pins::named_pins;
use erc_model::part_data::RequiredKind;
use erc_model::{Fact, NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// What a role rests on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Basis {
    /// The function of the pins served: as sure as the pin model is of them
    Pins,
    /// The converter, the part's own value or the kind of its nets
    Stated,
    /// The shape of the circuit alone
    Pattern,
}

pub(super) struct Ledger<'a> {
    pub circuit: Circuit<'a>,
    pub roles: BTreeMap<PartId, Vec<Fact<Assignment>>>,
}

impl<'a> Ledger<'a> {
    pub fn new(circuit: Circuit<'a>) -> Ledger<'a> {
        Ledger {
            circuit,
            roles: BTreeMap::new(),
        }
    }

    /// Whether an element has a role already
    pub fn taken(&self, edge: &Edge) -> bool {
        self.of(edge).next().is_some()
    }

    pub fn has(&self, edge: &Edge, role: PassiveRole) -> bool {
        self.of(edge).any(|r| r.role == role)
    }

    /// The roles of one element
    pub fn of(&self, edge: &Edge) -> impl Iterator<Item = &Assignment> {
        let pins = edge.pins;
        self.roles
            .get(&edge.part)
            .into_iter()
            .flatten()
            .map(|f| &f.value)
            .filter(move |r| r.pins == pins)
    }

    /// Writes a role down: `serves` are the pins it is for, `why` the reason in words
    pub fn add(
        &mut self,
        edge: &Edge,
        role: PassiveRole,
        serves: Vec<PinId>,
        basis: Basis,
        why: String,
    ) {
        let c = self.circuit;
        let parts: BTreeSet<PartId> = serves.iter().map(|p| c.part_of(*p)).collect();
        let assignment = Assignment {
            role,
            pins: edge.pins,
            part: parts.first().copied().filter(|_| parts.len() == 1),
            serves,
        };
        let known = self
            .of(edge)
            .any(|r| r.role == role && r.part == assignment.part);
        if known {
            return;
        }
        let rule = format!("passive role: {}", role.name());
        let fact = match self.required(edge, &assignment.serves) {
            Some((source, doc)) => Fact::new(assignment, source).with_note(format!("{why}; {doc}")),
            None => {
                let source = if self.estimate(basis, &assignment.serves) {
                    Provenance::Assumed { rule }
                } else {
                    Provenance::Derived { rule }
                };
                Fact::new(assignment, source).with_note(why)
            }
        };
        let facts = self.roles.entry(edge.part).or_default();
        facts.push(fact);
        // Stable: of facts equally sure the first found stays first
        facts.sort_by_key(|f| std::cmp::Reverse(f.rank));
    }

    /// Writes a role down for the pins of one function on a net
    pub fn at_pins(&mut self, edge: &Edge, role: PassiveRole, net: NetId, pins: Vec<PinId>) {
        let c = self.circuit;
        let labels: Vec<String> = pins.iter().map(|p| c.pin_label(*p)).collect();
        let why = format!("at {} on {}", labels.join(", "), c.name(net));
        self.add(edge, role, pins, Basis::Pins, why);
    }

    fn estimate(&self, basis: Basis, serves: &[PinId]) -> bool {
        match basis {
            Basis::Stated => false,
            Basis::Pattern => true,
            Basis::Pins => !serves.iter().any(|p| {
                self.circuit
                    .pins
                    .get(*p)
                    .and_then(|pin| pin.what.as_ref())
                    .is_some_and(|f| !f.source.is_estimate())
            }),
        }
    }

    /// The part data that asks for such a part at one of the pins, and the document it cites
    fn required(&self, edge: &Edge, serves: &[PinId]) -> Option<(Provenance, &'a str)> {
        let kind = match edge.element {
            Element::Capacitor(_) => RequiredKind::Capacitor,
            Element::Resistor(_) => RequiredKind::Resistor,
            Element::Inductor => RequiredKind::Inductor,
            _ => return None,
        };
        let c = self.circuit;
        serves.iter().find_map(|pin| {
            let part = c.part_of(*pin);
            let entry = c.data.get(&part)?;
            let required = entry
                .data
                .required
                .iter()
                .find(|r| r.kind == kind && named_pins(c.view, part, &r.pins).contains(pin))?;
            let source = Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            };
            Some((source, required.doc.as_str()))
        })
    }

    /// The element of a part that has one resistor
    pub fn resistor(&self, part: PartId) -> Option<&'a Edge> {
        self.circuit
            .conduction
            .edges
            .iter()
            .find(|e| e.part == part && matches!(e.element, Element::Resistor(_)))
    }
}
