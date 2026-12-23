//! Passive technology (NET-24): what each fitted resistor, capacitor, inductor and ferrite bead is made of, and its
//! parameters, each with the source that says so.
//!
//! Several sources can state one parameter, and a part can name several order codes of which any may be mounted. So
//! nothing is merged: [`Passive::best`] is the answer of the most trusted source ([`TechSource`]),
//! [`Passive::each`] the answer per order code, and [`Passive::conflicts`] what other sources say against the best.
//! A parameter that no source states has no answer, and a check that needs it is not a pass.

mod sources;
#[cfg(test)]
mod tests;

use crate::class::{PartClass, PartClasses};
use crate::value::Values;
use erc_model::passive::{DielectricClass, PassiveParam, PassiveValue, Technology};
use erc_model::{Fact, PartId, View};
use erc_parts::PartsLock;
use erc_parts::db::ProjectParts;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What kind of passive a part is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PassiveKind {
    Resistor,
    Thermistor,
    Capacitor,
    Inductor,
    FerriteBead,
}

impl PassiveKind {
    /// The kind of a part class; `None` for a part that is no passive
    pub fn of(class: PartClass) -> Option<PassiveKind> {
        Some(match class {
            PartClass::Resistor => PassiveKind::Resistor,
            PartClass::Thermistor { .. } => PassiveKind::Thermistor,
            PartClass::Capacitor { .. } => PassiveKind::Capacitor,
            PartClass::Inductor => PassiveKind::Inductor,
            PartClass::FerriteBead => PassiveKind::FerriteBead,
            _ => return None,
        })
    }

    /// The parameter its Value field states
    pub fn main_value(self) -> PassiveParam {
        match self {
            PassiveKind::Resistor | PassiveKind::Thermistor => PassiveParam::Resistance,
            PassiveKind::Capacitor => PassiveParam::Capacitance,
            PassiveKind::Inductor => PassiveParam::Inductance,
            PassiveKind::FerriteBead => PassiveParam::Impedance,
        }
    }

    /// Whether an order code of this family (`erc_parts::series::Decoded::family`) can be this part
    fn fits(self, family: &str) -> bool {
        match self {
            PassiveKind::Resistor => family == "resistor",
            PassiveKind::Thermistor => family == "thermistor",
            PassiveKind::Capacitor => family == "capacitor",
            // A bead is often drawn as an inductor and the other way round
            PassiveKind::Inductor | PassiveKind::FerriteBead => {
                matches!(family, "inductor" | "bead")
            }
        }
    }
}

/// Where a parameter is stated, the most trusted first
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TechSource {
    /// The parts snapshot, `parts.lock.toml`
    Snapshot,
    /// The part files: `[part.passive]`
    PartData,
    /// The order code, read by its maker's numbering, and what its series implies
    OrderCode,
    /// A field of the part (`Dielectric`, `Voltage`, `Tolerance`, `Power`, `Package`)
    Field,
    /// The Value field (`4u7 X7R 25V`)
    Value,
    /// The board's default for a field that is not filled (`DEFAULT_C_DIELECTRIC`)
    BoardDefault,
    /// The description and keywords (`CAP CER`, `THIN FILM`)
    Description,
    /// The symbol and footprint: what such a part usually is
    Drawn,
}

/// One statement of one parameter
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stated {
    pub param: PassiveParam,
    pub from: TechSource,
    /// The field of the order code it is of (`Mpn2`); `None` for what holds for the part whichever code is mounted
    pub mpn: Option<String>,
    /// The value, its provenance, and the document or the reading in the note
    pub fact: Fact<PassiveValue>,
}

impl Stated {
    /// The value it states
    pub fn value(&self) -> &PassiveValue {
        &self.fact.value
    }

    /// The technology it names, for [`PassiveParam::Technology`]
    pub fn technology(&self) -> Option<Technology> {
        if self.param != PassiveParam::Technology {
            return None;
        }
        Technology::from_name(self.fact.value.word()?)
    }

    /// Whether both say the same, or one says it in general and the other exactly (`tantalum`, `ta_polymer`)
    fn agrees(&self, other: &Stated) -> bool {
        let general = |a: Option<Technology>, b: Option<Technology>| {
            a.zip(b)
                .is_some_and(|(a, b)| refines(a, b) || refines(b, a))
        };
        self.fact.value.agrees(&other.fact.value) || general(self.technology(), other.technology())
    }
}

/// Whether `exact` is a kind of the technology `general` names without its kind
fn refines(exact: Technology, general: Technology) -> bool {
    match general {
        Technology::Tantalum => exact.is_tantalum() && exact != general,
        Technology::Film => exact.is_film_capacitor() && exact != general,
        _ => false,
    }
}

/// What the sources state of one passive
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passive {
    pub kind: PassiveKind,
    /// The fields that name an order code (`Mpn1`), in field order
    pub mpns: Vec<String>,
    /// Every statement, by parameter, then source, then order code
    stated: Vec<Stated>,
}

impl Passive {
    pub(crate) fn new(kind: PassiveKind, mpns: Vec<String>, mut stated: Vec<Stated>) -> Passive {
        // Stable: within one source the order codes stay in field order
        stated.sort_by_key(|s| (s.param, s.from));
        Passive { kind, mpns, stated }
    }

    /// Every statement of a parameter, the most trusted source first
    pub fn all(&self, param: PassiveParam) -> impl Iterator<Item = &Stated> {
        self.stated.iter().filter(move |s| s.param == param)
    }

    /// Every statement of every parameter
    pub fn statements(&self) -> &[Stated] {
        &self.stated
    }

