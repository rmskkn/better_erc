//! What a calculation reads: a board as one variant mounts it, its analyses, the power state looked at and what the
//! project states. The same context comes from a run of the checks, from the app's open projects (linked boards as one
//! circuit) and from the tests.

use crate::reading::{Known, Missing, Reading, Spread};
use crate::unit::Unit;
use erc_analysis::class::PartClasses;
use erc_analysis::conduction::Conduction;
use erc_analysis::feed::Feeds;
use erc_analysis::passive_role::PassiveRoles;
use erc_analysis::passive_tech::{PassiveKind, PassiveTech};
use erc_analysis::pins::Pins;
use erc_analysis::power::Power;
use erc_analysis::power_states::{Level, PowerState, PowerStates};
use erc_analysis::power_tree::PowerTree;
use erc_analysis::value::Values;
use erc_model::part_data::McuPins;
use erc_model::passive::PassiveParam;
use erc_model::{Board, Fact, NetId, PartId, PinId, Provenance, View};
use erc_parts::PartsLock;
use erc_parts::db::{BoardParts, ProjectParts};
use std::collections::BTreeMap;
use std::fmt;

/// The tolerance of a resistor for which no source states one, percent: E24 thick film
const RESISTOR_TOLERANCE_ASSUMED: f64 = 5.0;
/// The same for a capacitor, an inductor or a bead, percent
const REACTIVE_TOLERANCE_ASSUMED: f64 = 20.0;
/// The ambient temperature when the project states none, °C
const AMBIENT_ASSUMED: f64 = 25.0;

/// What the project file states beside the nets' voltages, which are in the power analyses
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectFacts {
    /// The lowest and highest ambient temperature, °C
    pub ambient: Option<Fact<(f64, f64)>>,
    /// How long the product must work, years
    pub life_years: Option<Fact<f64>>,
    /// The largest current of a net, A
    pub currents: BTreeMap<NetId, Fact<f64>>,
}

/// A board with everything a calculation reads. Every id is of [`Circuit::board`].
#[derive(Clone, Copy)]
pub struct Circuit<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    pub power: &'a Power,
    pub feeds: &'a Feeds,
    /// The part files' entries
    pub data: &'a BoardParts,
    /// The project's own part files, as `erc_analysis::calc::bias::Bias::of` takes them: [`Circuit::data`] has one
    /// entry for each part, and a part may name several order codes
    pub part_files: &'a ProjectParts,
    pub mcu: &'a McuPins,
    pub pins: &'a Pins,
    pub tree: &'a PowerTree,
    pub conduction: &'a Conduction,
    pub states: &'a PowerStates,
    /// The power state looked at; `None`: every rail as the board has it with all supplies on
    pub state: Option<&'a PowerState>,
    pub roles: &'a PassiveRoles,
    pub tech: &'a PassiveTech,
    /// The parts snapshot, when the project has one
    pub lock: Option<&'a PartsLock>,
    pub project: &'a ProjectFacts,
}

