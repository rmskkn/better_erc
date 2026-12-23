//! Zeners across dividers (RPT-8). How a zener or a TVS across a divider shifts the measured voltage.
//!
//! The diode is in parallel with the lower side of the divider: its cathode on the tap, or on the pin behind a series
//! resistor from the tap, its anode on the ground. Below its zener voltage it leaks, which pulls the voltage down by
//! the leakage times the source impedance. Above it the diode holds the voltage.
//!
//! Not of this kind: a diode across the net on top or across a rail (it does not load the tap), a diode from the tap
//! to a rail, a plain or reversed diode, an adjustable shunt regulator, a diode on a net without a divider, and one on
//! the divider of a feedback pin: there the regulator holds the tap, and the leakage raises its output instead.
//!
//! [`Diode`] and [`held`] have the formulas, on plain numbers.

use crate::circuit::Circuit;
use crate::divider::Chain;
use crate::entry::{Axis, Curve, Entry, Figure};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::conduction;
use erc_analysis::divider::{Divider, Element, Leg, dividers, is_feedback_pin};
use erc_analysis::graph::net_pins;
use erc_model::class::DiodeKind;
use erc_model::part_data;
use erc_model::{NetId, PartClass, PartId, Provenance};

/// How far the curves go past the zener voltage or the voltage on the board, whichever is higher
const CURVE_PAST: f64 = 1.25;
/// The points of a line, enough for the bend at the zener voltage
const CURVE_POINTS: usize = 151;
/// The halvings that find the voltage at the diode: past the precision of a double
const HALVINGS: usize = 100;
/// The test current of a zener for which none is given, amperes
const ZENER_TEST_CURRENT_ASSUMED: f64 = 5e-3;
/// The same for a TVS, amperes
const TVS_TEST_CURRENT_ASSUMED: f64 = 1e-3;

/// How a zener or a TVS across a divider shifts the measured voltage.
pub static CALC: Calculation = Calculation {
    name: "zener",
    title: "Zeners across dividers",
    summary: "How a zener or a TVS across a divider shifts the measured voltage.",
    features: &["RPT-8"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "part",
        title: "Diode",
        help: "Shows only this diode, so that the other inputs count for it alone. Without it, every diode across a divider is shown.",
        kind: InputKind::Part,
    },
    InputSpec {
        key: "top",
        title: "Top voltage",
        help: "The voltage on top of the dividers. Without it, the voltage of the net on top counts.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 0.0,
            max: 100e3,
        },
    },
    InputSpec {
        key: "zener",
        title: "Zener voltage",
        help: "The voltage of the diode at its test current: the zener voltage, or the breakdown voltage of a TVS. Without it, the part data or the value of the zener counts.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 0.1,
            max: 10e3,
        },
    },
    InputSpec {
        key: "test_current",
        title: "Test current",
        help: "The current at which the datasheet states the zener voltage. Without it, 5 mA is assumed for a zener and 1 mA for a TVS.",
        kind: InputKind::Number {
            unit: Unit::Ampere,
            default: None,
            min: 1e-9,
            max: 100.0,
        },
    },
    InputSpec {
        key: "leakage",
        title: "Leakage",
        help: "The highest reverse leakage current of the diode from its datasheet. No part data states it: without it, the shift is unknown.",
        kind: InputKind::Number {
            unit: Unit::Ampere,
            default: None,
            min: 1e-15,
            max: 1.0,
        },
    },
    InputSpec {
        key: "leakage_volts",
        title: "Leakage voltage",
        help: "The reverse voltage at which the datasheet states the leakage. Without it, the standoff voltage from the part data counts.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 0.01,
            max: 10e3,
        },
    },
];

/// A zener or a TVS by the two points of its reverse curve that a datasheet gives
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Diode {
    /// The leakage, amperes
    pub leakage: f64,
    /// The voltage of the leakage, volts
    pub leakage_volts: f64,
    /// The zener voltage, volts
    pub zener: f64,
    /// The current of the zener voltage, amperes
    pub test_current: f64,
}