    /// The first of `stated`, or a later one that names the same technology more exactly
    fn first<'s>(stated: impl Iterator<Item = &'s Stated> + Clone) -> Option<&'s Stated> {
        let first = stated.clone().next()?;
        let exact = first.technology().and_then(|general| {
            stated
                .clone()
                .find(|s| s.technology().is_some_and(|t| refines(t, general)))
        });
        Some(exact.unwrap_or(first))
    }

    /// The statement of the most trusted source; of several order codes, the first that has one
    pub fn best(&self, param: PassiveParam) -> Option<&Stated> {
        let all: Vec<&Stated> = self.all(param).collect();
        Self::first(all.iter().copied())
    }

    /// The best statement for each order code, in field order, for a check that has to hold whichever is mounted. An
    /// order code of which no source says anything gets what the fields say; `None` where nothing does. A part without
    /// order codes has one entry.
    pub fn each(&self, param: PassiveParam) -> Vec<Option<&Stated>> {
        if self.mpns.is_empty() {
            return vec![self.best(param)];
        }
        let all: Vec<&Stated> = self.all(param).collect();
        self.mpns
            .iter()
            .map(|field| {
                let of_it = |s: &&&Stated| s.mpn.as_ref().is_none_or(|m| m == field);
                Self::first(all.iter().filter(of_it).copied())
            })
            .collect()
    }

    /// The statements that contradict [`Passive::best`], of other sources or other order codes
    pub fn conflicts(&self, param: PassiveParam) -> Vec<&Stated> {
        let Some(best) = self.best(param) else {
            return Vec::new();
        };
        self.all(param).filter(|s| !s.agrees(best)).collect()
    }

    /// The best number of a parameter, in its unit
    pub fn number(&self, param: PassiveParam) -> Option<f64> {
        self.best(param)?.value().number()
    }

    /// The best word of a parameter (`soft`)
    pub fn word(&self, param: PassiveParam) -> Option<&str> {
        self.best(param)?.value().word()
    }

    /// The best yes or no of a parameter; `None` when no source tells, which is no `no`
    pub fn flag(&self, param: PassiveParam) -> Option<bool> {
        self.best(param)?.value().flag()
    }

    /// The technology of whichever order code is mounted; `None` when one of them has none, or two differ:
    /// [`Passive::each`] tells which
    pub fn technology(&self) -> Option<Technology> {
        let each: Vec<Technology> = self
            .each(PassiveParam::Technology)
            .into_iter()
            .map(|s| s?.technology())
            .collect::<Option<_>>()?;
        // One that names the kind and one that does not have the general name in common
        each.iter()
            .copied()
            .find(|common| each.iter().all(|t| t == common || refines(*t, *common)))
    }

    /// The class of the ceramic whichever order code is mounted, the least stable of them; `None` when the dielectric
    /// of one is not known
    pub fn dielectric_class(&self) -> Option<DielectricClass> {
        self.each(PassiveParam::Dielectric)
            .into_iter()
            .map(|s| DielectricClass::of(s?.value().word()?))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .max()
    }

    /// The largest tolerance of the order codes, in percent; `None` when one is not known
    pub fn tolerance_pct(&self) -> Option<f64> {
        let nominal = self.number(self.kind.main_value());
        self.each(PassiveParam::Tolerance)
            .into_iter()
            .map(|s| s?.value().band()?.percent(nominal))
            .collect::<Option<Vec<f64>>>()?
            .into_iter()
            .reduce(f64::max)
    }

    /// Whether a source tells what the part is made of: the technology of a capacitor, resistor or thermistor, the
    /// core or construction of an inductor or bead
    pub fn is_known(&self) -> bool {
        self.made_of().is_some()
    }

    /// Whether only the symbol or footprint tells what it is made of
    pub fn is_assumed(&self) -> bool {
        self.made_of().is_some_and(|s| s.fact.source.is_estimate())
    }

    fn made_of(&self) -> Option<&Stated> {
        match self.kind {
            PassiveKind::Resistor | PassiveKind::Thermistor | PassiveKind::Capacitor => {
                self.best(PassiveParam::Technology)
            }
            PassiveKind::Inductor | PassiveKind::FerriteBead => self
                .best(PassiveParam::Core)
                .or_else(|| self.best(PassiveParam::Construction)),
        }
    }

    /// What would tell what the part is made of, for the note of a check that could not run
    pub fn what_would_tell(&self) -> &'static str {
        match self.kind {
            PassiveKind::Capacitor => "an MPN, or a Dielectric field",
            _ => "an MPN",
        }
    }
}

/// What the analysis reads
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    /// The project's own part files, by name
    pub part_files: &'a ProjectParts,
    /// The parts snapshot
    pub lock: Option<&'a PartsLock>,
}

/// The technology and parameters of every fitted passive (Need::PassiveTech)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PassiveTech {
    parts: BTreeMap<PartId, Passive>,
}

impl PassiveTech {
    /// Reads every source for the fitted passives
    pub fn of(sources: Sources) -> PassiveTech {
        PassiveTech {
            parts: sources::read(sources),
        }
    }

    /// What is known of a part; `None` for one that is no passive, or not fitted
    pub fn get(&self, part: PartId) -> Option<&Passive> {
        self.parts.get(&part)
    }

    /// Every fitted passive, in part order
    pub fn iter(&self) -> impl Iterator<Item = (PartId, &Passive)> {
        self.parts.iter().map(|(p, t)| (*p, t))
    }

    /// The fitted passives of which it is known what they are made of, of all; thermistors, which the class tells
    /// already, are not counted
    pub fn coverage(&self) -> (usize, usize) {
        let counted = || {
            self.parts
                .values()
                .filter(|p| p.kind != PassiveKind::Thermistor)
        };
        (
            counted().filter(|p| p.is_known()).count(),
            counted().count(),
        )
    }
}
