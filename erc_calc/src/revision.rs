//! Revision resistors (RPT-19). The voltage of each revision resistor and the revision it stands for.
//!
//! A board tells its revision to the firmware by a divider on an ADC input: one resistor stays the same, the other has
//! another value on each revision. The table proposes these values. It splits the range of the ADC into equal windows,
//! one for each revision, and puts each voltage in the middle of its window, so that neither a missing nor a shorted
//! resistor reads as the middle of one.
//!
//! The name of the net is what tells such a divider from one that measures: `BOARD_ID`, `HW_REV`, `RID_REV`
//! ([`is_revision_name`]). Not of this kind: a reversed supply (`VIN_REV`), a direction (`MOTOR_REV`), the ID pin of a
//! USB connector (`USB_ID`), a strap with one resistor on a digital pin, a divider that no IC reads, and one whose top
//! is a signal from outside the board, such as a `REV` wire of a connector. A resistor without a readable value is of
//! this kind all the same: schematics leave the value open where it follows the revision.
//!
//! [`Leg`] and [`Windows`] have the formulas, on plain numbers.

use crate::circuit::Circuit;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Table, Value};
use crate::input::{Choice, InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_model::{ESeries, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeMap;

/// The most revisions of a table: the letters of the alphabet
const REVISIONS_MAX: f64 = 26.0;
/// The points of the curve
const CURVE_POINTS: usize = 101;

/// The voltage of each revision resistor and the revision it stands for.
pub static CALC: Calculation = Calculation {
    name: "revision",
    title: "Revision resistors",
    summary: "The voltage of each revision resistor and the revision it stands for.",
    features: &["RPT-19"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "net",
        title: "Net",
        help: "The net between the two resistors, for a revision divider whose name does not say what it is. Without it, the names of the nets decide.",
        kind: InputKind::Net,
    },
    InputSpec {
        key: "revisions",
        title: "Revisions",
        help: "How many revisions the firmware tells apart, which sets the windows of the table.",
        kind: InputKind::Number {
            unit: Unit::One,
            default: Some(8.0),
            min: 2.0,
            max: REVISIONS_MAX,
        },
    },
    InputSpec {
        key: "names",
        title: "Names",
        help: "How the revisions are named, from the lowest voltage up.",
        kind: InputKind::Choice {
            options: &[
                Choice {
                    key: "alpha",
                    title: "A, B, C",
                },
                Choice {
                    key: "numeric",
                    title: "1, 2, 3",
                },
            ],
            default: "alpha",
        },
    },
    InputSpec {
        key: "varies",
        title: "Resistor that varies",
        help: "Which resistor has another value on each revision. `auto` takes the one without a readable value, else the lower one.",
        kind: InputKind::Choice {
            options: &[
                Choice {
                    key: "auto",
                    title: "By the schematic",
                },
                Choice {
                    key: "bottom",
                    title: "The lower one",
                },
                Choice {
                    key: "top",
                    title: "The upper one",
                },
            ],
            default: "auto",
        },
    },
    InputSpec {
        key: "series",
        title: "Series",
        help: "The E-series that the resistors of the table come from.",
        kind: InputKind::Choice {
            options: &[
                Choice {
                    key: "e12",
                    title: "E12",
                },
                Choice {
                    key: "e24",
                    title: "E24",
                },
                Choice {
                    key: "e96",
                    title: "E96",
                },
            ],
            default: "e96",
        },
    },
    InputSpec {
        key: "tolerance",
        title: "Tolerance",
        help: "The tolerance of the resistors of the table. The other resistor has the tolerance of its part.",
        kind: InputKind::Number {
            unit: Unit::Percent,
            default: Some(1.0),
            min: 0.0,
            max: 20.0,
        },
    },
    InputSpec {
        key: "bits",
        title: "ADC resolution",
        help: "The number of bits of the ADC result, for the codes in the table.",
        kind: InputKind::Number {
            unit: Unit::One,
            default: Some(12.0),
            min: 4.0,
            max: 24.0,
        },
    },
    InputSpec {
        key: "top",
        title: "Top voltage",
        help: "The voltage on top of the dividers. Without it, the voltage of the net on top counts, or of the supply of the pin that drives it.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 0.1,
            max: 100.0,
        },
    },
];

/// The side of the divider whose resistor has another value on each revision
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    /// Between the tap and the net on top
    Top,
    /// Between the tap and the ground
    Bottom,
}

