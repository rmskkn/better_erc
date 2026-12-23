//! The calculations on the selected boards.

use super::{Named, On, Selection};
use crate::calc::{Given, Item, Place, Section, calculations, section};
use crate::workspace::ItemRef;
use erc_model::Subject;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A part or net of an entry
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcItem {
    pub named: Named,
    /// What it stands for: a net's members on every board, else the item itself
    pub members: Vec<ItemRef>,
}

impl On<'_> {
    fn subject(&self, item: Item) -> Subject {
        match item {
            Item::Part(part) => Subject::Part(self.circuit.board, part),
            Item::Net(net) => Subject::Net(self.circuit.board, net),
        }
    }

    /// Whether an entry about these items is, in whole or in part, on a selected board
    fn shows(&self, items: &[Item]) -> bool {
        items.iter().any(|item| match item {
            Item::Part(_) => self.selects(self.subject(*item)),
            Item::Net(net) => self.selects_net(*net),
        })
    }

    fn calc_item(&self, item: Item) -> CalcItem {
        let (named, members) = match item {
            Item::Part(part) => {
                let named = self.part(part);
                let members = vec![named.item.clone()];
                (named, members)
            }
            Item::Net(net) => {
                let members = self.circuit.members(net).iter();
                let of = |(b, n): &(_, _)| self.selected.snapshot.item(Subject::Net(*b, *n));
                (self.net(net), members.filter_map(of).collect())
            }
        };
        CalcItem { named, members }
    }
}

impl Selection {
    /// The name of a part or net in its circuit, as an input of a calculation takes it: a linked board's part has the
    /// board in front. `None` for another kind of item, and for one that is not selected.
    pub fn name_in_circuit(&self, item: &ItemRef) -> Option<String> {
        let (selected, subject) = self.find(item)?;
        let circuit = selected.snapshot.circuit(subject.board())?;
        let board = circuit.on();
        match subject {
            Subject::Part(on, part) => {
                let part = circuit.part(on, part)?;
                Some(board.part(part).designator.clone())
            }
            Subject::Net(on, net) => Some(board.net(circuit.net(on, net)?).name.clone()),
            _ => None,
        }
    }

    /// Every calculation with its entries on the selected boards, in the chosen power state of each project.
    /// `given` has the inputs by the name of the calculation; [`Section::error`] tells which do not read.
    pub fn calculate(&self, given: &BTreeMap<String, Given>) -> Vec<Section<CalcItem>> {
        let circuits: Vec<On> = self.projects.iter().flat_map(|p| p.circuits()).collect();
        let is_one_project = self.projects.len() <= 1;
        let places: Vec<Place<CalcItem>> = circuits
            .iter()
            .map(|on| {
                let on = *on;
                let (project, board) = (&on.selected.snapshot.project, &on.circuit.on().name);
                let place = match is_one_project {
                    true => board.clone(),
                    false => project.to_string(),
                };
                Place {
                    cx: on.circuit.calc(on.selected.power_state.as_deref()),
                    on: (circuits.len() > 1).then_some(place),
                    keep: Box::new(move |items| on.shows(items)),
                    name: Box::new(move |item| on.calc_item(item)),
                }
            })
            .collect();
        let none = Given::new();
        let run = |calc: &&crate::calc::Calculation| {
            let given = given.get(calc.name).unwrap_or(&none);
            section(calc, given, &places).unwrap_or_else(|error| Section {
                name: calc.name.to_owned(),
                title: calc.title.to_owned(),
                summary: calc.summary.to_owned(),
                entries: Vec::new(),
                missing: None,
                notes: Vec::new(),
                error: Some(error.to_string()),
            })
        };
        calculations().iter().map(run).collect()
    }
}