impl<'a> Circuit<'a> {
    pub fn board(&self) -> &'a Board {
        self.view.board
    }

    /// The designator, with the board in front for a linked board's part
    pub fn part_name(&self, part: PartId) -> &'a str {
        &self.board().part(part).designator
    }

    pub fn net_name(&self, net: NetId) -> &'a str {
        &self.board().net(net).name
    }

    /// `U1.3`
    pub fn pin_name(&self, pin: PinId) -> String {
        self.board().pin_name(pin)
    }

    /// The value of a resistor, capacitor, inductor or bead with its tolerance: 5 % is assumed for a resistor and
    /// 20 % for the others where no source states it
    ///
    /// # Errors
    ///
    /// The part has no value that reads.
    pub fn main_value(&self, part: PartId) -> Reading {
        let name = self.part_name(part);
        let read = self.values.get(part);
        let (Some(value), Some(unit)) = (read.value, read.unit) else {
            return Err(Missing::new(match read.text.is_empty() {
                true => format!("{name} has no value."),
                false => format!("The value `{}` of {name} does not read as one.", read.text),
            }));
        };
        let schematic = || Provenance::Derived {
            rule: "the part's value".to_owned(),
        };
        let source = read.source.clone().unwrap_or_else(schematic);
        let (percent, tolerance) = self.tolerance(part);
        let spread = Spread::tolerance(value, percent);
        let mut known = Known::input(name, Spread::exact(value), unit.into(), source);
        known.spread = spread;
        // A 0 Ω link has no tolerance to list
        if value != 0.0 {
            known.inputs.extend(tolerance.inputs);
        }
        Ok(known)
    }

    /// The tolerance of a passive in percent, the largest of its order codes, stated or assumed
    fn tolerance(&self, part: PartId) -> (f64, Known) {
        let name = format!("{} tolerance", self.part_name(part));
        let passive = self.tech.get(part);
        let stated = passive.and_then(|p| {
            let source = p.best(PassiveParam::Tolerance)?.fact.source.clone();
            Some((p.tolerance_pct()?, source))
        });
        if let Some((percent, source)) = stated {
            let spread = Spread::exact(percent);
            return (percent, Known::input(name, spread, Unit::Percent, source));
        }
        let is_resistor = passive.is_none_or(|p| p.kind == PassiveKind::Resistor);
        let percent = match is_resistor {
            true => RESISTOR_TOLERANCE_ASSUMED,
            false => REACTIVE_TOLERANCE_ASSUMED,
        };
        let rule = format!("{percent} %, no source states the tolerance");
        let known = Known::assumed(name, Spread::exact(percent), Unit::Percent, rule);
        (percent, known)
    }

    /// A number that a source states of a passive: its rated power, its working voltage. Of several order codes the
    /// one that `worst` picks counts, because any of them may be mounted.
    ///
    /// # Errors
    ///
    /// No source states it for one of the order codes.
    pub fn param(
        &self,
        part: PartId,
        param: PassiveParam,
        unit: Unit,
        worst: impl Fn(f64, f64) -> f64,
    ) -> Reading {
        let name = self.part_name(part);
        let what = param.name().replace('_', " ");
        let missing = || {
            Missing::new(format!(
                "No source states the {what} of {name}: an MPN with data in the parts snapshot or a part file would."
            ))
        };
        let passive = self.tech.get(part).ok_or_else(missing)?;
        let mut found: Option<(f64, Provenance)> = None;
        for stated in passive.each(param) {
            let stated = stated.ok_or_else(missing)?;
            let number = stated.value().number().ok_or_else(missing)?;
            let is_worse = found
                .as_ref()
                .is_none_or(|(old, _)| worst(*old, number) != *old);
            if is_worse {
                found = Some((number, stated.fact.source.clone()));
            }
        }
        let (number, source) = found.ok_or_else(missing)?;
        let name = format!("{name} {what}");
        Ok(Known::input(name, Spread::exact(number), unit, source))
    }

    /// The voltage of a net against its ground: the one the project gives for the power state looked at, else a rail's
    /// from the project file, its name or its regulator; 0 V on a ground
    ///
    /// # Errors
    ///
    /// Nothing gives the voltage, or the net has no supply in the power state looked at.
    pub fn volts(&self, net: NetId) -> Reading {
        let name = self.net_name(net);
        if self.power.is_ground(net) {
            let source = Provenance::Derived {
                rule: "a ground".to_owned(),
            };
            return Ok(Known::input(name, Spread::exact(0.0), Unit::Volt, source));
        }
        if let Some(state) = self.state
            && state.is_off(net)
        {
            return Err(Missing::new(format!(
                "{name} has no supply in the power state `{}`.",
                state.name
            )));
        }
        let of_state = self.state.and_then(|state| {
            let span = state.voltage(net)?;
            Some((span, state.source.clone()?))
        });
        if let Some((span, source)) = of_state {
            let spread = Spread::new(span.min, span.nominal, span.max);
            return Ok(Known::input(name, spread, Unit::Volt, source));
        }
        let Some(fact) = self.tree.voltage(net) else {
            return Err(Missing::new(format!(
                "No source gives the voltage of {name}: the project file can state it as `voltage` of the net."
            )));
        };
        let span = fact.value.0;
        let spread = Spread::new(span.min, span.nominal, span.max);
        Ok(Known::input(name, spread, Unit::Volt, fact.source.clone()))
    }

    /// Whether a net has its supply in the power state looked at; `None` for a net that no power is known to reach
    pub fn level(&self, net: NetId) -> Option<Level> {
        self.state?.level(net)
    }

    /// The ambient temperature: the project's range with its middle, else 25 °C, assumed
    pub fn ambient(&self) -> Known {
        const NAME: &str = "Ambient temperature";
        match &self.project.ambient {
            Some(fact) => {
                let (low, high) = fact.value;
                let spread = Spread::new(low, (low + high) / 2.0, high);
                Known::input(NAME, spread, Unit::Celsius, fact.source.clone())
            }
            None => Known::assumed(
                NAME,
                Spread::exact(AMBIENT_ASSUMED),
                Unit::Celsius,
                "25 °C, the project states no ambient temperature",
            ),
        }
    }

    /// The part a person names: its designator, in any case when none is written so
    ///
    /// # Errors
    ///
    /// No part or several match.
    pub fn find_part(&self, text: &str) -> Result<PartId, FindError> {
        let parts = &self.board().parts;
        let names = parts.iter().map(|p| p.designator.as_str());
        find("part", text, names, |name| vec![name]).map(PartId::from_index)
    }

    /// The net a person names: its full name, or what follows the last `/`, in any case when none is written so
    ///
    /// # Errors
    ///
    /// No net or several match.
    pub fn find_net(&self, text: &str) -> Result<NetId, FindError> {
        let nets = &self.board().nets;
        let names = nets.iter().map(|n| n.name.as_str());
        let forms = |name: &'a str| vec![name, name.rsplit('/').next().unwrap_or(name)];
        find("net", text, names, forms).map(NetId::from_index)
    }
}