impl Diode {
    /// The reverse current at `volts`, amperes. From the leakage point through the zener point it is a straight line
    /// on a logarithmic current axis, as datasheets draw the knee of a zener (the zener voltage against the zener
    /// current in the onsemi MM5ZxxxT1G datasheet); below the leakage point it falls in proportion to the voltage.
    /// Both are this calculation's model: a datasheet states only the two points.
    pub fn amps(&self, volts: f64) -> f64 {
        if volts <= self.leakage_volts {
            return self.leakage * volts / self.leakage_volts;
        }
        let share = (volts - self.leakage_volts) / (self.zener - self.leakage_volts);
        self.leakage * (self.test_current / self.leakage).powf(share)
    }
}

/// The voltage at a diode that a source of `open` volts and `ohms` feeds, volts: where the current through the
/// resistance is the current of the diode. The divider is replaced by its Thévenin source (Horowitz and Hill, The Art
/// of Electronics, 3rd edition, chapter 1).
pub fn held(open: f64, ohms: f64, diode: &Diode) -> f64 {
    if ohms == 0.0 {
        return open;
    }
    let (mut low, mut high) = (0.0, open);
    for _ in 0..HALVINGS {
        let middle = (low + high) / 2.0;
        // Without the division, so that an endless current of the model compares too
        match open - middle > diode.amps(middle) * ohms {
            true => low = middle,
            false => high = middle,
        }
    }
    (low + high) / 2.0
}

/// The voltage on top of a divider of `ratio` that puts `volts` on the diode while it takes `amps`, volts: the
/// Thévenin source of [`held`] read backwards
pub fn top_volts(volts: f64, amps: f64, ratio: f64, ohms: f64) -> f64 {
    (volts + amps * ohms) / ratio
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let only = inputs.part("part");
    let dividers = dividers(cx.view, cx.classes, cx.values, cx.power);
    let mut entries = Vec::new();
    for divider in dividers.iter().filter(|d| !is_regulated(cx, d)) {
        let ends = divider.branches.iter().map(|leg| (leg.end, Some(leg)));
        for (net, series) in std::iter::once((divider.tap, None)).chain(ends) {
            let across = diodes(cx, net);
            for diode in &across {
                if only.is_none_or(|part| part == *diode) {
                    let found = Found::of(cx, divider, (net, series), *diode, inputs);
                    entries.push(found.entry(&across));
                }
            }
        }
    }
    Answer::of(
        entries,
        "The board has no zener or TVS from the tap of a voltage divider that measures to the ground.",
    )
}

/// Whether a regulator holds the tap of a divider at its reference: a feedback pin is on it or behind a series resistor
fn is_regulated(cx: &Circuit, divider: &Divider) -> bool {
    std::iter::once(divider.tap)
        .chain(divider.branches.iter().map(|leg| leg.end))
        .flat_map(|net| net_pins(cx.board(), net))
        .map(|pin| cx.board().pin(pin))
        .any(|pin| {
            cx.view.fitted(pin.part)
                && cx.classes.get(pin.part).is_ic()
                && is_feedback_pin(&pin.name)
        })
}

/// The zeners and TVSs that hold a net against a ground, each once
fn diodes(cx: &Circuit, net: NetId) -> Vec<PartId> {
    let mut found = Vec::new();
    for edge in cx.conduction.edges_at(net) {
        let holds = match edge.element {
            // Side `b` is the cathode
            conduction::Element::Zener => edge.b == net,
            conduction::Element::Clamp => true,
            _ => false,
        };
        // A shunt regulator is an edge of the same kind but holds the voltage that its resistors set
        let is_diode = matches!(
            cx.classes.get(edge.part),
            PartClass::Diode {
                kind: Some(DiodeKind::Zener | DiodeKind::Tvs { .. })
            }
        );
        let grounded = cx.power.is_ground(edge.far(net));
        if holds && is_diode && grounded && !found.contains(&edge.part) {
            found.push(edge.part);
        }
    }
    found
}

/// How many resistors are in parallel in each step of a leg
fn counts(elements: &[Element]) -> Vec<usize> {
    elements.iter().map(|e| e.resistors.len()).collect()
}

/// A diode across a divider with what is known of both
struct Found<'a> {
    cx: Circuit<'a>,
    divider: &'a Divider,
    diode: PartId,
    /// The net that the diode holds: the tap, or the net behind the series resistor
    net: NetId,
    chain: Chain,
    /// The resistors from the tap to the net; no steps when the diode is on the tap
    series: Chain,
    /// The resistors of the divider in the order of its chain, then those in series
    parts: Vec<PartId>,
    ohms: Vec<Reading>,
    /// The voltage on top
    top: Reading,
    zener: Reading,
    test_current: Reading,
    leakage: Reading,
    leakage_volts: Reading,
}

