//! Passive calculators (RPT-26): what a capacitor leaks and how long an electrolytic one lasts, how far a resistor
//! drifts, how much a thermistor warms itself, and what a resistor takes in a pulse.
//!
//! The formulas on plain numbers come first; those for leakage, drift and thermistors are in `erc_analysis::calc`.
//! An entry is about one part. Each kind of entry is a function that gives `None` for a part it does not fit.
//!
//! | Entry | For |
//! |---|---|
//! | life | an aluminium electrolytic: wet, polymer or hybrid |
//! | leakage | a capacitor whose circuit a small current upsets, or whose maker limits its leakage |
//! | drift | a resistor that sets or measures something |
//! | self-heating | an NTC thermistor that divides a voltage with resistors |
//! | charges, discharges | a resistor that takes the whole charge of a rail's capacitors at once |
//! | snubber | the resistor of an RC snubber at a converter's switching node |

use crate::circuit::Circuit;
use crate::entry::{Axis, Curve, Entry, Figure, Input, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::calc::drift::{ROOM, divided_power, drift, ntc_celsius, ntc_ohms, swing};
use erc_analysis::calc::leakage;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::Link;
use erc_analysis::graph::net_pins;
use erc_analysis::package::{CaseSize, Package};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::passive_tech::{Passive, PassiveKind, Stated};
use erc_analysis::pins::named_pins;
use erc_analysis::power_tree::Converter;
use erc_model::class::ThermistorKind;
use erc_model::part_data::{self, PulsePower};
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::BTreeSet;

/// How much hotter its rated ripple current makes the core of a wet electrolytic, K (Nichicon CAT.8101C, section
/// 2-9-5)
const RIPPLE_RISE: f64 = 5.0;
/// The longest life that the makers let the formula give, years (Vishay 90017)
const LIFE_YEARS_MAX: f64 = 15.0;
/// A year of 365.25 days, h
const HOURS_PER_YEAR: f64 = 8766.0;
/// The ambient temperatures when neither the project nor a person states any, °C: 30 K to both sides of 25 °C
const AMBIENT_ASSUMED: (f64, f64) = (-5.0, 55.0);
/// The temperature coefficient of a thick film resistor for which no source states one, ppm/K
const THICK_FILM_TCR: f64 = 100.0;
/// The dissipation constant of a thermistor up to [`CHIP_CASE_MAX`] for which no source states one, W/K
const CHIP_DISSIPATION: f64 = 1e-3;
const CHIP_CASE_MAX: &str = "0805";
/// The temperatures that the curve of a thermistor covers, °C
const NTC_CURVE: (f64, f64) = (-40.0, 125.0);
/// The highest temperature on the curve of a leakage current, °C
const LEAKAGE_CURVE_END: f64 = 125.0;

/// The points of a single-pulse curve with the length of the pulse, s
const PULSE_POINTS: [(PassiveParam, f64); 6] = [
    (PassiveParam::Pulse10us, 1e-5),
    (PassiveParam::Pulse100us, 1e-4),
    (PassiveParam::Pulse1ms, 1e-3),
    (PassiveParam::Pulse10ms, 1e-2),
    (PassiveParam::Pulse100ms, 0.1),
    (PassiveParam::Pulse1s, 1.0),
];

/// The roles in which a leakage of a microampere shows
const LEAKY_ROLES: [PassiveRole; 8] = [
    PassiveRole::SetBypass,
    PassiveRole::NoiseFilter,
    PassiveRole::SoftStart,
    PassiveRole::Timing,
    PassiveRole::Hold,
    PassiveRole::Integrator,
    PassiveRole::PeakDetector,
    PassiveRole::BatteryDirect,
];

/// The roles in which the exact value of a resistor counts
const PRECISE_ROLES: [PassiveRole; 6] = [
    PassiveRole::FeedbackDivider,
    PassiveRole::RefDivider,
    PassiveRole::AdcDivider,
    PassiveRole::SetResistor,
    PassiveRole::Shunt,
    PassiveRole::Gain,
];

/// Names of the pins whose resistor sets a converter's frequency
const FREQUENCY_PINS: [&str; 6] = ["RT", "FSW", "FREQ", "FSET", "RFREQ", "ROSC"];

/// Leakage, life, drift, self-heating and pulse energy of a passive part.
pub static CALC: Calculation = Calculation {
    name: "passive",
    title: "Passive calculators",
    summary: "Leakage, life, drift, self-heating and pulse energy of a passive part.",
    features: &["RPT-26"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "part",
        title: "Part",
        help: "The passive part to work out, whatever it does. Without it, the parts count where these figures matter.",
        kind: InputKind::Part,
    },
    InputSpec {
        key: "ambient",
        title: "Ambient temperature",
        help: "The temperature around the part. Without it, the range of the project file counts.",
        kind: InputKind::Number {
            unit: Unit::Celsius,
            default: None,
            min: -100.0,
            max: 300.0,
        },
    },
    InputSpec {
        key: "volts",
        title: "Voltage",
        help: "The voltage across a leaking capacitor, or that a pulse or a snubber starts from. Without it, the voltages of the nets count.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 0.0,
            max: 100e3,
        },
    },
    InputSpec {
        key: "ripple",
        title: "Ripple current",
        help: "The RMS ripple current of an electrolytic capacitor, which warms it. Without it, its life counts no ripple.",
        kind: InputKind::Number {
            unit: Unit::Ampere,
            default: None,
            min: 0.0,
            max: 1e3,
        },
    },
    InputSpec {
        key: "hours",
        title: "Hours per year",
        help: "How long the product is on in a year. Without it, the product is on all the time.",
        kind: InputKind::Number {
            unit: Unit::Hour,
            default: None,
            min: 1.0,
            max: 8784.0,
        },
    },
    InputSpec {
        key: "frequency",
        title: "Switching frequency",
        help: "The switching frequency at a snubber. Without it, the part data of the converter gives it.",
        kind: InputKind::Number {
            unit: Unit::Hertz,
            default: None,
            min: 1.0,
            max: 1e9,
        },
    },
];

/// How an electrolytic capacitor wears out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    /// The liquid electrolyte dries out
    Wet,
    /// The conductive polymer degrades
    Polymer,
    /// A liquid electrolyte beside the conductive polymer dries out
    Hybrid,
}

impl Wear {
    /// `None` for a technology without a formula of life
    fn of(technology: Technology) -> Option<Wear> {
        match technology {
            Technology::AlWet => Some(Wear::Wet),
            Technology::AlPolymer => Some(Wear::Polymer),
            Technology::AlHybrid => Some(Wear::Hybrid),
            _ => None,
        }
    }

    /// The life at a core temperature of `core`, h, for a rated life of `hours` at `celsius`: twice as long for each
    /// 10 K less in a wet capacitor, ten times as long for each 20 K less in a polymer one (Würth SN008a, equations 1
    /// and 2). A hybrid one is as a wet one (Nippon Chemi-Con CAT. No. E1001A, lifetime of hybrid capacitors, equation
    /// 1 for cases of 8 mm and more); its credit for a rated life with ripple is left out, which makes the life shorter.
    pub fn hours(self, hours: f64, celsius: f64, core: f64) -> f64 {
        let cooler = celsius - core;
        hours
            * match self {
                Wear::Wet | Wear::Hybrid => 2f64.powf(cooler / 10.0),
                Wear::Polymer => 10f64.powf(cooler / 20.0),
            }
    }
}

/// How much hotter than the air the core of a capacitor is at a ripple current of `amps`, K, when the rated one makes
/// it `rise` hotter: the heat grows with the square of the current (Nichicon CAT.8101C, section 2-9-5)
pub fn ripple_heat(rise: f64, amps: f64, rated: f64) -> f64 {
    rise * (amps / rated).powi(2)
}