impl Leg {
    /// The tap voltage as a share of the top voltage: the lower resistance over the sum of both (Horowitz and Hill,
    /// The Art of Electronics, 3rd edition, chapter 1)
    pub fn share(self, varying: f64, fixed: f64) -> f64 {
        match self {
            Leg::Top => fixed / (varying + fixed),
            Leg::Bottom => varying / (varying + fixed),
        }
    }

    /// The varying resistance that gives a share: [`Leg::share`] solved for it, ohms
    pub fn varying_ohms(self, share: f64, fixed: f64) -> f64 {
        match self {
            Leg::Top => fixed * (1.0 - share) / share,
            Leg::Bottom => fixed * share / (1.0 - share),
        }
    }
}

/// The range of the ADC in equal windows, one for each revision
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Windows {
    /// How many there are
    pub count: u32,
}

impl Windows {
    /// The ends of a window as shares of the range
    pub fn ends(self, at: u32) -> (f64, f64) {
        let share = |edge: u32| f64::from(edge) / f64::from(self.count);
        (share(at), share(at + 1))
    }

    /// The middle of a window as a share of the range
    pub fn middle(self, at: u32) -> f64 {
        (f64::from(at) + 0.5) / f64::from(self.count)
    }

    /// The window that has the code of a share, as [`Windows::codes`] deals them out: firmware sees the code alone, so
    /// a share just past the end of a window still belongs to it
    pub fn of(self, share: f64, bits: u32) -> u32 {
        let at = (code(share, bits) * u64::from(self.count)) >> bits;
        u32::try_from(at).map_or(self.count - 1, |at| at.min(self.count - 1))
    }

    /// How far a share stays from the nearer end of a window; negative outside
    pub fn margin(self, at: u32, share: f64) -> f64 {
        let (low, high) = self.ends(at);
        (share - low).min(high - share)
    }

    /// The first and the last code of a window for an ideal ADC of `bits`; `None` for a window without a code, which
    /// an ADC of few bits leaves between many revisions
    pub fn codes(self, at: u32, bits: u32) -> Option<(u64, u64)> {
        let first = |edge: u32| (u64::from(edge) << bits).div_ceil(u64::from(self.count));
        let (first, end) = (first(at), first(at + 1));
        (first < end).then(|| (first, end - 1))
    }
}

/// The result of an ideal ADC of `bits`: the share of the reference times 2^bits, rounded down, at most the last code
fn code(share: f64, bits: u32) -> u64 {
    let codes = f64::from(bits).exp2();
    (share * codes).floor().clamp(0.0, codes - 1.0) as u64
}

/// Resistors in parallel, ohms; 0 with a 0 Ω link among them
fn parallel(ohms: &[f64]) -> f64 {
    if ohms.contains(&0.0) {
        return 0.0;
    }
    1.0 / ohms.iter().map(|r| 1.0 / r).sum::<f64>()
}

/// Whether the name of a net says that it tells the revision or the kind of the board: `BOARD_ID`, `HW_REV`,
/// `PCB_VER`, `RID_REV`. Every word of the name has to fit, so that `VIN_REV`, `MOTOR_REV` and `USB_ID` do not. `REV`
/// also means reverse: with a word for detecting or selecting alone (`REV_DET`, `REV_SEL`) it is a polarity or a
/// direction.
pub fn is_revision_name(name: &str) -> bool {
    /// Says it alone
    const ALONE: &[&str] = &[
        "REV", "REVISION", "HWREV", "BOARDREV", "BRDREV", "PCBREV", "HWVER", "PCBVER", "HWID",
        "BOARDID", "BRDID", "PCBID", "RID", "REVID",
    ];
    /// Says it together with a word of [`KIND`]
    const BOARD: &[&str] = &[
        "HW", "HARDWARE", "BOARD", "BRD", "PCB", "PCBA", "CARD", "MODULE",
    ];
    const KIND: &[&str] = &["ID", "VER", "VERSION", "VARIANT"];
    /// Says nothing against it
    const BESIDE: &[&str] = &[
        "ADC", "AIN", "AN", "STRAP", "RES", "BOM", "PRODUCT", "MCU", "",
    ];
    /// Makes a reverse polarity or a direction of a lone `REV`
    const DETECTS: &[&str] = &["SENSE", "SNS", "DET", "DETECT", "SEL"];
    let words = words(name);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let fits = |w: &String| {
        [ALONE, BOARD, KIND, BESIDE, DETECTS]
            .iter()
            .any(|list| list.contains(&w.as_str()))
    };
    let is_clear = |w: &String| w != "REV" && ALONE.contains(&w.as_str());
    let is_reverse = has(DETECTS) && !has(BOARD) && !has(KIND) && !words.iter().any(is_clear);
    (has(ALONE) || (has(BOARD) && has(KIND))) && words.iter().all(fits) && !is_reverse
}

