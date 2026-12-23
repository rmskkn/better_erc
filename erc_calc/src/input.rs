//! The inputs that a person gives a calculation. A calculation declares them as [`InputSpec`]s; `berc calc --set` and
//! the app's page offer them without knowing the calculation, and hand over the texts as [`Given`].

use crate::circuit::{Circuit, FindError};
use crate::reading::{Known, Spread};
use crate::unit::Unit;
use erc_model::{NetId, PartId, Provenance};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;

/// Who a given number comes from, among the sources of a figure
const GIVEN_BY: &str = "an input of the calculation";

/// An input of a calculation
#[derive(Clone, Copy, Debug, Serialize)]
pub struct InputSpec {
    /// The word on the command line: `from`
    pub key: &'static str,
    /// `From net`
    pub title: &'static str,
    /// What it does and what counts without it, a sentence
    pub help: &'static str,
    pub kind: InputKind,
}

/// What an input takes, with its default
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    /// A net by its name; none by default
    Net,
    /// A part by its reference; none by default
    Part,
    /// A number in the base unit, also written with a prefix (`4k7`, `100n`)
    Number {
        unit: Unit,
        /// `None`: the board gives the value unless a person does; [`InputSpec::help`] says so
        default: Option<f64>,
        min: f64,
        max: f64,
    },
    /// One of these words
    Choice {
        options: &'static [Choice],
        /// The key of the option that counts when none is given
        default: &'static str,
    },
}

/// One option of an [`InputKind::Choice`]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub key: &'static str,
    pub title: &'static str,
}

/// The texts a person gave, by the key of the input; an empty text is as good as none
pub type Given = BTreeMap<String, String>;

/// An input as a calculation reads it
#[derive(Clone, Copy, Debug, PartialEq)]
enum Taken {
    Net(Option<NetId>),
    Part(Option<PartId>),
    Number(Option<f64>, Unit),
    Choice(&'static str),
}

/// The inputs of one run, each given or its default. The key of an accessor has to be one that the calculation
/// declares, with that kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs(BTreeMap<&'static str, Taken>);

impl Inputs {
    /// Reads the texts for a calculation with these inputs on a circuit
    ///
    /// # Errors
    ///
    /// A key that the calculation does not declare, or a text that is no value of its input.
    pub fn read(specs: &[InputSpec], given: &Given, cx: &Circuit) -> Result<Inputs, InputError> {
        if let Some(key) = given.keys().find(|k| !specs.iter().any(|s| s.key == **k)) {
            return Err(InputError::NoSuchInput {
                key: key.clone(),
                known: specs.iter().map(|s| s.key).collect(),
            });
        }
        let taken = specs.iter().map(|spec| {
            let text = given.get(spec.key).map(|t| t.trim());
            let text = text.filter(|t| !t.is_empty());
            Ok((spec.key, spec.take(text, cx)?))
        });
        Ok(Inputs(taken.collect::<Result<_, _>>()?))
    }

    fn get(&self, key: &str) -> Taken {
        *self
            .0
            .get(key)
            .unwrap_or_else(|| panic!("the calculation declares no input `{key}`"))
    }

    /// A net, when one was given
    ///
    /// # Panics
    ///
    /// The calculation declares no net input `key`.
    pub fn net(&self, key: &str) -> Option<NetId> {
        match self.get(key) {
            Taken::Net(net) => net,
            other => panic!("the input `{key}` is no net but {other:?}"),
        }
    }

    /// A part, when one was given
    ///
    /// # Panics
    ///
    /// The calculation declares no part input `key`.
    pub fn part(&self, key: &str) -> Option<PartId> {
        match self.get(key) {
            Taken::Part(part) => part,
            other => panic!("the input `{key}` is no part but {other:?}"),
        }
    }

    /// A number in the base unit
    ///
    /// # Panics
    ///
    /// The calculation declares no number input `key`, or one without a default: read that with [`Inputs::known`].
    pub fn number(&self, key: &str) -> f64 {
        match self.get(key) {
            Taken::Number(Some(number), _) => number,
            other => panic!("the input `{key}` is no number with a default but {other:?}"),
        }
    }