/// The power at the start of a pulse through a resistor that charges or empties a capacitor, W
pub fn pulse_watts(volts: f64, ohms: f64) -> f64 {
    volts * volts / ohms
}

/// The length of the rectangular pulse with the power and the energy of the exponential one, s: half of the time
/// constant (Vishay document 48516, item 4)
pub fn pulse_seconds(ohms: f64, farads: f64) -> f64 {
    ohms * farads / 2.0
}

/// The energy that the resistor takes while the capacitor charges or empties, J, whatever its resistance
pub fn pulse_joules(farads: f64, volts: f64) -> f64 {
    farads * volts * volts / 2.0
}

/// The heat in the resistor of an RC snubber, W: it takes `C·V²/2` when its capacitor charges and as much when the
/// capacitor discharges, once each in every period
pub fn snubber_watts(farads: f64, volts: f64, hertz: f64) -> f64 {
    2.0 * pulse_joules(farads, volts) * hertz
}

/// Resistors from one node to known voltages, as one source: its voltage without load, and its resistance. Each
/// resistor comes with the voltage at its far end.
pub fn thevenin(resistors: &[(f64, f64)]) -> (f64, f64) {
    let siemens: f64 = resistors.iter().map(|(ohms, _)| 1.0 / ohms).sum();
    let amps: f64 = resistors.iter().map(|(ohms, volts)| volts / ohms).sum();
    (amps / siemens, 1.0 / siemens)
}

/// A kind of entry: the entry of a part, or `None` when the part is not of that kind
type Kind = fn(&Work, PartId) -> Option<Entry>;

const KINDS: [Kind; 7] = [
    life,
    leakage_entry,
    drift_entry,
    self_heating_entry,
    charges,
    discharges,
    snubber,
];

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let asked = inputs.part("part");
    let work = &Work {
        cx,
        inputs,
        is_asked: asked.is_some(),
    };
    let parts: Vec<PartId> = match asked {
        Some(part) => vec![part],
        None => cx.tech.iter().map(|(part, _)| part).collect(),
    };
    let entries = KINDS
        .iter()
        .flat_map(|kind| parts.iter().filter_map(move |part| kind(work, *part)));
    let none = match asked {
        Some(part) => format!(
            "{} is no fitted capacitor, resistor or biased NTC thermistor with something to work out.",
            cx.part_name(part)
        ),
        None => "The board has no electrolytic capacitor, no capacitor or resistor that sets or measures something, no biased NTC thermistor and no resistor that takes pulses.".to_owned(),
    };
    Answer::of(entries.collect(), none)
}

/// What every kind of entry reads
struct Work<'a> {
    cx: &'a Circuit<'a>,
    inputs: &'a Inputs,
    /// A person asks for this part: what it does on the board does not matter
    is_asked: bool,
}

impl Work<'_> {
    /// The ambient temperatures from the lowest to the highest: given, the project's or assumed. The nominal value
    /// has no meaning.
    fn ambient(&self) -> Known {
        if let Some(given) = self.inputs.known("ambient", "Ambient temperature") {
            return given;
        }
        if self.cx.project.ambient.is_some() {
            return self.cx.ambient();
        }
        let (low, high) = AMBIENT_ASSUMED;
        Known::assumed(
            "Ambient temperature",
            Spread::new(low, ROOM, high),
            Unit::Celsius,
            "-5 °C to 55 °C, the project states no ambient temperature",
        )
    }

    /// The highest ambient temperature
    fn hottest(&self) -> Known {
        let ambient = self.ambient();
        Known {
            spread: Spread::exact(ambient.spread.high),
            ..ambient
        }
    }

    /// The voltage that a person gives, or that of the board
    fn volts_or(&self, board: impl FnOnce() -> Reading) -> Reading {
        self.inputs.known("volts", "Voltage").map_or_else(board, Ok)
    }

    fn has_role(&self, part: PartId, roles: &[PassiveRole]) -> bool {
        roles.iter().any(|role| self.cx.roles.has(part, *role))
    }
}

/// The reason for a value that only the maker of a part can state
fn unstated(cx: &Circuit, part: PartId, what: &str) -> Missing {
    Missing::new(format!(
        "No source states the {what} of {}: an MPN with data in the parts snapshot or a part file would.",
        cx.part_name(part)
    ))
}

/// A number that a source states of a part, called `what` among the inputs
fn stated_number(cx: &Circuit, part: PartId, what: &str, unit: Unit, from: &Stated) -> Reading {
    let number = from.value().number();
    let number = number.ok_or_else(|| unstated(cx, part, what))?;
    let name = format!("{} {what}", cx.part_name(part));
    let source = from.fact.source.clone();
    Ok(Known::input(name, Spread::exact(number), unit, source))
}

/// The order code at a place among those of a part that names several
fn order_code<'a>(cx: &Circuit<'a>, part: PartId, passive: &Passive, at: usize) -> Option<&'a str> {
    let field = passive.mpns.get(at).filter(|_| passive.mpns.len() > 1)?;
    cx.view.field(part, field)
}

/// The note for a figure that is of one order code of several
fn worst_code(code: Option<&str>) -> Option<String> {
    code.map(|code| {
        format!("The part has several order codes. The figures are for {code}, the worst of them.")
    })
}

/// The only channel through a part; `None` for an array, and for a part that joins no two nets
fn only_edge<'a>(cx: &Circuit<'a>, part: PartId) -> Option<&'a Edge> {
    let mut edges = cx.conduction.edges.iter().filter(|e| e.part == part);
    match (edges.next(), edges.next()) {
        (Some(edge), None) => Some(edge),
        _ => None,
    }
}

/// A plain resistor by its only channel; `None` for a 0 Ω link
fn only_resistor<'a>(cx: &Circuit<'a>, part: PartId) -> Option<&'a Edge> {
    let is_resistor = cx.classes.get(part) == PartClass::Resistor;
    let edge = only_edge(cx, part).filter(|_| is_resistor)?;
    match edge.element {
        Element::Resistor(ohms) if ohms != Some(0.0) => Some(edge),
        _ => None,
    }
}

/// Some readings, then more of them, as [`compute`] takes them
fn all<'r>(first: &[&'r Reading], rest: &'r [Reading]) -> Vec<&'r Reading> {
    first.iter().copied().chain(rest).collect()
}

/// A reading with one more line among its inputs
fn resting_on(reading: Reading, input: Input) -> Reading {
    reading.map(|mut known| {
        known.inputs.push(input);
        known
    })
}

/// A figure of a datasheet with its typical value, or the middle of its limits
fn datasheet(name: String, figure: &part_data::Figure, unit: Unit) -> Option<Known> {
    let limits = [figure.min, figure.max];
    let middle = match limits {
        [Some(min), Some(max)] => Some((min + max) / 2.0),
        [one, other] => one.or(other),
    };
    let nominal = figure.typ.or(middle)?;
    let [low, high] = limits.map(|limit| limit.unwrap_or(nominal));
    let doc = figure.doc.clone();
    let source = Provenance::Datasheet { doc };
    Some(Known::input(
        name,
        Spread::new(low, nominal, high),
        unit,
        source,
    ))
}

/// The resistors from a net straight to a ground, as one resistance; `None` when there is none
fn ohms_to_ground(cx: &Circuit, net: NetId) -> Option<Reading> {
    let found: Vec<Reading> = cx
        .conduction
        .edges_at(net)
        .filter(|e| matches!(e.element, Element::Resistor(_)) && cx.power.is_ground(e.far(net)))
        .map(|e| cx.main_value(e.part))
        .collect();
    let parallel = |ohms: &[f64]| 1.0 / ohms.iter().map(|r| 1.0 / r).sum::<f64>();
    (!found.is_empty()).then(|| compute(Unit::Ohm, &all(&[], &found), parallel))
}