/// The words of a net's own name in capitals, without the sheet and without digits at the end: `/MCU/BoardId1` has
/// `BOARD` and `ID`
fn words(name: &str) -> Vec<String> {
    let own = name.rsplit('/').next().unwrap_or(name);
    let mut words = vec![String::new()];
    let mut before = ' ';
    for c in own.chars() {
        let is_new = !c.is_alphanumeric() || (c.is_uppercase() && before.is_lowercase());
        if is_new {
            words.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(c.to_uppercase());
        }
        before = c;
    }
    let trimmed = words
        .iter()
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()).to_owned());
    trimmed.collect()
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    if let Some(net) = inputs.net("net") {
        let entries = Strap::at(cx, net).map(|strap| Found::of(cx, strap, inputs).entry());
        return Answer::of(
            entries.into_iter().collect(),
            format!(
                "{} is not between a resistor to the ground and one to a single other net, with an IC that reads it.",
                cx.net_name(net)
            ),
        );
    }
    let entries = (0..cx.board().nets.len())
        .map(NetId::from_index)
        .filter(|net| is_revision_name(cx.net_name(*net)))
        .filter_map(|net| Strap::at(cx, net))
        .filter(|strap| cx.power.is_rail(strap.top) || driver(cx, strap.top).is_some())
        .map(|strap| Found::of(cx, strap, inputs).entry());
    Answer::of(
        entries.collect(),
        "The board has no divider from a supply that an IC reads on a net named after the revision, such as `BOARD_ID` or `HW_REV`: the input `net` names another one.",
    )
}

/// A divider that tells the revision, as the board has it
struct Strap {
    tap: NetId,
    top: NetId,
    ground: NetId,
    /// The resistors to the top, in parallel
    upper: Vec<PartId>,
    /// The resistors to the ground, in parallel
    lower: Vec<PartId>,
    /// The IC pins on the tap, or behind a series resistor from it
    readers: Vec<PinId>,
}

impl Strap {
    /// The divider with its tap on `net`. Unlike `erc_analysis::divider` it takes a resistor without a readable value.
    fn at(cx: &Circuit, net: NetId) -> Option<Strap> {
        if cx.power.is_power_net(net) {
            return None;
        }
        let mut by_net: BTreeMap<NetId, Vec<PartId>> = BTreeMap::new();
        for edge in cx.conduction.edges_at(net) {
            let is_resistor = matches!(edge.element, Element::Resistor(_))
                && cx.classes.get(edge.part).is_resistor();
            if is_resistor && edge.far(net) != net {
                by_net.entry(edge.far(net)).or_default().push(edge.part);
            }
        }
        let (grounds, others): (Vec<NetId>, Vec<NetId>) =
            by_net.keys().partition(|far| cx.power.is_ground(**far));
        let [ground] = grounds[..] else {
            return None;
        };
        let rails: Vec<NetId> = others
            .iter()
            .copied()
            .filter(|far| cx.power.is_rail(*far))
            .collect();
        let top = match (&rails[..], &others[..]) {
            ([rail], _) => *rail,
            ([], [other]) => *other,
            _ => return None,
        };
        let behind = others.iter().copied().filter(|far| *far != top);
        let readers: Vec<PinId> = std::iter::once(net)
            .chain(behind)
            .flat_map(|net| net_pins(cx.board(), net))
            .filter(|pin| reads(cx, *pin))
            .collect();
        if readers.is_empty() {
            return None;
        }
        Some(Strap {
            tap: net,
            top,
            ground,
            upper: by_net.remove(&top)?,
            lower: by_net.remove(&ground)?,
            readers,
        })
    }
}

