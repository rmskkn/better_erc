//! Quantities of the project file: a number in the base unit, or a text with its unit (`"1.5 A"`, `"400k"`, `"30 cm"`)

use super::{ProjectFileError, Reader, kind, show};
use erc_model::Unit;
use erc_model::value;
use toml::Value;

/// The lowest speed accepted, hertz: `"5m"` is a mistyped `"5M"`, not 5 mHz
const SPEED_HZ_MIN: f64 = 1.0;

/// The ends of a bit rate's text, which counts as hertz (`"5 Mbit/s"`)
const BIT_RATES: &[&str] = &["bit/s", "bps"];

/// The units a length is written in, with how many make a metre; `mm` and `cm` before the `m` they end in
const LENGTHS: &[(&str, f64)] = &[("mm", 1000.0), ("cm", 100.0), ("m", 1.0)];

/// A quantity above 0 in volts, amperes or ohms
pub(super) fn positive(
    r: &Reader,
    path: &str,
    v: &Value,
    unit: Unit,
) -> Result<f64, ProjectFileError> {
    let takes = match unit {
        Unit::Ampere => "amperes above 0, a number or a text like \"1.5 A\"",
        Unit::Ohm => "ohms above 0, a number or a text like \"50 Ω\"",
        Unit::Volt => "volts above 0, a number or a text like \"60 V\"",
        _ => "a quantity above 0",
    };
    read(r, path, v, takes, |t| in_unit(t, unit), |n| n > 0.0)
}

/// A bit rate or clock, hertz
pub(super) fn speed(r: &Reader, path: &str, v: &Value) -> Result<f64, ProjectFileError> {
    let text = |t: &str| {
        let t = t.trim();
        let rate = BIT_RATES.iter().find_map(|end| t.strip_suffix(*end));
        in_unit(rate.unwrap_or(t), Unit::Hertz)
    };
    let takes = "hertz or bit/s from 1, a number or a text like \"400k\" or \"5 MHz\"";
    read(r, path, v, takes, text, |n| n >= SPEED_HZ_MIN)
}

/// A length, metres; 0 for a connector that mates without a cable
pub(super) fn metres(r: &Reader, path: &str, v: &Value) -> Result<f64, ProjectFileError> {
    let text = |t: &str| {
        let t = t.trim();
        let (number, per_metre) = LENGTHS
            .iter()
            .find_map(|(unit, n)| Some((t.strip_suffix(*unit)?, *n)))
            .unwrap_or((t, 1.0));
        number.trim().parse::<f64>().ok().map(|n| n / per_metre)
    };
    let takes = "metres from 0, a number or a text like \"2 m\" or \"30 cm\"";
    read(r, path, v, takes, text, |n| n >= 0.0)
}

/// A number as it is, a text through `text`, both held to `allowed`; `takes` says what is allowed
fn read(
    r: &Reader,
    path: &str,
    v: &Value,
    takes: &str,
    text: impl Fn(&str) -> Option<f64>,
    allowed: impl Fn(f64) -> bool,
) -> Result<f64, ProjectFileError> {
    let n = match v {
        Value::Integer(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::String(s) => text(s),
        _ => return Err(r.err(path, format!("{takes}, not {}", kind(v)))),
    };
    n.filter(|n| n.is_finite() && allowed(*n))
        .ok_or_else(|| r.err(path, format!("{takes}, not {}", show(v))))
}

/// A text that is one quantity in `unit` and nothing else; a bare number is in that unit
fn in_unit(text: &str, unit: Unit) -> Option<f64> {
    let read = value::Value::read(text, Some(unit));
    let q = read.value.quantity()?;
    let alone = read.warnings.is_empty()
        && read.ratings.is_empty()
        && read.tolerance.is_none()
        && read.dielectric.is_none();
    (alone && q.unit == unit).then_some(q.value)
}