// Life

/// The rated life of one order code
struct Rated {
    wear: Wear,
    hours: Reading,
    /// The core temperature that the rated life holds at
    celsius: Reading,
    /// Its place among the order codes
    at: usize,
}

/// The rated life of each order code that is an electrolytic; empty when none is
///
/// # Errors
///
/// No source states the life of one of them, or what one is made of.
fn rated_lives(cx: &Circuit, part: PartId, passive: &Passive) -> Result<Vec<Rated>, Missing> {
    let kinds = passive.each(PassiveParam::Technology);
    let wears: Vec<Option<Option<Wear>>> = kinds
        .into_iter()
        .map(|stated| Some(Wear::of(stated?.technology()?)))
        .collect();
    if !wears.iter().any(|wear| matches!(wear, Some(Some(_)))) {
        return Ok(Vec::new());
    }
    let lives = passive.each(PassiveParam::Lifetime);
    let temperatures = passive.each(PassiveParam::TemperatureMax);
    let mut rated = Vec::new();
    for (at, wear) in wears.into_iter().enumerate() {
        let wear = wear.ok_or_else(|| unstated(cx, part, "technology"))?;
        let Some(wear) = wear else { continue };
        let what = "rated life";
        let life = lives[at].ok_or_else(|| unstated(cx, part, what))?;
        // A life holds for the temperature of the same source alone
        let hot = "temperature of the rated life";
        let celsius = temperatures[at]
            .filter(|t| t.from == life.from)
            .ok_or_else(|| unstated(cx, part, hot))?;
        rated.push(Rated {
            wear,
            hours: stated_number(cx, part, what, Unit::Hour, life),
            celsius: stated_number(cx, part, hot, Unit::Celsius, celsius),
            at,
        });
    }
    Ok(rated)
}

/// How much hotter than the air the ripple current makes the core
fn core_heat(work: &Work, part: PartId, wear: Wear) -> Reading {
    let name = format!("{} heat by ripple", work.cx.part_name(part));
    let none = Spread::exact(0.0);
    if wear == Wear::Polymer {
        let rule = "the makers count no ripple in the life of a conductive polymer".to_owned();
        let source = Provenance::Derived { rule };
        return Ok(Known::input(name, none, Unit::Kelvin, source));
    }
    let Some(amps) = work.inputs.known("ripple", "Ripple current") else {
        let rule = "0 K, no ripple current is given";
        return Ok(Known::assumed(name, none, Unit::Kelvin, rule));
    };
    let rated = work
        .cx
        .param(part, PassiveParam::RippleCurrent, Unit::Ampere, f64::min);
    let rule = match wear {
        Wear::Hybrid => {
            "5 K at the rated ripple current; by the series it is 5 K to 20 K (Nippon Chemi-Con CAT. No. E1001A)"
        }
        _ => "5 K at the rated ripple current (Nichicon CAT.8101C, section 2-9-5)",
    };
    let rise = Ok(Known::assumed(
        "Heat at the rated ripple current",
        Spread::exact(RIPPLE_RISE),
        Unit::Kelvin,
        rule,
    ));
    compute(Unit::Kelvin, &[&rise, &Ok(amps), &rated], |v| {
        ripple_heat(v[0], v[1], v[2])
    })
}

/// The expected life of one order code
struct Life {
    rated: Rated,
    heat: Reading,
    core: Reading,
    hours: Reading,
}

impl Life {
    fn of(work: &Work, part: PartId, rated: Rated) -> Life {
        let heat = core_heat(work, part, rated.wear);
        let core = compute(Unit::Celsius, &[&Ok(work.hottest()), &heat], |v| {
            v[0] + v[1]
        });
        let hours = compute(Unit::Hour, &[&rated.hours, &rated.celsius, &core], |v| {
            rated.wear.hours(v[0], v[1], v[2])
        });
        Life {
            rated,
            heat,
            core,
            hours,
        }
    }

    /// For the shortest one to come first; one that is not known counts as the shortest
    fn rank(&self) -> f64 {
        self.hours.as_ref().map_or(0.0, |h| h.spread.nominal)
    }
}

/// How long an aluminium electrolytic lasts at the highest ambient temperature
fn life(work: &Work, part: PartId) -> Option<Entry> {
    let cx = work.cx;
    let passive = cx.tech.get(part)?;
    if passive.kind != PassiveKind::Capacitor {
        return None;
    }
    let mut entry = Entry::new(format!("{} life", cx.part_name(part)))
        .about([part])
        .about(only_edge(cx, part).into_iter().flat_map(|e| [e.a, e.b]));
    let help = "How long the capacitor lasts at its core temperature, at most the 15 years that the makers let the formula give.";
    let lives = match rated_lives(cx, part, passive) {
        Ok(rated) => rated.into_iter().map(|r| Life::of(work, part, r)),
        Err(missing) => {
            entry.figures.push(Figure::new("Life", help, &Err(missing)));
            return Some(entry);
        }
    };
    let life = lives.min_by(|a, b| a.rank().total_cmp(&b.rank()))?;
    let on = Ok(work
        .inputs
        .known("hours", "Hours per year")
        .unwrap_or_else(|| {
            Known::assumed(
                "Hours per year",
                Spread::exact(HOURS_PER_YEAR),
                Unit::Hour,
                "8766 h, the product is on all the time",
            )
        }));
    let years = compute(Unit::Year, &[&life.hours, &on], |v| {
        (v[0] / v[1]).min(LIFE_YEARS_MAX)
    });
    let wanted = cx.project.life_years.as_ref().map(|fact| {
        let spread = Spread::exact(fact.value);
        Known::input("Product life", spread, Unit::Year, fact.source.clone())
    });
    entry.figures = vec![
        Figure::new("Life", help, &years),
        Figure::new(
            "Hours of operation",
            "The life that the formula gives at the core temperature, without the limit of 15 years.",
            &life.hours,
        ),
        Figure::new(
            "Core temperature",
            "The temperature inside the capacitor: the highest ambient temperature and the heat of the ripple current.",
            &life.core,
        ),
        Figure::new(
            "Heat by ripple",
            "How much hotter than the air the ripple current makes the capacitor.",
            &life.heat,
        ),
        Figure::new(
            "Rated life",
            "How long the maker says that it lasts at its rated temperature.",
            &life.rated.hours,
        ),
        Figure::new(
            "Rated temperature",
            "The temperature that the rated life holds at.",
            &life.rated.celsius,
        ),
    ];
    entry
        .notes
        .extend(worst_code(order_code(cx, part, passive, life.rated.at)));
    if let Some(wanted) = wanted {
        if let Ok(years) = &years
            && years.spread.low < wanted.spread.nominal
        {
            let note = "The capacitor may wear out before the end of the product's life.";
            entry.notes.push(note.to_owned());
        }
        let help = "How long the project file says that the product must work.";
        entry
            .figures
            .push(Figure::new("Product life", help, &Ok(wanted)));
    }
    if life.rated.wear == Wear::Hybrid {
        let note = "Hybrid capacitors in cases of 6.3 mm and less gain less life from a lower temperature: a factor of 1.7 for each 10 K instead of 2.";
        entry.notes.push(note.to_owned());
    }
    if life.rated.wear != Wear::Polymer && work.inputs.known("ripple", "Ripple current").is_none() {
        let note = "The ripple current is not known, so its heat is left out: the true life is shorter. The input `ripple` states it.";
        entry.notes.push(note.to_owned());
    }
    entry.curves.extend(life_curve(&life, &on, &years));
    Some(entry)
}