impl<'a> Found<'a> {
    fn of(
        cx: &Circuit<'a>,
        divider: &'a Divider,
        (net, series): (NetId, Option<&Leg>),
        diode: PartId,
        inputs: &Inputs,
    ) -> Found<'a> {
        let mut top = counts(&divider.top.elements);
        top.reverse();
        let behind = series.map_or(&[][..], |leg| leg.elements.as_slice());
        let mut parts = divider.parts();
        parts.extend(series.into_iter().flat_map(Leg::resistors).map(|r| r.part));
        let given = |key: &str, what: &str| {
            let name = format!("{} {what}", cx.part_name(diode));
            inputs.known(key, &name)
        };
        let volts = inputs.known("top", "Top voltage");
        let zener = given("zener", "zener voltage");
        let test_current = given("test_current", "test current");
        let leakage_volts = given("leakage_volts", "leakage voltage");
        let mut found = Found {
            cx: *cx,
            divider,
            diode,
            net,
            chain: Chain {
                top,
                bottom: counts(&divider.bottom.elements),
            },
            series: Chain {
                top: counts(behind),
                bottom: Vec::new(),
            },
            ohms: parts.iter().map(|p| cx.main_value(*p)).collect(),
            parts,
            top: positive(volts.map_or_else(|| cx.volts(divider.top.end), Ok)),
            zener: zener.map_or_else(|| zener_volts(cx, diode), Ok),
            test_current: Ok(test_current.unwrap_or_else(|| assumed_test_current(cx, diode))),
            leakage: given("leakage", "leakage").ok_or_else(|| {
                Missing::new(format!(
                    "No source states the leakage current of {}: the input `leakage` gives it, from the datasheet.",
                    cx.part_name(diode)
                ))
            }),
            leakage_volts: leakage_volts.map_or_else(|| standoff(cx, diode), Ok),
        };
        if let Some(missing) = found.contradiction() {
            found.leakage = Err(missing);
        }
        found
    }

    /// Why the two points of the diode's curve cannot be of one diode
    fn contradiction(&self) -> Option<Missing> {
        let [leakage, leakage_volts, zener, test_current] = [
            &self.leakage,
            &self.leakage_volts,
            &self.zener,
            &self.test_current,
        ]
        .map(|r| r.as_ref().ok().map(|known| known.spread));
        let name = self.cx.part_name(self.diode);
        if leakage_volts?.high >= zener?.low {
            return Some(Missing::new(format!(
                "The leakage of {name} is stated at a voltage that is not below its lowest zener voltage: check the inputs `leakage_volts` and `zener`."
            )));
        }
        (leakage?.high >= test_current?.low).then(|| {
            Missing::new(format!(
                "The leakage of {name} is not below its test current: check the inputs `leakage` and `test_current`."
            ))
        })
    }

    /// The ratio of the divider and the resistance that feeds the diode, from the resistances of [`Found::parts`]
    fn source(&self, ohms: &[f64]) -> (f64, f64) {
        let own: usize = self.chain.top.iter().chain(&self.chain.bottom).sum();
        let (own, series) = ohms.split_at(own);
        let ohms = self.chain.source_ohms(own) + self.series.total_ohms(series);
        (self.chain.ratio(own), ohms)
    }

    /// A value computed from others, which come first, and the ratio and the resistance of the source
    fn by_source<const N: usize>(
        &self,
        unit: Unit,
        first: [&Reading; N],
        formula: impl Fn([f64; N], f64, f64) -> f64,
    ) -> Reading {
        let all: Vec<&Reading> = first.into_iter().chain(&self.ohms).collect();
        compute(unit, &all, |v| {
            let (ratio, ohms) = self.source(&v[N..]);
            formula(std::array::from_fn(|i| v[i]), ratio, ohms)
        })
    }

    /// A value computed from the voltage without the diode, the voltage with it, and the resistance between the two
    fn by_shift(&self, unit: Unit, formula: impl Fn(f64, f64, f64) -> f64) -> Reading {
        let first = [
            &self.top,
            &self.leakage,
            &self.leakage_volts,
            &self.zener,
            &self.test_current,
        ];
        self.by_source(unit, first, |[top, a, at, zener, test], ratio, ohms| {
            let diode = Diode {
                leakage: a,
                leakage_volts: at,
                zener,
                test_current: test,
            };
            let open = top * ratio;
            formula(open, held(open, ohms, &diode), ohms)
        })
    }

    /// The voltage on top that puts the diode at its zener voltage
    fn turn_on(&self) -> Reading {
        let first = [&self.zener, &self.test_current];
        self.by_source(Unit::Volt, first, |[volts, amps], ratio, ohms| {
            top_volts(volts, amps, ratio, ohms)
        })
    }

    fn entry(&self, across: &[PartId]) -> Entry {
        let cx = &self.cx;
        let name = cx.part_name(self.diode);
        let nets = [self.net, self.divider.tap];
        let readers = nets
            .into_iter()
            .flat_map(|net| net_pins(cx.board(), net))
            .map(|pin| cx.board().pin(pin).part)
            .filter(|part| cx.view.fitted(*part) && cx.classes.get(*part).is_ic());
        let turn_on = self.turn_on();
        let mut entry = Entry::new(format!("{name} across {}", cx.net_name(self.net)))
            .about([self.diode])
            .about(self.parts.iter().copied())
            .about(readers)
            .about(nets)
            .about([self.divider.top.end, self.divider.bottom.end]);
        entry.figures = self.figures(&turn_on);
        entry.curves = self.curves(&turn_on).unwrap_or_default();
        entry.notes = self.notes(&turn_on, across, !entry.curves.is_empty());
        entry
    }

    fn figures(&self, turn_on: &Reading) -> Vec<Figure> {
        let without = self.by_source(Unit::Volt, [&self.top], |[top], ratio, _| top * ratio);
        let safe = self.by_source(Unit::Volt, [&self.leakage_volts], |[volts], ratio, _| {
            volts / ratio
        });
        let safe = safe.map(|known| Known {
            spread: Spread::exact(known.spread.low),
            ..known
        });
        vec![
            Figure::new(
                "Shift",
                "How far a diode with the stated leakage moves the voltage that the pin reads; a negative shift is a reading that is too low. A diode that leaks less shifts it less.",
                &self.by_shift(Unit::Volt, |open, held, _| held - open),
            ),
            Figure::new(
                "Shift in percent",
                "The shift as a share of the voltage without the diode.",
                &self.by_shift(Unit::Percent, |open, held, _| (held - open) / open * 100.0),
            ),
            Figure::new(
                "Voltage without the diode",
                "The voltage that the divider alone gives.",
                &without,
            ),
            Figure::new(
                "Voltage with the diode",
                "The voltage that is left with the current of the diode.",
                &self.by_shift(Unit::Volt, |_, held, _| held),
            ),
            Figure::new(
                "Diode current",
                "The current that the diode takes from the divider at the top voltage.",
                &self.by_shift(Unit::Ampere, |open, held, ohms| (open - held) / ohms),
            ),
            Figure::new(
                "Source impedance",
                "The resistance that feeds the diode: both sides of the divider in parallel, and what is in series after the tap.",
                &self.by_source(Unit::Ohm, [], |[], _, ohms| ohms),
            ),
            Figure::new(
                "Top voltage",
                "The voltage that the divider divides.",
                &self.top,
            ),
            Figure::new(
                "Zener voltage",
                "The voltage of the diode at its test current.",
                &self.zener,
            ),
            Figure::new(
                "Highest top voltage, leakage only",
                "The highest top voltage at which the diode is not over the voltage of its stated leakage, with the tolerances at their worst.",
                &safe,
            ),
            Figure::new(
                "Top voltage at the zener voltage",
                "The top voltage at which the diode takes its test current and holds the net at the zener voltage.",
                turn_on,
            ),
        ]
    }

    /// The shift and the voltage over the top voltage, at the nominal resistances; none without the zener voltage
    fn curves(&self, turn_on: &Reading) -> Option<Vec<Curve>> {
        let zener = self.zener.as_ref().ok()?.spread;
        let turn_on = turn_on.as_ref().ok()?.spread.nominal;
        let ohms: Vec<f64> = self
            .ohms
            .iter()
            .map(|r| r.as_ref().ok().map(|known| known.spread.nominal))
            .collect::<Option<_>>()?;
        let (ratio, ohms) = self.source(&ohms);
        let leak = self.leak();
        let volts = |top: f64, zener: f64| match leak {
            Some(leak) => held(top * ratio, ohms, &Diode { zener, ..leak }),
            None => (top * ratio).min(zener),
        };
        let board = self.top.as_ref().ok().map(|known| known.spread.nominal);
        let end = board.unwrap_or(0.0).max(turn_on) * CURVE_PAST;
        let over = (0.0, end, CURVE_POINTS);
        let x = || Axis::linear("Top voltage", Unit::Volt);

        let mut shift = Curve::new("Shift", x(), Axis::linear("Shift", Unit::Volt)).line(
            "Nominal",
            over,
            |top| volts(top, zener.nominal) - top * ratio,
        );
        if !zener.is_exact() {
            shift = shift
                .line("Lowest zener voltage", over, |top| {
                    volts(top, zener.low) - top * ratio
                })
                .line("Highest zener voltage", over, |top| {
                    volts(top, zener.high) - top * ratio
                });
        }
        let mut level = Curve::new("Voltage", x(), Axis::linear("Voltage", Unit::Volt))
            .line("Without the diode", over, |top| top * ratio)
            .line("With the diode", over, |top| volts(top, zener.nominal));
        if let Some(top) = board {
            let held = volts(top, zener.nominal);
            shift = shift.mark("On this board", top, held - top * ratio);
            level = level.mark("On this board", top, held);
        }
        Some(vec![shift, level])
    }

    /// The nominal diode, when its leakage is known
    fn leak(&self) -> Option<Diode> {
        let nominal = |reading: &Reading| reading.as_ref().ok().map(|known| known.spread.nominal);
        Some(Diode {
            leakage: nominal(&self.leakage)?,
            leakage_volts: nominal(&self.leakage_volts)?,
            zener: nominal(&self.zener)?,
            test_current: nominal(&self.test_current)?,
        })
    }

    fn notes(&self, turn_on: &Reading, across: &[PartId], has_curves: bool) -> Vec<String> {
        let cx = &self.cx;
        let name = cx.part_name(self.diode);
        let mut notes = Vec::new();
        if let (Ok(top), Ok(turn_on)) = (&self.top, turn_on)
            && top.spread.high >= turn_on.spread.low
        {
            notes.push(format!(
                "{name} can hold the net at its zener voltage with the top voltage of this board: the reading no longer follows the top voltage."
            ));
        }
        if self.leak().is_some() {
            notes.push(
                "The stated leakage counts in full. Datasheets give its limit, so the shift, the voltage and the current are those of the worst diode: most shift the reading less.".to_owned(),
            );
            notes.push(
                "Between the leakage and the zener voltage the current is taken as a straight line on a logarithmic axis: the datasheet states only the two ends.".to_owned(),
            );
        } else if has_curves {
            notes.push(format!(
                "The curves show an ideal diode, because the leakage of {name} or its voltage is not known: the real shift starts below the zener voltage."
            ));
        }
        let others: Vec<&str> = across
            .iter()
            .filter(|part| **part != self.diode)
            .map(|part| cx.part_name(*part))
            .collect();
        if !others.is_empty() {
            notes.push(format!(
                "The figures are of {name} alone. On the same net: {}.",
                others.join(", ")
            ));
        }
        notes
    }
}

