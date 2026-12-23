//! The parts view.

use super::{Named, On, Selection, Supply, stated};
use crate::lookup::NetPower;
use crate::workspace::ItemRef;
use erc_analysis::supply::part_rails;
use erc_checks::{Confidence, Severity};
use erc_model::{EcadPinType, PartClass, PartId, PinId, Subject, natural_cmp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A component
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartRow {
    pub part: Named,
    /// The value as written
    pub value: Option<String>,
    /// The class with its kind (`MCU`, `ferrite bead`)
    pub class: Option<String>,
    /// The class as the checks know it
    pub kind: PartClass,
    /// The first part number it names
    pub mpn: Option<String>,
    pub footprint: Option<String>,
    /// The path of the sheet it is on
    pub sheet: String,
    pub fitted: bool,
    /// The rails it is supplied from
    pub rails: Vec<Named>,
    /// Off when one of those rails is in the chosen power state, else unknown when one is; `None`: no rail is known
    pub supply: Option<Supply>,
    /// The findings about it or its pins; `None` when the checks could not run
    pub findings: Option<FindingCounts>,
}

/// Findings by severity, without waived ones and candidates
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingCounts {
    pub errors: usize,
    pub warnings: usize,
    pub suggestions: usize,
    pub infos: usize,
}

/// A part with its fields and pins
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartDetail {
    pub row: PartRow,
    /// The library symbol (`Device:R`)
    pub symbol: String,
    /// What says its class (`designator`, `symbol`)
    pub class_from: String,
    /// Every field with its value in the checked variant
    pub fields: Vec<(String, String)>,
    /// By number in natural order
    pub pins: Vec<PartPin>,
}

/// A pin of a part
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartPin {
    pub item: ItemRef,
    pub number: String,
    /// The pin's name (`SDA`)
    pub name: Option<String>,
    /// The alternate function chosen in the schematic
    pub alt: Option<String>,
    pub etype: Option<EcadPinType>,
    pub no_connect: bool,
    /// The net it is on, over every board
    pub net: Option<Named>,
    pub power: Option<NetPower>,
    /// Whether that net has its supply in the chosen power state
    pub supply: Option<Supply>,
}

/// Findings by the part, of the snapshot's design, they are about
type Counts = BTreeMap<Subject, FindingCounts>;

impl FindingCounts {
    fn add(&mut self, severity: Severity) {
        match severity {
            Severity::Error => self.errors += 1,
            Severity::Warning => self.warnings += 1,
            Severity::Suggestion => self.suggestions += 1,
            Severity::Info => self.infos += 1,
        }
    }
}

impl Selection {
    /// The components on the selected boards, by designator in natural order
    pub fn parts(&self) -> Vec<PartRow> {
        let mut rows: Vec<PartRow> = Vec::new();
        for selected in &self.projects {
            let counts = selected.finding_counts();
            for on in selected.circuits() {
                let parts = on.circuit.view().components();
                rows.extend(
                    parts
                        .filter(|p| on.selects(Subject::Part(on.circuit.board, *p)))
                        .map(|p| on.part_row(p, counts.as_ref())),
                );
            }
        }
        rows.sort_by(|a, b| {
            natural_cmp(&a.part.name, &b.part.name).then_with(|| a.part.item.cmp(&b.part.item))
        });
        rows
    }

    /// The part `item` names, or whose pin it names; `None` when that is not on a selected board
    pub fn part(&self, item: &ItemRef) -> Option<PartDetail> {
        let (selected, subject) = self.find(item)?;
        let (board, part) = match subject {
            Subject::Part(b, p) => (b, p),
            Subject::Pin(b, p) => (b, selected.snapshot.design.board(b).pin(p).part),
            _ => return None,
        };
        let on = selected.on(selected.snapshot.circuit(board)?);
        let id = on.circuit.part(board, part)?;
        let b = on.circuit.on();
        let view = on.circuit.view();
        let own = b.part(id);
        let mut pins: Vec<PartPin> = own.pins.iter().map(|p| on.part_pin(*p)).collect();
        pins.sort_by(|a, b| natural_cmp(&a.number, &b.number).then_with(|| a.item.cmp(&b.item)));
        let fields = own.fields.iter().filter_map(|f| {
            let value = view.field(id, &f.name)?;
            Some((f.name.clone(), value.to_owned()))
        });
        Some(PartDetail {
            row: on.part_row(id, selected.finding_counts().as_ref()),
            symbol: own.lib_id.clone(),
            class_from: on
                .circuit
                .analyses
                .classes
                .fact(id)
                .source
                .kind()
                .to_owned(),
            fields: fields.collect(),
            pins,
        })
    }
}

impl super::Selected {
    /// The findings about each part of the snapshot's design that has any; `None` when the checks could not run
    fn finding_counts(&self) -> Option<Counts> {
        let run = self.snapshot.run.as_ref().ok()?;
        let mut counts = Counts::new();
        for f in &run.report.findings {
            if f.waived() || f.confidence == Confidence::Candidate {
                continue;
            }
            let mut parts: Vec<Subject> = f
                .subjects
                .iter()
                .filter_map(|s| match s.subject {
                    Subject::Pin(b, p) => {
                        Some(Subject::Part(b, self.snapshot.design.board(b).pin(p).part))
                    }
                    part @ Subject::Part(..) => Some(part),
                    _ => None,
                })
                .collect();
            parts.sort();
            parts.dedup();
            for part in parts {
                counts.entry(part).or_default().add(f.severity);
            }
        }
        Some(counts)
    }
}

impl On<'_> {
    fn part_row(&self, id: PartId, counts: Option<&Counts>) -> PartRow {
        let board = self.circuit.on();
        let view = self.circuit.view();
        let analyses = &self.circuit.analyses;
        let origin = self.circuit.origin(Subject::Part(self.circuit.board, id));
        let sheet = match origin {
            Subject::Part(b, p) => {
                let own = self.selected.snapshot.design.board(b);
                own.sheet_path(own.part(p).sheet)
            }
            _ => unreachable!("a part comes from a part"),
        };
        let rails = part_rails(view, &analyses.power, id);
        let mpns = erc_parts::mpn::mpns(view, id);
        PartRow {
            part: self.part(id),
            value: view.value_text(id).and_then(stated),
            class: self.class(id),
            kind: analyses.classes.get(id),
            mpn: mpns.first().map(|(_, mpn)| (*mpn).to_owned()),
            footprint: board
                .part(id)
                .field("Footprint")
                .filter(|f| !f.is_empty())
                .map(str::to_owned),
            sheet,
            fitted: view.fitted(id),
            supply: rails
                .iter()
                .min_by_key(|n| self.level(**n))
                .and_then(|n| self.supply(*n)),
            rails: rails.into_iter().map(|n| self.net(n)).collect(),
            findings: counts.map(|c| c.get(&origin).copied().unwrap_or_default()),
        }
    }

    fn part_pin(&self, id: PinId) -> PartPin {
        let pin = self.circuit.on().pin(id);
        PartPin {
            item: self.item(Subject::Pin(self.circuit.board, id)),
            number: pin.number.clone(),
            name: stated(&pin.name),
            alt: pin.alt.clone(),
            etype: pin.etype.get().copied(),
            no_connect: pin.no_connect,
            net: pin.net.map(|n| self.net(n)),
            power: pin.net.map(|n| self.power(n)),
            supply: pin.net.and_then(|n| self.supply(n)),
        }
    }
}