fn life_curve(life: &Life, on: &Reading, years: &Reading) -> Option<Curve> {
    let [hours, celsius, core, on, years] = [
        &life.rated.hours,
        &life.rated.celsius,
        &life.core,
        on,
        years,
    ]
    .map(|r| r.as_ref().ok().map(|known| known.spread.nominal));
    let (hours, celsius, core, on) = (hours?, celsius?, core?, on?);
    let over = (ROOM.min(core), celsius.max(core), 101);
    let x = Axis::linear("Core temperature", Unit::Celsius);
    let curve = Curve::new("Life", x, Axis::logarithmic("Life", Unit::Year))
        .line("Life", over, |t| {
            (life.rated.wear.hours(hours, celsius, t) / on).min(LIFE_YEARS_MAX)
        })
        .mark("On this board", core, years?);
    Some(curve)
}

// Leakage

/// The pin of a part on a net into which its data says that a current flows, with that current
fn pin_current(cx: &Circuit, net: NetId) -> Option<Known> {
    pin_data(cx, net, |name, _, pin| {
        let name = format!("{name} current");
        datasheet(name, pin.source_current.as_ref()?, Unit::Ampere)
    })
}

/// The voltage that a ramp on a net has to reach by the data of the pin there
fn ramp_end(cx: &Circuit, net: NetId) -> Option<Known> {
    pin_data(cx, net, |name, entry, pin| {
        let source = Provenance::PartDb {
            file: entry.file.clone(),
            entry: format!("{} ramp_end", entry.entry),
        };
        let spread = Spread::exact(pin.ramp_end?);
        let name = format!("{name} end of the ramp");
        Some(Known::input(name, spread, Unit::Volt, source))
    })
}

/// The first answer of `read` for a pin on a net that the part data describes; it gets the pin's name
fn pin_data(
    cx: &Circuit,
    net: NetId,
    read: impl Fn(&str, &part_data::PartEntry, &part_data::PinData) -> Option<Known>,
) -> Option<Known> {
    net_pins(cx.board(), net).find_map(|pin| {
        let part = cx.board().pin(pin).part;
        let entry = cx
            .data
            .entries
            .get(&part)
            .filter(|_| cx.view.fitted(part))?;
        let described = entry.data.pins.iter();
        let mut described =
            described.filter(|d| named_pins(cx.view, part, &d.names).contains(&pin));
        described.find_map(|d| read(&cx.pin_name(pin), entry, d))
    })
}

/// The voltage of a net: a rail's, the end of the ramp on it, or what the current of a pin makes across the resistor
/// to ground
fn signal_volts(cx: &Circuit, net: NetId) -> Reading {
    let volts = cx.volts(net);
    if volts.is_ok() || cx.power.is_power_net(net) {
        return volts;
    }
    if let Some(end) = ramp_end(cx, net) {
        return Ok(end);
    }
    match (pin_current(cx, net), ohms_to_ground(cx, net)) {
        (Some(amps), Some(ohms)) => compute(Unit::Volt, &[&Ok(amps), &ohms], |v| v[0] * v[1]),
        _ => volts,
    }
}

/// The voltage from one end of a part to the other
fn volts_across(cx: &Circuit, edge: &Edge) -> Reading {
    let [a, b] = [edge.a, edge.b].map(|net| signal_volts(cx, net));
    if cx.power.is_ground(edge.b) {
        return a;
    }
    if cx.power.is_ground(edge.a) {
        return b;
    }
    compute(Unit::Volt, &[&a, &b], |v| v[0] - v[1])
}

/// The highest temperature for which the maker of one order code states the leakage, °C
fn last_stated(passive: &Passive, code: usize) -> f64 {
    let hot = [
        (125.0, PassiveParam::LeakageX125),
        (105.0, PassiveParam::LeakageX105),
        (85.0, PassiveParam::LeakageX85),
    ];
    let is_stated = |param| passive.each(param).get(code).is_some_and(Option::is_some);
    let last = hot.into_iter().find(|(_, param)| is_stated(*param));
    last.map_or(ROOM, |(celsius, _)| celsius)
}

/// The most a capacitor leaks at the highest ambient temperature
fn leakage_entry(work: &Work, part: PartId) -> Option<Entry> {
    let cx = work.cx;
    let passive = cx.tech.get(part)?;
    let edge = only_edge(cx, part)?;
    // A ceramic states an insulation resistance instead: its leakage matters in a few roles only
    let is_leaky = [PassiveParam::Leakage, PassiveParam::LeakageCv]
        .iter()
        .any(|param| passive.best(*param).is_some());
    let is_wanted = work.is_asked || is_leaky || work.has_role(part, &LEAKY_ROLES);
    if passive.kind != PassiveKind::Capacitor || !is_wanted {
        return None;
    }
    let farads = cx.values.get(part).value;
    let most = |volts: f64, celsius: f64| leakage::worst(passive, farads, volts, celsius);
    let volts = work.volts_or(|| volts_across(cx, edge));
    let hot = work.hottest();
    let celsius = hot.spread.nominal;
    let each = leakage::each(passive, farads, 1.0, ROOM);
    let is_known = each.iter().all(Option::is_some);
    // A current computed from the voltage and the temperature
    let by_volts = |unit: Unit, formula: &dyn Fn(f64, f64) -> f64| -> Reading {
        if !is_known {
            return Err(unstated(cx, part, "leakage current"));
        }
        let known = compute(unit, &[&volts, &Ok(hot.clone())], |v| {
            most(v[0], v[1]).map_or(f64::NAN, |l| formula(v[0], l.amps))
        })?;
        let nominal = volts.as_ref().map_or(0.0, |v| v.spread.nominal);
        Ok(match most(nominal, celsius) {
            Some(found) => {
                let name = format!("{} leakage", cx.part_name(part));
                let input = Input::new(name, Value::text(found.how), found.source);
                resting_on(Ok(known), input)?
            }
            None => known,
        })
    };
    let amps = by_volts(Unit::Ampere, &|_, amps| amps);
    let ohms = by_volts(Unit::Ohm, &|volts, amps| volts.abs() / amps);
    let mut entry = Entry::new(format!("{} leakage", cx.part_name(part)))
        .about([part])
        .about([edge.a, edge.b]);
    entry.figures = vec![
        Figure::new(
            "Leakage current",
            "The most that the maker allows to flow through the capacitor at this voltage and the highest ambient temperature.",
            &amps,
        ),
        Figure::new("Voltage", "The voltage across the capacitor.", &volts),
        Figure::new(
            "Resistance",
            "The resistor that would take the same current from this voltage.",
            &ohms,
        ),
    ];
    let signals = [edge.a, edge.b].into_iter();
    let mut signals = signals.filter(|net| !cx.power.is_power_net(*net));
    if let Some(current) = signals.find_map(|net| pin_current(cx, net)) {
        let error = compute(Unit::Percent, &[&amps, &Ok(current)], |v| {
            100.0 * v[0] / v[1]
        });
        entry.figures.push(Figure::new(
            "Share of the pin's current",
            "How much of the current that the pin drives leaks away: a voltage or a time that the current sets is off by this share.",
            &error,
        ));
    }
    if let Ok(volts) = &volts
        && is_known
    {
        let volts = volts.spread.nominal;
        let at = |celsius: f64| most(volts, celsius).map_or(f64::NAN, |l| l.amps);
        let worst = most(volts, celsius).and_then(|l| l.mpn);
        let worst = worst.and_then(|code| passive.mpns.iter().position(|field| *field == code));
        let code = worst.and_then(|at| order_code(cx, part, passive, at));
        entry.notes.extend(worst_code(code));
        let end = LEAKAGE_CURVE_END.max(celsius);
        if at(end) > at(ROOM) {
            let x = Axis::linear("Temperature", Unit::Celsius);
            let y = Axis::logarithmic("Leakage current", Unit::Ampere);
            let curve = Curve::new("Leakage current", x, y)
                .line("Leakage current", (ROOM.min(celsius), end, 101), at)
                .mark("Highest ambient temperature", celsius, at(celsius));
            entry.curves.push(curve);
        }
        let last = last_stated(passive, worst.unwrap_or(0));
        if celsius > last {
            entry.notes.push(format!(
                "The maker gives no leakage above {last} °C, so the figure is that of {last} °C. A hotter capacitor leaks more."
            ));
        }
    }
    Some(entry)
}