/// A top voltage that the model takes: below 0 V the diode conducts forward
fn positive(top: Reading) -> Reading {
    top.and_then(|known| match known.spread.low < 0.0 {
        true => Err(Missing::new(
            "The top voltage goes below 0 V, where the diode conducts forward: the input `top` takes another one.",
        )),
        false => Ok(known),
    })
}

/// A figure of the part data with the provenance of its entry
fn stated<'a>(
    cx: &Circuit<'a>,
    part: PartId,
    key: &str,
) -> Option<(&'a part_data::Figure, Provenance)> {
    let entry = cx.data.get(part)?;
    let source = Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    };
    Some((entry.data.figures.get(key)?, source))
}

/// The zener voltage: from the part data, else the value of a zener. The value of a TVS may be its standoff voltage.
fn zener_volts(cx: &Circuit, part: PartId) -> Reading {
    let name = cx.part_name(part);
    if let Some((figure, source)) = stated(cx, part, "zener_voltage")
        && let Some(spread) = spread_of(figure)
    {
        let name = format!("{name} zener voltage");
        return Ok(Known::input(name, spread, Unit::Volt, source));
    }
    let is_zener = matches!(
        cx.classes.get(part),
        PartClass::Diode {
            kind: Some(DiodeKind::Zener)
        }
    );
    if is_zener
        && let Ok(known) = cx.main_value(part)
        && known.unit == Unit::Volt
        && known.spread.low > 0.0
    {
        return Ok(known);
    }
    Err(Missing::new(format!(
        "No source states the zener voltage of {name}: `zener_voltage` in a part file for its MPN or the input `zener` would."
    )))
}