/// The place of the one name that `text` stands for: the first form that any name matches decides, then the same
/// without regard to case
fn find<'n>(
    what: &'static str,
    text: &str,
    names: impl Iterator<Item = &'n str> + Clone,
    forms: impl Fn(&'n str) -> Vec<&'n str>,
) -> Result<usize, FindError> {
    let lower = text.to_lowercase();
    let same: [&dyn Fn(&str) -> bool; 2] = [&|n| n == text, &|n| n.to_lowercase() == lower];
    for same in same {
        for form in 0..2 {
            let matches = |name: &'n str| forms(name).get(form).is_some_and(|n| same(n));
            let mut found = names.clone().enumerate().filter(|(_, n)| matches(n));
            let Some((first, name)) = found.next() else {
                continue;
            };
            let others: Vec<String> = found.map(|(_, n)| n.to_owned()).collect();
            if others.is_empty() {
                return Ok(first);
            }
            return Err(FindError::Several {
                what,
                text: text.to_owned(),
                names: [vec![name.to_owned()], others].concat(),
            });
        }
    }
    Err(FindError::NotFound {
        what,
        text: text.to_owned(),
    })
}

/// Why a name stands for no single part or net
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindError {
    NotFound {
        what: &'static str,
        text: String,
    },
    Several {
        what: &'static str,
        text: String,
        names: Vec<String>,
    },
}

impl fmt::Display for FindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FindError::NotFound { what, text } => write!(f, "no {what} is called {text}"),
            FindError::Several { what, text, names } => {
                write!(f, "{text} is more than one {what}: {}", names.join(", "))
            }
        }
    }
}

impl std::error::Error for FindError {}