// Drift

/// The widest temperature coefficient of the order codes, ppm for each kelvin
fn temperature_coefficient(cx: &Circuit, part: PartId, passive: &Passive) -> Reading {
    const WHAT: &str = "temperature coefficient";
    let name = format!("{} {WHAT}, for each kelvin", cx.part_name(part));
    let made_of = passive.each(PassiveParam::Technology);
    let mut widest: Option<Known> = None;
    for (stated, made_of) in passive.each(PassiveParam::Tcr).into_iter().zip(made_of) {
        let band = stated.and_then(|s| Some((s.value().band()?.widest(), &s.fact.source)));
        let is_thick_film = made_of.and_then(Stated::technology) == Some(Technology::ThickFilm);
        let known = match band {
            Some((ppm, source)) => {
                Known::input(&name, Spread::exact(ppm), Unit::Ppm, source.clone())
            }
            None if is_thick_film => Known::assumed(
                &name,
                Spread::exact(THICK_FILM_TCR),
                Unit::Ppm,
                "100 ppm/K, usual for thick film",
            ),
            None => return Err(unstated(cx, part, WHAT)),
        };
        let is_wider = |old: &Known| known.spread.nominal > old.spread.nominal;
        if widest.as_ref().is_none_or(is_wider) {
            widest = Some(known);
        }
    }
    widest.ok_or_else(|| unstated(cx, part, WHAT))
}

/// How far a resistor that sets or measures something moves over temperature and life
fn drift_entry(work: &Work, part: PartId) -> Option<Entry> {
    let cx = work.cx;
    let passive = cx.tech.get(part)?;
    let is_link = cx.values.get(part).value == Some(0.0);
    let is_wanted = work.is_asked || work.has_role(part, &PRECISE_ROLES);
    if passive.kind != PassiveKind::Resistor || is_link || !is_wanted {
        return None;
    }
    let coefficient = temperature_coefficient(cx, part, passive);
    let ambient = work.ambient();
    let kelvin = Ok(Known {
        spread: Spread::exact(swing((ambient.spread.low, ambient.spread.high))),
        unit: Unit::Kelvin,
        inputs: ambient.inputs,
    });
    let life = cx.param(part, PassiveParam::Stability, Unit::Percent, f64::max);
    let by_temperature = compute(Unit::Percent, &[&coefficient, &kelvin], |v| {
        100.0 * drift(v[0], v[1], 0.0)
    });
    let total = compute(Unit::Percent, &[&coefficient, &kelvin, &life], |v| {
        100.0 * drift(v[0], v[1], v[2] / 100.0)
    });
    let ohms = cx.main_value(part);
    let moved = |way: f64| {
        compute(Unit::Ohm, &[&ohms, &total], |v| {
            v[0] * (1.0 + way * v[1] / 100.0)
        })
    };
    let (ends, inputs) = match (moved(-1.0), moved(1.0)) {
        (Ok(low), Ok(high)) => (
            Value::range(low.spread.low, high.spread.high, Unit::Ohm),
            low.inputs,
        ),
        (Err(missing), _) | (_, Err(missing)) => (Value::unknown(missing.0), Vec::new()),
    };
    let roles = cx.roles.get(part);
    let mut entry = Entry::new(format!("{} drift", cx.part_name(part)))
        .about([part])
        .about(roles.iter().filter_map(|role| role.value.part))
        .about(only_edge(cx, part).into_iter().flat_map(|e| [e.a, e.b]));
    entry.figures = vec![
        Figure::new(
            "Drift",
            "How far the resistance can move from its first value, up or down, by temperature and age together.",
            &total,
        ),
        Figure::new(
            "Drift by temperature",
            "How far the resistance moves, up or down, between 25 °C and the ambient temperature farthest from it.",
            &by_temperature,
        ),
        Figure::new(
            "Drift by age",
            "How far the resistance moves, up or down, in the load life test of the maker.",
            &life,
        ),
        Figure::new(
            "Resistance",
            "The value of the resistor with its tolerance when it is new.",
            &ohms,
        ),
        Figure::of(
            "Resistance over life",
            "The lowest and the highest resistance with tolerance, temperature and age at their worst.",
            ends,
            inputs,
        ),
    ];
    let role = roles.iter().find(|r| PRECISE_ROLES.contains(&r.value.role));
    if let Some(role) = role {
        let serves = role.value.part.map(|p| format!(" of {}", cx.part_name(p)));
        entry.notes.push(format!(
            "The role of the resistor on the board: {}{}.",
            role.value.role.name(),
            serves.unwrap_or_default()
        ));
    }
    Some(entry)
}

// Self-heating

/// A thermistor between a rail or a ground and resistors to others
struct Biased {
    /// The rail or ground at its end, then the far nets of the resistors, each once
    nets: Vec<NetId>,
    /// The resistors, each with the place of its far net in `nets`
    partners: Vec<(PartId, usize)>,
    tap: NetId,
}

impl Biased {
    /// `None` for a part that is no NTC thermistor, for one between two rails, which limits an inrush current, and
    /// for one without a resistor to a rail or ground, whose current is not known from resistors alone
    fn of(cx: &Circuit, part: PartId) -> Option<Biased> {
        let kind = Some(ThermistorKind::Ntc);
        if cx.classes.get(part) != (PartClass::Thermistor { kind }) {
            return None;
        }
        let edge = only_edge(cx, part)?;
        let (end, tap) = match [edge.a, edge.b].map(|net| cx.power.is_power_net(net)) {
            [true, false] => (edge.a, edge.b),
            [false, true] => (edge.b, edge.a),
            _ => return None,
        };
        let mut nets = vec![end];
        let mut partners = Vec::new();
        for e in cx.conduction.edges_at(tap) {
            let far = e.far(tap);
            let Element::Resistor(ohms) = e.element else {
                continue;
            };
            if e.part == part || !cx.power.is_power_net(far) {
                continue;
            }
            // A 0 Ω link ties the tap to the rail: the thermistor divides nothing
            if ohms == Some(0.0) {
                return None;
            }
            let at = nets.iter().position(|net| *net == far);
            let at = at.unwrap_or_else(|| {
                nets.push(far);
                nets.len() - 1
            });
            partners.push((e.part, at));
        }
        (!partners.is_empty()).then_some(Biased {
            nets,
            partners,
            tap,
        })
    }

    /// The power in a thermistor of `ohms`, W, from the voltages of [`Biased::nets`] and then the resistances of
    /// [`Biased::partners`]
    fn watts(&self, ohms: f64, circuit: &[f64]) -> f64 {
        let (volts, partners) = circuit.split_at(self.nets.len());
        let (open, inner) = self.source(volts, partners);
        divided_power(open - volts[0], ohms, inner)
    }

    fn source(&self, volts: &[f64], partners: &[f64]) -> (f64, f64) {
        let resistors = self.partners.iter().zip(partners);
        let resistors: Vec<(f64, f64)> = resistors
            .map(|((_, net), ohms)| (*ohms, volts[*net]))
            .collect();
        thevenin(&resistors)
    }
}