/// The ends of a figure with its typical value, or the middle where none is stated
fn spread_of(figure: &part_data::Figure) -> Option<Spread> {
    let any = figure.typ.or(figure.min).or(figure.max)?;
    let (low, high) = (figure.min.unwrap_or(any), figure.max.unwrap_or(any));
    let nominal = figure.typ.unwrap_or((low + high) / 2.0);
    Some(Spread::new(low, nominal, high))
}

/// The voltage up to which a TVS only leaks, where its leakage is stated
fn standoff(cx: &Circuit, part: PartId) -> Reading {
    let name = cx.part_name(part);
    let found = stated(cx, part, "standoff")
        .and_then(|(figure, source)| Some((figure.max.or(figure.typ)?, source)));
    let (volts, source) = found.ok_or_else(|| {
        Missing::new(format!(
            "No source states at which voltage the leakage of {name} is measured: `standoff` in a part file for its MPN or the input `leakage_volts` would."
        ))
    })?;
    let name = format!("{name} standoff voltage");
    Ok(Known::input(name, Spread::exact(volts), Unit::Volt, source))
}

fn assumed_test_current(cx: &Circuit, part: PartId) -> Known {
    let is_tvs = matches!(
        cx.classes.get(part),
        PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. })
        }
    );
    let (amps, rule) = match is_tvs {
        true => (
            TVS_TEST_CURRENT_ASSUMED,
            "1 mA, usual for a TVS: no part data states the test current",
        ),
        false => (
            ZENER_TEST_CURRENT_ASSUMED,
            "5 mA, usual for a small zener: no part data states the test current",
        ),
    };
    let name = format!("{} test current", cx.part_name(part));
    Known::assumed(name, Spread::exact(amps), Unit::Ampere, rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-9), "{a} is not {b}");
    }

    /// 1 µA at 2 V, 1 mA at 5 V: a decade of current for each volt between them
    const DIODE: Diode = Diode {
        leakage: 1e-6,
        leakage_volts: 2.0,
        zener: 5.0,
        test_current: 1e-3,
    };

    #[test]
    fn the_curve_goes_through_both_points() {
        close(DIODE.amps(0.0), 0.0);
        close(DIODE.amps(1.0), 0.5e-6);
        close(DIODE.amps(2.0), 1e-6);
        close(DIODE.amps(3.0), 1e-5);
        close(DIODE.amps(5.0), 1e-3);
    }

    #[test]
    fn a_source_is_pulled_down_by_the_current() {
        // 3 V at the diode takes 10 µA, which is 1 V across 100 kΩ: 4 V without it
        close(held(4.0, 100e3, &DIODE), 3.0);
        // 5 V takes 1 mA, 10 V across 10 kΩ
        close(held(15.0, 10e3, &DIODE), 5.0);
        close(held(4.0, 0.0, &DIODE), 4.0);
        close(held(0.0, 10e3, &DIODE), 0.0);
        // 8 V is six decades above 1 µA: 1 A, 10 kV across 10 kΩ. The search starts at voltages where the current of
        // the model is endless.
        close(held(10_008.0, 10e3, &DIODE), 8.0);
    }

    #[test]
    fn the_top_voltage_is_the_same_source_backwards() {
        // 5 V and 1 mA through 10 kΩ are 15 V at the tap, 60 V on top of a quarter
        close(top_volts(5.0, 1e-3, 0.25, 10e3), 60.0);
    }
}