    /// A number as a value to compute with, called `name` among the inputs of a figure; `None` when none was given
    /// and it has no default
    ///
    /// # Panics
    ///
    /// The calculation declares no number input `key`.
    pub fn known(&self, key: &str, name: &str) -> Option<Known> {
        match self.get(key) {
            Taken::Number(number, unit) => {
                let spread = Spread::exact(number?);
                let who = GIVEN_BY.to_owned();
                let source = Provenance::Manual { who };
                Some(Known::input(name, spread, unit, source))
            }
            other => panic!("the input `{key}` is no number but {other:?}"),
        }
    }

    /// The key of the option chosen
    ///
    /// # Panics
    ///
    /// The calculation declares no choice input `key`.
    pub fn choice(&self, key: &str) -> &'static str {
        match self.get(key) {
            Taken::Choice(choice) => choice,
            other => panic!("the input `{key}` is no choice but {other:?}"),
        }
    }
}

impl InputSpec {
    fn take(&self, text: Option<&str>, cx: &Circuit) -> Result<Taken, InputError> {
        let key = self.key;
        let not_found = |error| InputError::NotFound { key, error };
        Ok(match self.kind {
            InputKind::Net => Taken::Net(
                text.map(|t| cx.find_net(t))
                    .transpose()
                    .map_err(not_found)?,
            ),
            InputKind::Part => Taken::Part(
                text.map(|t| cx.find_part(t))
                    .transpose()
                    .map_err(not_found)?,
            ),
            InputKind::Number {
                unit,
                default,
                min,
                max,
            } => {
                let Some(text) = text else {
                    return Ok(Taken::Number(default, unit));
                };
                let number = number(text, unit).filter(|n| (min..=max).contains(n));
                let number = number.ok_or_else(|| InputError::NotInRange {
                    key,
                    text: text.to_owned(),
                    range: format!("{} to {}", unit.show(min), unit.show(max)),
                })?;
                Taken::Number(Some(number), unit)
            }
            InputKind::Choice { options, default } => {
                let Some(text) = text else {
                    return Ok(Taken::Choice(default));
                };
                let found = options.iter().find(|o| o.key == text);
                let found = found.ok_or_else(|| InputError::NoSuchChoice {
                    key,
                    text: text.to_owned(),
                    options: options.iter().map(|o| o.key).collect(),
                });
                Taken::Choice(found?.key)
            }
        })
    }
}

/// A number in `unit`: `4700`, `4k7`, `4.7 kΩ`; another unit than the wanted one is none
fn number(text: &str, unit: Unit) -> Option<f64> {
    if let Ok(number) = text.parse::<f64>() {
        return number.is_finite().then_some(number);
    }
    let written = match unit {
        Unit::Ohm => erc_model::Unit::Ohm,
        Unit::Farad => erc_model::Unit::Farad,
        Unit::Henry => erc_model::Unit::Henry,
        Unit::Volt => erc_model::Unit::Volt,
        Unit::Ampere => erc_model::Unit::Ampere,
        Unit::Hertz => erc_model::Unit::Hertz,
        Unit::Watt => erc_model::Unit::Watt,
        // A unit without a prefix, after the number or left out
        other => return text.strip_suffix(other.symbol())?.trim().parse().ok(),
    };
    let quantity = erc_model::Value::parse_as(text, written).0.quantity()?;
    (quantity.unit == written).then_some(quantity.value)
}

/// Why the inputs of a calculation do not read
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputError {
    /// The calculation has no such input
    NoSuchInput {
        key: String,
        known: Vec<&'static str>,
    },
    /// The text names no single part or net of this board
    NotFound { key: &'static str, error: FindError },
    /// The text is no number, one of another unit, or out of the range
    NotInRange {
        key: &'static str,
        text: String,
        range: String,
    },
    NoSuchChoice {
        key: &'static str,
        text: String,
        options: Vec<&'static str>,
    },
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputError::NoSuchInput { key, known } if known.is_empty() => {
                write!(f, "there is no input `{key}`: the calculation takes none")
            }
            InputError::NoSuchInput { key, known } => {
                write!(f, "there is no input `{key}`, only {}", known.join(", "))
            }
            InputError::NotFound { key, error } => write!(f, "{key}: {error}"),
            InputError::NotInRange { key, text, range } => {
                write!(f, "{key}: `{text}` is no value from {range}")
            }
            InputError::NoSuchChoice { key, text, options } => {
                write!(f, "{key}: `{text}` is none of {}", options.join(", "))
            }
        }
    }
}

impl std::error::Error for InputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            InputError::NotFound { error, .. } => Some(error),
            _ => None,
        }
    }
}