/// The lowest dissipation constant of the order codes, W for each kelvin; a small chip gets an assumed one
fn dissipation(cx: &Circuit, part: PartId) -> Reading {
    const WHAT: &str = "dissipation constant";
    let stated = cx.param(
        part,
        PassiveParam::DissipationConstant,
        Unit::Watt,
        f64::min,
    );
    let size = Package::of(cx.board(), part).and_then(|p| CaseSize::parse(p.size?));
    let is_small = size.is_some_and(|size| CaseSize::parse(CHIP_CASE_MAX) >= Some(size));
    if stated.is_ok() || !is_small {
        return stated;
    }
    let name = format!("{} {WHAT}, for each kelvin", cx.part_name(part));
    let rule = "1 mW/K, usual for a chip thermistor up to 0805";
    let spread = Spread::exact(CHIP_DISSIPATION);
    Ok(Known::assumed(name, spread, Unit::Watt, rule))
}

/// How much warmer than the air a thermistor makes itself
fn self_heating_entry(work: &Work, part: PartId) -> Option<Entry> {
    let cx = work.cx;
    let biased = Biased::of(cx, part)?;
    let ohms = cx.main_value(part);
    let constant = dissipation(cx, part);
    let b = cx.param(part, PassiveParam::NtcB, Unit::Kelvin, f64::max);
    let volts = biased.nets.iter().map(|net| cx.volts(*net));
    let partners = biased.partners.iter().map(|(p, _)| cx.main_value(*p));
    let circuit: Vec<Reading> = volts.chain(partners).collect();

    let at_room = compute(Unit::Watt, &all(&[&ohms], &circuit), |v| {
        biased.watts(v[0], &v[1..])
    });
    let room = compute(Unit::Kelvin, &all(&[&constant, &ohms], &circuit), |v| {
        biased.watts(v[1], &v[2..]) / v[0]
    });
    let celsius = warmest(work, &biased, &ohms, &b, &circuit);
    // The power is highest where both resistances are equal: there the ends by the tolerances are near the nominal
    let by_heat = all(&[&constant, &celsius, &b, &ohms], &circuit);
    let highest = compute(Unit::Kelvin, &by_heat, |v| {
        biased.watts(ntc_ohms(v[3], v[2], v[1]), &v[4..]) / v[0]
    });

    let mut entry = Entry::new(format!("{} self-heating", cx.part_name(part)))
        .about([part])
        .about(biased.partners.iter().map(|(p, _)| *p))
        .about([biased.tap])
        .about(biased.nets.iter().copied());
    entry.figures = vec![
        Figure::new(
            "Highest self-heating",
            "How much warmer than its surroundings the measuring current makes the thermistor, at the ambient temperature where that is most: the reading is too high by this.",
            &highest,
        ),
        Figure::new(
            "Temperature of the highest self-heating",
            "The ambient temperature at which the thermistor warms itself most.",
            &celsius,
        ),
        Figure::new(
            "Self-heating at 25 °C",
            "How much warmer than its surroundings the measuring current makes the thermistor at 25 °C.",
            &room,
        ),
        Figure::new(
            "Power at 25 °C",
            "The power that the thermistor turns into heat at 25 °C.",
            &at_room,
        ),
        Figure::new(
            "Dissipation constant",
            "The power that makes the thermistor one kelvin warmer than still air.",
            &constant,
        ),
    ];
    let nominal: Option<Vec<f64>> = by_heat
        .iter()
        .map(|r| r.as_ref().ok().map(|known| known.spread.nominal))
        .collect();
    if let (Some(v), Ok(highest)) = (nominal, &highest) {
        let (from, to) = NTC_CURVE;
        let over = (from.min(v[1]), to.max(v[1]), 166);
        let x = Axis::linear("Ambient temperature", Unit::Celsius);
        let y = Axis::linear("Self-heating", Unit::Kelvin);
        let curve = Curve::new("Self-heating", x, y)
            .line("Self-heating", over, |t| {
                biased.watts(ntc_ohms(v[3], v[2], t), &v[4..]) / v[0]
            })
            .mark("Highest on this board", v[1], highest.spread.nominal);
        entry.curves.push(curve);
    }
    Some(entry)
}

/// The ambient temperature at which the thermistor takes the most power: an end of the range, or where its resistance
/// equals that of the resistors
fn warmest(
    work: &Work,
    biased: &Biased,
    ohms: &Reading,
    b: &Reading,
    circuit: &[Reading],
) -> Reading {
    let ambient = work.ambient();
    let (low, high) = (ambient.spread.low, ambient.spread.high);
    let mut known = compute(Unit::Celsius, &all(&[ohms, b], circuit), |v| {
        let (volts, partners) = v[2..].split_at(biased.nets.len());
        let (_, inner) = biased.source(volts, partners);
        let matched = ntc_celsius(v[0], v[1], inner);
        if !matched.is_finite() {
            return f64::NAN;
        }
        let watts = |celsius: f64| biased.watts(ntc_ohms(v[0], v[1], celsius), &v[2..]);
        [low, high]
            .into_iter()
            .fold(matched.clamp(low, high), |most, end| {
                if watts(end) > watts(most) { end } else { most }
            })
    })?;
    known.spread = Spread::exact(known.spread.nominal);
    known.inputs.extend(ambient.inputs);
    Ok(known)
}

// Pulses

/// The capacitors from a net to a ground, also behind links without resistance, one for each element of an array
fn bank(cx: &Circuit, net: NetId) -> Vec<PartId> {
    let mut nets = BTreeSet::from([net]);
    let mut todo = vec![net];
    let mut found = Vec::new();
    while let Some(net) = todo.pop() {
        for edge in cx.conduction.edges_at(net) {
            let far = edge.far(net);
            let is_ground = cx.power.is_ground(far);
            match edge.element {
                Element::Capacitor(_) if is_ground => found.push(edge.part),
                Element::Short | Element::Resistor(Some(0.0)) if !is_ground && nets.insert(far) => {
                    todo.push(far);
                }
                _ => {}
            }
        }
    }
    found.sort_unstable();
    found
}

/// The single-pulse curve of an order code
struct PulseCurve {
    power: PulsePower,
    source: Provenance,
    at: usize,
}

/// The single-pulse curve of each order code
///
/// # Errors
///
/// No source states a point of the curve of one of them.
fn pulse_curves(cx: &Circuit, part: PartId) -> Result<Vec<PulseCurve>, Missing> {
    let missing = || unstated(cx, part, "single-pulse power");
    let passive = cx.tech.get(part).ok_or_else(missing)?;
    let points = PULSE_POINTS.map(|(param, seconds)| (seconds, passive.each(param)));
    let codes = passive.mpns.len().max(1);
    let curve = |at: usize| -> Result<PulseCurve, Missing> {
        let mut source = None;
        let mut watts = Vec::new();
        for (seconds, each) in &points {
            let Some(stated) = each.get(at).copied().flatten() else {
                continue;
            };
            if let Some(number) = stated.value().number().filter(|w| *w > 0.0) {
                watts.push([*seconds, number]);
                source.get_or_insert_with(|| stated.fact.source.clone());
            }
        }
        let source = source.ok_or_else(missing)?;
        let doc = source.to_string();
        Ok(PulseCurve {
            power: PulsePower { watts, doc },
            source,
            at,
        })
    };
    (0..codes).map(curve).collect()
}

/// The curve that allows the least power in a pulse of `seconds`
fn weakest(cx: &Circuit, part: PartId, seconds: &Reading) -> Result<PulseCurve, Missing> {
    let shortest = seconds.as_ref().map_err(Clone::clone)?.spread;
    let mut weakest: Option<(f64, PulseCurve)> = None;
    for curve in pulse_curves(cx, part)? {
        let (Some(_), Some(watts)) = (
            curve.power.at(shortest.low),
            curve.power.at(shortest.nominal),
        ) else {
            return Err(Missing::new(format!(
                "The pulse is shorter than the first point of the single-pulse curve of {}.",
                cx.part_name(part)
            )));
        };
        if weakest.as_ref().is_none_or(|(least, _)| watts < *least) {
            weakest = Some((watts, curve));
        }
    }
    let weakest = weakest.map(|(_, curve)| curve);
    weakest.ok_or_else(|| unstated(cx, part, "single-pulse power"))
}