/// Whether a pin is one of a fitted IC that can tell voltages apart
fn reads(cx: &Circuit, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes.get(part);
    cx.view.fitted(part)
        && class.is_ic()
        && !matches!(class, PartClass::Opamp | PartClass::Comparator)
}

/// The resistances of parts in parallel as one value
fn together(cx: &Circuit, parts: &[PartId]) -> Reading {
    let each: Vec<Reading> = parts.iter().map(|part| cx.main_value(*part)).collect();
    let each: Vec<&Reading> = each.iter().collect();
    compute(Unit::Ohm, &each, parallel)
}

/// One row of the table
struct Row {
    ohms: Known,
    share: Reading,
}

/// A revision divider with what is known of it and what the inputs ask for
struct Found<'a> {
    cx: Circuit<'a>,
    strap: Strap,
    leg: Leg,
    /// The resistance that has another value on each revision, as this board has it
    varying: Reading,
    fixed: Reading,
    /// The voltage on top
    volts: Reading,
    /// The pin whose supply gives the voltage on top
    driver: Option<PinId>,
    windows: Windows,
    is_numeric: bool,
    series: ESeries,
    /// Of the resistors in the table, percent
    tolerance: f64,
    bits: u32,
}

impl<'a> Found<'a> {
    fn of(cx: &Circuit<'a>, strap: Strap, inputs: &Inputs) -> Found<'a> {
        let (upper, lower) = (together(cx, &strap.upper), together(cx, &strap.lower));
        let leg = match inputs.choice("varies") {
            "top" => Leg::Top,
            "bottom" => Leg::Bottom,
            _ if upper.is_err() && lower.is_ok() => Leg::Top,
            _ => Leg::Bottom,
        };
        let (varying, fixed) = match leg {
            Leg::Top => (upper, lower),
            Leg::Bottom => (lower, upper),
        };
        let (volts, driver) = match inputs.known("top", "Top voltage") {
            Some(known) => (Ok(known), None),
            None => top_volts(cx, strap.top),
        };
        Found {
            cx: *cx,
            strap,
            leg,
            varying,
            fixed,
            volts,
            driver,
            windows: Windows {
                count: inputs.number("revisions").round() as u32,
            },
            is_numeric: inputs.choice("names") == "numeric",
            series: match inputs.choice("series") {
                "e12" => ESeries::E12,
                "e24" => ESeries::E24,
                _ => ESeries::E96,
            },
            tolerance: inputs.number("tolerance"),
            bits: inputs.number("bits").round() as u32,
        }
    }

    /// The resistors that have another value on each revision
    fn varying_parts(&self) -> &[PartId] {
        match self.leg {
            Leg::Top => &self.strap.upper,
            Leg::Bottom => &self.strap.lower,
        }
    }

    fn names(&self, parts: &[PartId]) -> String {
        let names: Vec<&str> = parts.iter().map(|p| self.cx.part_name(*p)).collect();
        names.join(", ")
    }

    /// The name of a revision: a letter or a number
    fn revision(&self, at: u32) -> String {
        match self.is_numeric {
            true => (at + 1).to_string(),
            false => char::from_u32(u32::from('A') + at).map_or_else(String::new, String::from),
        }
    }

    /// The share of the top voltage that a varying resistance gives
    fn share(&self, varying: &Reading) -> Reading {
        compute(Unit::One, &[varying, &self.fixed], |r| {
            self.leg.share(r[0], r[1])
        })
    }

    /// The voltage that a varying resistance gives
    fn level(&self, varying: &Reading) -> Reading {
        compute(Unit::Volt, &[&self.volts, varying, &self.fixed], |v| {
            v[0] * self.leg.share(v[1], v[2])
        })
    }

    /// The resistor for each revision, or why there is no table
    fn rows(&self) -> Result<Vec<Row>, Missing> {
        let fixed = self.fixed.as_ref().map_err(Clone::clone)?.spread.nominal;
        let row = |at: u32| {
            let wanted = self.leg.varying_ohms(self.windows.middle(at), fixed);
            let ohms = self.series.nearest(wanted).ok_or_else(|| {
                Missing::new(
                    "The resistor that stays the same has 0 Ω, so no other one sets the voltage.",
                )
            })?;
            let rule = format!(
                "the {} value nearest to the middle of the window",
                self.series.name()
            );
            let ohms = Known::input(
                format!("Resistor of revision {}", self.revision(at)),
                Spread::tolerance(ohms, self.tolerance),
                Unit::Ohm,
                Provenance::Derived { rule },
            );
            let share = self.share(&Ok(ohms.clone()));
            Ok(Row { ohms, share })
        };
        (0..self.windows.count).map(row).collect()
    }

    /// The lowest margin of a share to the ends of its window, percent of the range
    fn margin(&self, at: u32, share: &Known) -> f64 {
        let Spread { low, high, .. } = share.spread;
        self.windows
            .margin(at, low)
            .min(self.windows.margin(at, high))
            * 100.0
    }

    fn entry(&self) -> Entry {
        let cx = &self.cx;
        let Strap {
            tap,
            top,
            ground,
            upper,
            lower,
            readers,
        } = &self.strap;
        let title = format!("{} from {}", cx.net_name(*tap), cx.net_name(*top));
        let mut entry = Entry::new(title)
            .about([*tap, *top, *ground])
            .about(upper.iter().chain(lower).copied())
            .about(readers.iter().map(|pin| cx.board().pin(*pin).part));
        let share = self.share(&self.varying);
        let own = share
            .as_ref()
            .ok()
            .map(|known| self.windows.of(known.spread.nominal, self.bits));
        let rows = self.rows();
        entry.figures = self.figures(&share, own, &rows);
        entry.notes = self.notes(&share, own, &rows);
        if let Ok(rows) = &rows {
            entry.tables.push(self.table(rows, own));
            entry.curves.extend(self.curve(rows));
        }
        entry
    }

    fn figures(
        &self,
        share: &Reading,
        own: Option<u32>,
        rows: &Result<Vec<Row>, Missing>,
    ) -> Vec<Figure> {
        let (revision, inputs) = match (share, own) {
            (Ok(known), Some(at)) => (Value::text(self.revision(at)), known.inputs.clone()),
            (Err(missing), _) => (Value::unknown(missing.0.clone()), Vec::new()),
            (Ok(_), None) => (Value::unknown("The voltage is in no window."), Vec::new()),
        };
        let code = compute(Unit::One, &[share], |v| code(v[0], self.bits) as f64);
        let source = compute(Unit::Ohm, &[&self.varying, &self.fixed], parallel);
        vec![
            Figure::of(
                "Revision",
                "The revision whose window in the table has the voltage of this board.",
                revision,
                inputs,
            ),
            Figure::new(
                "Voltage",
                "The voltage that the ADC reads on this board.",
                &self.level(&self.varying),
            ),
            Figure::new(
                "Share of the top voltage",
                "The voltage of this board as a share of the voltage on top, which does not change with the supply.",
                share,
            ),
            Figure::new(
                "ADC code",
                "The result of an ideal ADC whose reference is the voltage on top.",
                &code,
            ),
            Figure::new(
                "Top voltage",
                "The voltage on top of the two resistors.",
                &self.volts,
            ),
            Figure::new(
                "Source impedance",
                "The resistance that the ADC sees: both resistors in parallel.",
                &source,
            ),
            Figure::new(
                "Smallest margin",
                "How far the voltages of the table stay from the ends of their windows at the worst tolerances, as a share of the range; the errors of the ADC and the leakage of its pin have to fit in it.",
                &self.smallest_margin(rows),
            ),
        ]
    }

    /// The lowest margin of the table with everything that it rests on
    fn smallest_margin(&self, rows: &Result<Vec<Row>, Missing>) -> Reading {
        let rows = rows.as_ref().map_err(Clone::clone)?;
        let mut least: Option<Known> = None;
        for (at, row) in (0..).zip(rows) {
            let share = row.share.as_ref().map_err(Clone::clone)?;
            let margin = self.margin(at, share);
            if least.as_ref().is_none_or(|l| margin < l.spread.nominal) {
                least = Some(Known {
                    spread: Spread::exact(margin),
                    unit: Unit::Percent,
                    inputs: share.inputs.clone(),
                });
            }
        }
        least.ok_or_else(|| Missing::new("The table has no revisions."))
    }

    fn table(&self, rows: &[Row], own: Option<u32>) -> Table {
        let mut table = Table::new(
            "Revisions",
            &[
                ("Revision", "The letter or the number of the revision"),
                (
                    "Resistor",
                    "The value to mount: the one of the series nearest to the middle of the window",
                ),
                ("Voltage", "The voltage that the ADC reads"),
                ("Share", "The voltage as a share of the voltage on top"),
                (
                    "ADC codes",
                    "The codes that the firmware takes for this revision, for an ADC whose reference is the voltage on top",
                ),
                (
                    "Margin",
                    "How far the voltage stays from the ends of the window at the worst tolerances, as a share of the range",
                ),
            ],
        );
        for (at, row) in (0..).zip(rows) {
            let ohms: Reading = Ok(row.ohms.clone());
            let mut name = self.revision(at);
            if own == Some(at) {
                name.push_str(" (this board)");
            }
            let codes = match self.windows.codes(at, self.bits) {
                Some((first, last)) => Value::text(format!("{first} to {last}")),
                None => Value::unknown(format!(
                    "An ADC of {} bits has no code for this window.",
                    self.bits
                )),
            };
            let margin = match &row.share {
                Ok(share) => Value::number(Spread::exact(self.margin(at, share)), Unit::Percent),
                Err(missing) => Value::unknown(missing.0.clone()),
            };
            table.row(vec![
                Cell::text(name),
                ohms.clone().into(),
                self.level(&ohms).into(),
                row.share.clone().into(),
                codes.into(),
                margin.into(),
            ]);
        }
        table
    }

    /// The voltage over the resistor that varies, or its share of the top voltage where that is not known
    fn curve(&self, rows: &[Row]) -> Option<Curve> {
        let fixed = self.fixed.as_ref().ok()?.spread.nominal;
        let (y, top) = match &self.volts {
            Ok(volts) => (Axis::linear("Voltage", Unit::Volt), volts.spread.nominal),
            Err(_) => (Axis::linear("Share of the top voltage", Unit::One), 1.0),
        };
        let ends = [rows.first()?, rows.last()?].map(|row| row.ohms.spread.nominal);
        let own = self.varying.as_ref().ok().map(|known| known.spread.nominal);
        // A board with 0 Ω has no place on a logarithmic axis
        let all = ends.into_iter().chain(own.filter(|ohms| *ohms > 0.0));
        let low = all.clone().fold(f64::INFINITY, f64::min);
        let high = all.fold(0.0, f64::max);
        let volts = |ohms: f64| top * self.leg.share(ohms, fixed);
        let x = Axis::logarithmic("Resistor", Unit::Ohm);
        let mut curve = Curve::new("Voltage by resistor", x, y).line(
            "Nominal",
            (low, high, CURVE_POINTS),
            volts,
        );
        if let Some(own) = own {
            curve = curve.mark("On this board", own, volts(own));
        }
        Some(curve)
    }

    fn notes(
        &self,
        share: &Reading,
        own: Option<u32>,
        rows: &Result<Vec<Row>, Missing>,
    ) -> Vec<String> {
        let cx = &self.cx;
        let varying = self.names(self.varying_parts());
        let mut notes = Vec::new();
        match rows {
            Ok(_) => notes.push(format!(
                "The table is a proposal with {} equal windows, in which {varying} varies: it holds when the firmware uses the same windows.",
                self.windows.count
            )),
            Err(missing) => notes.push(format!("There is no table: {}", missing.0)),
        }
        if let (Ok(share), Some(at)) = (share, own)
            && self.margin(at, share) < 0.0
        {
            notes.push(format!(
                "With its tolerances, {varying} can also give the voltage of the revision beside {}.",
                self.revision(at)
            ));
        }
        if self
            .smallest_margin(rows)
            .is_ok_and(|m| m.spread.nominal < 0.0)
        {
            notes.push(
                "Voltages of the table leave their windows at the worst tolerances: take fewer revisions, a finer series or closer tolerances.".to_owned(),
            );
        }
        let has_no_code = |at: u32| self.windows.codes(at, self.bits).is_none();
        if rows.is_ok() && (0..self.windows.count).any(has_no_code) {
            notes.push(format!(
                "An ADC of {} bits cannot tell {} revisions apart: take fewer revisions or a finer ADC.",
                self.bits, self.windows.count
            ));
        }
        if let Some(pin) = self.driver {
            notes.push(format!(
                "{} drives {}: the voltage of its supply counts as the voltage on top.",
                cx.pin_name(pin),
                cx.net_name(self.strap.top)
            ));
        }
        notes
    }
}

/// The IC pin that switches a net high: one that only reads or only pulls low does not
fn driver(cx: &Circuit, net: NetId) -> Option<PinId> {
    net_pins(cx.board(), net)
        .filter(|pin| reads(cx, *pin))
        .find(|pin| {
            let drive = cx.pins.drive(*pin);
            drive.is_some_and(|drive| !matches!(drive, Drive::Input | Drive::OpenDrain))
        })
}

/// The voltage on top. A net that a pin switches on only to read the resistors has the voltage of that pin's supply;
/// the pin comes with it.
fn top_volts(cx: &Circuit, top: NetId) -> (Reading, Option<PinId>) {
    let volts = cx.volts(top);
    if volts.is_ok() || cx.power.is_rail(top) {
        return (volts, None);
    }
    let supply = driver(cx, top).and_then(|pin| {
        let supply = cx.pins.get(pin)?.supply.as_ref()?.value;
        Some((cx.volts(supply), pin))
    });
    match supply {
        Some((volts, pin)) => (volts, Some(pin)),
        None => (volts, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    #[test]
    fn a_share_and_its_resistor() {
        // 30 kΩ and 10 kΩ
        close(Leg::Bottom.share(30e3, 10e3), 0.75);
        close(Leg::Top.share(30e3, 10e3), 0.25);
        close(Leg::Bottom.varying_ohms(0.75, 10e3), 30e3);
        close(Leg::Top.varying_ohms(0.25, 10e3), 30e3);
    }

    #[test]
    fn windows_cover_the_range_once() {
        let windows = Windows { count: 8 };
        assert_eq!(windows.ends(3), (0.375, 0.5));
        close(windows.middle(3), 0.4375);
        assert_eq!(
            [0.0, 0.374, 0.375, 1.0].map(|s| windows.of(s, 12)),
            [0, 2, 3, 7]
        );
        close(windows.margin(3, 0.4), 0.025);
        close(windows.margin(3, 0.52), -0.02);
        assert_eq!(windows.codes(0, 12), Some((0, 511)));
        assert_eq!(windows.codes(7, 12), Some((3584, 4095)));
        // 4096 / 3 is 1365.33: code 1365 starts below the edge, 1366 above it
        let thirds = Windows { count: 3 };
        assert_eq!(
            [0, 1, 2].map(|at| thirds.codes(at, 12)),
            [(0, 1365), (1366, 2730), (2731, 4095)].map(Some)
        );
        // 0.3334 is past the first third, but its code is still 1365
        assert_eq!([0.3334, 0.3336].map(|s| thirds.of(s, 12)), [0, 1]);
    }

    #[test]
    fn each_code_is_of_one_window() {
        // More windows than codes: some have none
        for (count, bits) in [(26, 4), (3, 4), (8, 12), (26, 10)] {
            let windows = Windows { count };
            let mut next = 0;
            for at in 0..count {
                let Some((first, last)) = windows.codes(at, bits) else {
                    continue;
                };
                assert_eq!(first, next, "{count} windows, {bits} bits");
                for code in [first, last] {
                    let share = (code as f64 + 0.5) / f64::from(bits).exp2();
                    assert_eq!(windows.of(share, bits), at, "code {code}");
                }
                next = last + 1;
            }
            assert_eq!(next, 1 << bits);
        }
        assert_eq!(Windows { count: 26 }.codes(2, 4), None);
    }

    #[test]
    fn names_that_tell_the_revision() {
        for name in [
            "BOARD_ID",
            "/MCU/HW_REV",
            "RID_REV",
            "RID_PRODUCT",
            "PCB_VER1",
            "BoardId",
            "HWID",
            "ADC_REV",
            "Rev",
            "/HW_ID0",
            "HW_REV_SEL",
            "REVISION_SENSE",
            "RID_REV_DET",
        ] {
            assert!(is_revision_name(name), "{name}");
        }
        for name in [
            "VIN_REV",
            "MOTOR_REV",
            "USB_ID",
            "ID",
            "REVERSE",
            "PREV",
            "REV_DET",
            "REV_SENSE",
            "/REV_SEL",
            "GRID",
            "HW_RESET",
            "BOARD_TEMP",
            "VERSION_V",
            "Net-(U1-REV)",
            "",
        ] {
            assert!(!is_revision_name(name), "{name}");
        }
    }
}