/// A resistor that carries the whole charge of capacitors in one go
struct Pulse {
    resistor: PartId,
    title: String,
    /// The net that the voltage is on
    rail: NetId,
    /// The net of the capacitors
    bank: NetId,
    capacitors: Vec<PartId>,
    /// The transistor or switch that starts a discharge
    switch: Option<PartId>,
}

/// A resistor beside the switch of a supply, which charges what is behind it before the switch closes. Not one with
/// a supply on both sides or on none: which side charges is not known.
fn charges(work: &Work, part: PartId) -> Option<Entry> {
    let cx = work.cx;
    let edge = only_resistor(cx, part)?;
    if !cx.roles.has(part, PassiveRole::InrushLimiter) {
        return None;
    }
    let (rail, end) = match [edge.a, edge.b].map(|net| is_supplied(cx, edge, net)) {
        [true, false] => (edge.a, edge.b),
        [false, true] => (edge.b, edge.a),
        _ => return None,
    };
    let title = format!("{} charges {}", cx.part_name(part), cx.net_name(end));
    let pulse = Pulse {
        resistor: part,
        title,
        rail,
        bank: end,
        capacitors: bank(cx, end),
        switch: None,
    };
    pulse.entry(work)
}

/// Whether a supply feeds a net without the resistor or what lies beside it
fn is_supplied(cx: &Circuit, resistor: &Edge, net: NetId) -> bool {
    let nodes = &cx.power.switching_nodes;
    let pass = |l: &Link| {
        let is_beside = [(l.a, l.b), (l.b, l.a)].contains(&(resistor.a, resistor.b));
        !is_beside && !nodes.contains(&l.a) && !nodes.contains(&l.b)
    };
    let region = cx.feeds.region([net], &pass);
    region
        .keys()
        .any(|net| !cx.feeds.sources_on(*net).is_empty())
}

/// A resistor that a transistor or a switch puts across a rail. Not one that is always across it, which takes a steady
/// power, and not one with anything else between it and the switch.
fn discharges(work: &Work, part: PartId) -> Option<Entry> {
    let cx = work.cx;
    let edge = only_resistor(cx, part)?;
    let power = cx.power;
    let (rail, switch) = [(edge.a, edge.b), (edge.b, edge.a)]
        .into_iter()
        .filter(|(end, middle)| power.is_power_net(*end) && !power.is_power_net(*middle))
        .find_map(|(end, middle)| {
            let (switch, far) = switch_behind(cx, part, middle)?;
            let rail = match (power.is_ground(end), power.is_ground(far)) {
                (false, true) => end,
                (true, false) if power.is_rail(far) => far,
                _ => return None,
            };
            Some((rail, switch))
        })?;
    let title = format!("{} discharges {}", cx.part_name(part), cx.net_name(rail));
    let pulse = Pulse {
        resistor: part,
        title,
        rail,
        bank: rail,
        capacitors: bank(cx, rail),
        switch: Some(switch),
    };
    pulse.entry(work)
}

/// The transistor or switch that is alone with the resistor on a net, and the net on its other side
fn switch_behind(cx: &Circuit, resistor: PartId, middle: NetId) -> Option<(PartId, NetId)> {
    let parts = net_pins(cx.board(), middle).map(|pin| cx.board().pin(pin).part);
    let others: BTreeSet<PartId> = parts
        .filter(|p| *p != resistor && cx.view.fitted(*p))
        .filter(|p| cx.classes.get(*p) != PartClass::TestPoint)
        .collect();
    let switch = others.first().copied().filter(|_| others.len() == 1)?;
    let is_switch = |e: &Element| matches!(e, Element::Transistor { .. } | Element::Switch);
    let mut edges = cx.conduction.edges_at(middle);
    let edge = edges.find(|e| e.part == switch && is_switch(&e.element))?;
    Some((switch, edge.far(middle)))
}

impl Pulse {
    /// `None` without capacitors: nothing makes a pulse
    fn entry(self, work: &Work) -> Option<Entry> {
        if self.capacitors.is_empty() {
            return None;
        }
        let cx = work.cx;
        let part = self.resistor;
        let volts = work.volts_or(|| cx.volts(self.rail));
        let ohms = cx.main_value(part);
        let farads: Vec<Reading> = self.capacitors.iter().map(|c| cx.main_value(*c)).collect();
        let sum = |farads: &[f64]| farads.iter().sum::<f64>();
        let capacitance = compute(Unit::Farad, &all(&[], &farads), sum);
        let watts = compute(Unit::Watt, &[&volts, &ohms], |v| pulse_watts(v[0], v[1]));
        let seconds = compute(Unit::Second, &[&ohms, &capacitance], |v| {
            pulse_seconds(v[0], v[1])
        });
        let joules = compute(Unit::Joule, &[&capacitance, &volts], |v| {
            pulse_joules(v[0], v[1])
        });
        let curve = weakest(cx, part, &seconds);
        let by_curve = |unit: Unit,
                        from: &[&Reading],
                        formula: &dyn Fn(&[f64], &PulsePower) -> f64|
         -> Reading {
            let curve = curve.as_ref().map_err(Clone::clone)?;
            let name = format!("{} single-pulse power", cx.part_name(part));
            let value = Value::text("read from the maker's curve");
            let input = Input::new(name, value, curve.source.clone());
            resting_on(compute(unit, from, |v| formula(v, &curve.power)), input)
        };
        let allowed = by_curve(Unit::Watt, &[&seconds], &|v, curve| {
            curve.at(v[0]).unwrap_or(f64::NAN)
        });
        let from = [&volts, &ohms, &capacitance];
        let share = by_curve(Unit::Percent, &from, &|v, curve| {
            let allowed = curve.at(pulse_seconds(v[1], v[2])).unwrap_or(f64::NAN);
            100.0 * pulse_watts(v[0], v[1]) / allowed
        });
        let mut entry = Entry::new(self.title.clone())
            .about([part])
            .about(self.switch)
            .about(self.capacitors.iter().copied())
            .about([self.rail, self.bank]);
        entry.figures = vec![
            Figure::new(
                "Pulse energy",
                "The energy that the resistor turns into heat while the capacitors charge or empty.",
                &joules,
            ),
            Figure::new(
                "Peak power",
                "The power in the resistor at the start of the pulse.",
                &watts,
            ),
            Figure::new(
                "Pulse length",
                "How long a pulse of constant peak power with the same energy lasts: half of the time constant. Curves of pulse power are read at this length.",
                &seconds,
            ),
            Figure::new(
                "Allowed power",
                "The power that the resistor stands in a single pulse of this length, by the curve of its maker.",
                &allowed,
            ),
            Figure::new(
                "Share of the allowed power",
                "The peak power as a share of what the resistor stands: above 100 % the pulse can damage it.",
                &share,
            ),
            Figure::new(
                "Voltage",
                "The voltage that the resistor sees at the start of the pulse.",
                &volts,
            ),
            Figure::new(
                "Capacitance",
                "The capacitors that charge or empty through the resistor, together.",
                &capacitance,
            ),
        ];
        if let Ok(share) = &share
            && share.spread.high > 100.0
        {
            let note = "The pulse can take more power than the maker's curve allows.";
            entry.notes.push(note.to_owned());
        }
        if let Ok(curve) = &curve {
            let passive = cx.tech.get(part);
            let code = passive.and_then(|p| order_code(cx, part, p, curve.at));
            entry.notes.extend(worst_code(code));
            if let (Ok(seconds), Ok(watts)) = (&seconds, &watts) {
                let at = [seconds.spread.nominal, watts.spread.nominal];
                entry.curves.extend(pulse_picture(&curve.power, at));
            }
        }
        Some(entry)
    }
}

/// The single-pulse curve of a resistor with the pulse on it: its length and its power
fn pulse_picture(power: &PulsePower, [seconds, watts]: [f64; 2]) -> Option<Curve> {
    let (first, last) = (power.watts.first()?[0], power.watts.last()?[0]);
    let x = Axis::logarithmic("Pulse length", Unit::Second);
    let y = Axis::logarithmic("Power", Unit::Watt);
    let curve = Curve::new("Power of a single pulse", x, y)
        .line("Allowed", (first, last.max(seconds), 101), |s| {
            power.at(s).unwrap_or(f64::NAN)
        })
        .mark("This pulse", seconds, watts);
    Some(curve)
}

// Snubbers

/// The resistor of an RC snubber from the switching node of a converter to a rail or a ground
fn snubber(work: &Work, part: PartId) -> Option<Entry> {
    let cx = work.cx;
    let resistor = only_resistor(cx, part)?;
    if !cx.roles.has(part, PassiveRole::Snubber) {
        return None;
    }
    let (capacitor, converter) = [resistor.a, resistor.b]
        .into_iter()
        .filter(|middle| !cx.power.is_power_net(*middle))
        .find_map(|middle| damped(cx, resistor, middle))?;
    let volts = work.volts_or(|| node_volts(cx, converter));
    let given = work.inputs.known("frequency", "Switching frequency");
    let hertz = given.map_or_else(|| frequency(cx, converter.part), Ok);
    let farads = cx.main_value(capacitor.part);
    let watts = compute(Unit::Watt, &[&farads, &volts, &hertz], |v| {
        snubber_watts(v[0], v[1], v[2])
    });
    let rated = cx.param(part, PassiveParam::Power, Unit::Watt, f64::min);
    let share = compute(Unit::Percent, &[&watts, &rated], |v| 100.0 * v[0] / v[1]);
    let mut entry = Entry::new(format!("{} snubber", cx.part_name(part)))
        .about([part, capacitor.part, converter.part])
        .about([resistor.a, resistor.b, capacitor.a, capacitor.b]);
    entry.figures = vec![
        Figure::new(
            "Power",
            "The heat in the resistor: it takes the charge of the capacitor twice in each switching period.",
            &watts,
        ),
        Figure::new(
            "Rated power",
            "The power that the resistor stands all the time.",
            &rated,
        ),
        Figure::new(
            "Share of the rated power",
            "The heat as a share of the rated power: above 100 % the resistor is overloaded.",
            &share,
        ),
        Figure::new(
            "Voltage",
            "How far the switching node swings, ringing left out.",
            &volts,
        ),
        Figure::new(
            "Switching frequency",
            "How often the converter switches in a second.",
            &hertz,
        ),
    ];
    let note = "The figures assume that the node swings from the lowest to the highest of ground, the input and the output. A transformer, a SEPIC or ringing adds to it.";
    entry.notes.push(note.to_owned());
    Some(entry)
}

/// The capacitor alone with the resistor on `middle`, and the converter whose switching node the two damp
fn damped<'a>(
    cx: &Circuit<'a>,
    resistor: &Edge,
    middle: NetId,
) -> Option<(&'a Edge, &'a Converter)> {
    let mut others = cx
        .conduction
        .edges_at(middle)
        .filter(|e| e.part != resistor.part);
    let (Some(capacitor), None) = (others.next(), others.next()) else {
        return None;
    };
    if !matches!(capacitor.element, Element::Capacitor(_)) {
        return None;
    }
    let ends = [capacitor.far(middle), resistor.far(middle)];
    let converter = cx.tree.converters.iter().find(|c| {
        c.switch_node.is_some_and(|node| {
            let is_end = |net: &NetId| *net == node || cx.power.is_power_net(*net);
            node != middle && ends.contains(&node) && ends.iter().all(is_end)
        })
    })?;
    Some((capacitor, converter))
}

/// The voltage that a switching node swings over: from the lowest to the highest of ground, the input and the output of
/// the converter. A buck swings over its input, a boost over its output, an inverting converter over both together.
fn node_volts(cx: &Circuit, converter: &Converter) -> Reading {
    let name = cx.part_name(converter.part);
    let (Some(input), Some(output)) = (converter.power_input, converter.output) else {
        return Err(Missing::new(format!(
            "The input or the output of {name} is not known: the input `volts` can state the voltage."
        )));
    };
    compute(Unit::Volt, &[&cx.volts(input), &cx.volts(output)], |v| {
        v[0].max(v[1]).max(0.0) - v[0].min(v[1]).min(0.0)
    })
}

/// The switching frequency of a converter: its data's, or what the resistor at its timing pin sets
fn frequency(cx: &Circuit, part: PartId) -> Reading {
    let name = cx.part_name(part);
    let missing = || {
        Missing::new(format!(
            "No source states the switching frequency of {name}: a part file for its MPN or the input `frequency` would."
        ))
    };
    let entry = cx.data.entries.get(&part).ok_or_else(missing)?;
    let figures = &entry.data.figures;
    let called = format!("{name} switching frequency");
    if let Some(fixed) = figures.get("frequency") {
        return datasheet(called, fixed, Unit::Hertz).ok_or_else(missing);
    }
    // The product of the frequency and the resistance, which has no unit of its own
    let product = figures
        .get("frequency_resistor")
        .and_then(|f| datasheet(format!("{called} times its resistor"), f, Unit::One))
        .ok_or_else(missing)?;
    let names = FREQUENCY_PINS.map(str::to_owned);
    let ohms = named_pins(cx.view, part, &names)
        .into_iter()
        .find_map(|pin| ohms_to_ground(cx, cx.board().pin(pin).net?))
        .ok_or_else(missing)?;
    compute(Unit::Hertz, &[&Ok(product), &ohms], |v| v[0] / v[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-12), "{a} is not {b}");
    }

    #[test]
    fn life_by_the_temperature() {
        // 1000 h at 105 °C: 60 K less doubles it six times, and multiplies a polymer's by 10³
        close(Wear::Wet.hours(1000.0, 105.0, 45.0), 64_000.0);
        close(Wear::Polymer.hours(1000.0, 105.0, 45.0), 1e6);
        close(Wear::Hybrid.hours(1000.0, 105.0, 45.0), 64_000.0);
        close(Wear::Wet.hours(1000.0, 105.0, 115.0), 500.0);
        close(ripple_heat(5.0, 2.0, 1.0), 20.0);
    }

    #[test]
    fn a_pulse_has_the_energy_of_its_rectangle() {
        // 470 µF to 48 V through 100 Ω
        let (volts, ohms, farads) = (48.0, 100.0, 470e-6);
        close(pulse_watts(volts, ohms), 23.04);
        close(pulse_seconds(ohms, farads), 23.5e-3);
        close(pulse_joules(farads, volts), 23.04 * 23.5e-3);
        // 1 nF at 24 V and 150 kHz
        close(snubber_watts(1e-9, 24.0, 150e3), 86.4e-3);
    }

    #[test]
    fn resistors_as_one_source() {
        // 1 kΩ to 5 V and 1 kΩ to ground: 2.5 V behind 500 Ω
        let (volts, ohms) = thevenin(&[(1e3, 5.0), (1e3, 0.0)]);
        close(volts, 2.5);
        close(ohms, 500.0);
    }
}
