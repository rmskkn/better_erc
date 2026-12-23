//! The vocabulary of passives: the parameters a source can state of a resistor, capacitor, inductor or ferrite bead,
//! the words their values take, the technologies, and the classes of ceramic dielectrics. The part files, the series
//! table and the checks use the same names.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Two numbers closer than this, relative, are the same value
const SAME_REL: f64 = 1e-6;

/// What a value of a [`PassiveParam`] looks like
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    /// Yes or no
    Flag,
    /// A number in this SI unit, empty for a count
    Number(&'static str),
    /// Below and above a nominal value: a tolerance or a temperature coefficient
    Band,
    /// One of these words
    Word(&'static [&'static str]),
    /// Free text (`X7R`, `0402`, `GRM`)
    Text,
}

/// One parameter of the vocabulary
struct Spec {
    param: PassiveParam,
    name: &'static str,
    kind: ParamKind,
}

const fn spec(param: PassiveParam, name: &'static str, kind: ParamKind) -> Spec {
    Spec { param, name, kind }
}

/// A parameter of a passive
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassiveParam {
    /// What it is made of ([`Technology`])
    Technology,
    /// The maker's series (`GRM`)
    Series,
    /// The EIA case code in inches (`0402`)
    Case,
    /// The metric case code (`7343-31`)
    CaseMetric,
    /// The tolerance of the main value
    Tolerance,
    /// Qualified to AEC-Q200
    AecQ200,
    /// Has a positive terminal
    Polarized,
    Capacitance,
    Resistance,
    Inductance,
    /// The temperature characteristic of a ceramic (`X7R`)
    Dielectric,
    /// Rated DC voltage of a capacitor
    RatedVoltage,
    /// Rated AC voltage, RMS
    RatedVoltageAc,
    /// How the terminations of a ceramic take a bent board
    Termination,
    /// IEC 60384-14 class, `none` for a series that its maker does not certify
    SafetyClass,
    /// Of a series made not to sing
    LowAcoustic,
    /// DC leakage current at the rated voltage and room temperature
    Leakage,
    /// Leakage at room temperature for each farad and volt, A/(F·V): the 0.01 of `0.01·C·V` in µA, µF and V
    LeakageCv,
    /// The leakage below which `leakage_cv` does not go (`0.01·C·V or 3 µA, whichever is greater`)
    LeakageFloor,
    /// How many times the leakage at room temperature the maker allows at 85 °C
    LeakageX85,
    /// The same at 105 °C
    LeakageX105,
    /// The same at 125 °C
    LeakageX125,
    /// The least insulation resistance of a ceramic or film capacitor; with `insulation_rc` the lower one counts
    Insulation,
    /// The least insulation resistance times the capacitance, Ω·F: 100 for 100 MΩ·µF
    InsulationRc,
    /// Largest equivalent series resistance
    Esr,
    /// Rated ripple current, RMS, at 100 kHz and the highest temperature
    RippleCurrent,
    /// Rated life at [`PassiveParam::TemperatureMax`]
    Lifetime,
    /// Largest voltage slope of a film capacitor, V/s
    DvDt,
    /// Temperature coefficient of resistance
    Tcr,
    /// Voltage coefficient of resistance, ppm/V
    Vcr,
    /// Current noise, µV/V in a decade
    NoiseIndex,
    /// Change of value over the load life test, percent
    Stability,
    /// Rated dissipation at 70 °C, unless the source says another temperature
    Power,
    /// Limiting element voltage of a resistor
    WorkingVoltage,
    /// What pulses a resistor is made for
    Pulse,
    /// The power a resistor takes in one rectangular pulse of 10 µs
    #[serde(rename = "pulse_10us")]
    Pulse10us,
    /// The same for 100 µs
    #[serde(rename = "pulse_100us")]
    Pulse100us,
    /// The same for 1 ms
    #[serde(rename = "pulse_1ms")]
    Pulse1ms,
    /// The same for 10 ms
    #[serde(rename = "pulse_10ms")]
    Pulse10ms,
    /// The same for 100 ms
    #[serde(rename = "pulse_100ms")]
    Pulse100ms,
    /// The same for 1 s
    #[serde(rename = "pulse_1s")]
    Pulse1s,
    /// Resists sulfur
    AntiSulfur,
    /// Terminals of a shunt: 2, or 4 for Kelvin sensing
    Terminals,
    NonInductive,
    /// B constant of an NTC, K
    NtcB,
    /// Self-heating of a thermistor, W/K
    DissipationConstant,
    /// Largest voltage between two elements of an array
    ElementVoltage,
    /// The core of an inductor or bead
    Core,
    /// Whether heat makes the core of an inductor lose more for good, as it does with an organic binder
    ThermalAgeing,
    Shielding,
    /// How the winding is made
    Construction,
    /// Saturation current: at the loss of inductance that [`PassiveParam::IsatDrop`] states
    Isat,
    /// The loss of inductance that the saturation current is given at, percent
    IsatDrop,
    /// Current for the temperature rise that [`PassiveParam::IrmsRise`] states
    Irms,
    /// The temperature rise that the current `irms` is given at, K
    IrmsRise,
    /// DC resistance
    Dcr,
    /// Self-resonant frequency
    Srf,
    /// Rated current of a bead or a jumper
    RatedCurrent,
    /// Impedance of a bead at 100 MHz
    Impedance,
    /// The lowest ambient temperature a capacitor is specified for, °C
    TemperatureMin,
    /// The highest temperature an inductor may have, its own heating included, or the temperature that the rated life
    /// of an electrolytic capacitor holds for, °C
    TemperatureMax,
    /// Impedance of an electrolytic capacitor at -25 °C over that at 20 °C, the most the maker allows
    ColdRatio25,
    /// The same at -40 °C
    ColdRatio40,
}

/// Every parameter, in declaration order
const SPECS: &[Spec] = {
    use ParamKind::{Band, Flag, Number, Text, Word};
    use PassiveParam as P;
    &[
        spec(P::Technology, "technology", Word(Technology::WORDS)),
        spec(P::Series, "series", Text),
        spec(P::Case, "case", Text),
        spec(P::CaseMetric, "case_metric", Text),
        spec(P::Tolerance, "tolerance", Band),
        spec(P::AecQ200, "aec_q200", Flag),
        spec(P::Polarized, "polarized", Flag),
        spec(P::Capacitance, "capacitance", Number("F")),
        spec(P::Resistance, "resistance", Number("Ω")),
        spec(P::Inductance, "inductance", Number("H")),
        spec(P::Dielectric, "dielectric", Text),
        spec(P::RatedVoltage, "rated_voltage", Number("V")),
        spec(P::RatedVoltageAc, "rated_voltage_ac", Number("V")),
        spec(
            P::Termination,
            "termination",
            Word(&["standard", "soft", "fail_open", "series_stack"]),
        ),
        spec(
            P::SafetyClass,
            "safety_class",
            Word(&["X1", "X2", "X3", "Y1", "Y2", "Y3", "Y4", "none"]),
        ),
        spec(P::LowAcoustic, "low_acoustic", Flag),
        spec(P::Leakage, "leakage", Number("A")),
        spec(P::LeakageCv, "leakage_cv", Number("A/(F·V)")),
        spec(P::LeakageFloor, "leakage_floor", Number("A")),
        spec(P::LeakageX85, "leakage_x85", Number("")),
        spec(P::LeakageX105, "leakage_x105", Number("")),
        spec(P::LeakageX125, "leakage_x125", Number("")),
        spec(P::Insulation, "insulation", Number("Ω")),
        spec(P::InsulationRc, "insulation_rc", Number("Ω·F")),
        spec(P::Esr, "esr", Number("Ω")),
        spec(P::RippleCurrent, "ripple_current", Number("A")),
        spec(P::Lifetime, "lifetime", Number("h")),
        spec(P::DvDt, "dv_dt", Number("V/s")),
        spec(P::Tcr, "tcr", Band),
        spec(P::Vcr, "vcr", Number("ppm/V")),
        spec(P::NoiseIndex, "noise_index", Number("µV/V")),
        spec(P::Stability, "stability", Number("%")),
        spec(P::Power, "power", Number("W")),
        spec(P::WorkingVoltage, "working_voltage", Number("V")),
        spec(P::Pulse, "pulse", Word(&["standard", "anti_surge"])),
        spec(P::Pulse10us, "pulse_10us", Number("W")),
        spec(P::Pulse100us, "pulse_100us", Number("W")),
        spec(P::Pulse1ms, "pulse_1ms", Number("W")),
        spec(P::Pulse10ms, "pulse_10ms", Number("W")),
        spec(P::Pulse100ms, "pulse_100ms", Number("W")),
        spec(P::Pulse1s, "pulse_1s", Number("W")),
        spec(P::AntiSulfur, "anti_sulfur", Flag),
        spec(P::Terminals, "terminals", Number("")),
        spec(P::NonInductive, "non_inductive", Flag),
        spec(P::NtcB, "ntc_b", Number("K")),
        spec(
            P::DissipationConstant,
            "dissipation_constant",
            Number("W/K"),
        ),
        spec(P::ElementVoltage, "element_voltage", Number("V")),
        spec(
            P::Core,
            "core",
            Word(&[
                "ferrite",
                "powder_iron",
                "metal_composite",
                "air",
                "ceramic",
            ]),
        ),
        spec(P::ThermalAgeing, "thermal_ageing", Flag),
        spec(P::Shielding, "shielding", Word(&["none", "semi", "full"])),
        spec(
            P::Construction,
            "construction",
            Word(&["wound", "multilayer", "thin_film", "moulded"]),
        ),
        spec(P::Isat, "isat", Number("A")),
        spec(P::IsatDrop, "isat_drop", Number("%")),
        spec(P::Irms, "irms", Number("A")),
        spec(P::IrmsRise, "irms_rise", Number("K")),
        spec(P::Dcr, "dcr", Number("Ω")),
        spec(P::Srf, "srf", Number("Hz")),
        spec(P::RatedCurrent, "rated_current", Number("A")),
        spec(P::Impedance, "impedance", Number("Ω")),
        spec(P::TemperatureMin, "temperature_min", Number("°C")),
        spec(P::TemperatureMax, "temperature_max", Number("°C")),
        spec(P::ColdRatio25, "cold_ratio_25", Number("")),
        spec(P::ColdRatio40, "cold_ratio_40", Number("")),
    ]
};

impl PassiveParam {
    /// Every parameter, in declaration order
    pub fn all() -> impl Iterator<Item = PassiveParam> {
        SPECS.iter().map(|s| s.param)
    }

    fn spec(self) -> &'static Spec {
        // A test holds SPECS to the declaration order
        &SPECS[self as usize]
    }

    /// The name the files use (`rated_voltage`)
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    /// The parameter of a name
    pub fn from_name(name: &str) -> Option<PassiveParam> {
        SPECS.iter().find(|s| s.name == name).map(|s| s.param)
    }

    /// What its values look like
    pub fn kind(self) -> ParamKind {
        self.spec().kind
    }

    /// `value` as this parameter takes it, with a dielectric in its usual spelling
    ///
    /// # Errors
    ///
    /// A value of another kind, a number that is negative or not finite, a word the parameter does not have.
    pub fn check(self, value: PassiveValue) -> Result<PassiveValue, String> {
        let name = self.name();
        match (self.kind(), value) {
            (ParamKind::Flag, v @ PassiveValue::Flag(_)) => Ok(v),
            (ParamKind::Number(_), PassiveValue::Number(n))
                if n.is_finite() && (n >= 0.0 || self == PassiveParam::TemperatureMin) =>
            {
                Ok(PassiveValue::Number(n))
            }
            (ParamKind::Band, PassiveValue::Band(b)) if b.is_valid() => Ok(PassiveValue::Band(b)),
            (ParamKind::Word(words), PassiveValue::Word(w)) => {
                if words.contains(&w.as_str()) {
                    Ok(PassiveValue::Word(w))
                } else {
                    Err(format!("{name}: `{w}` is none of {}", words.join(", ")))
                }
            }
            (ParamKind::Text, PassiveValue::Word(w)) if !w.trim().is_empty() => {
                Ok(PassiveValue::Word(match self {
                    PassiveParam::Dielectric => dielectric_code(&w),
                    _ => w.trim().to_owned(),
                }))
            }
            (kind, v) => Err(format!(
                "{name}: `{v}` is not {}",
                match kind {
                    ParamKind::Flag => "true or false",
                    ParamKind::Number(_) => "a number of zero or more",
                    ParamKind::Band => "a band `{ minus = 1, plus = 1, unit = \"%\" }`",
                    ParamKind::Word(_) | ParamKind::Text => "a word",
                }
            )),
        }
    }
}

impl fmt::Display for PassiveParam {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Below and above a nominal value, both as positive amounts
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    pub minus: f64,
    pub plus: f64,
    /// `%`, `ppm/K`, or the unit of the main value (`F` for ±0.25 pF)
    pub unit: String,
}

impl Band {
    /// The same amount both ways
    pub fn symmetric(amount: f64, unit: &str) -> Band {
        Band {
            minus: amount,
            plus: amount,
            unit: unit.to_owned(),
        }
    }

    /// The larger of the two sides
    pub fn widest(&self) -> f64 {
        self.minus.max(self.plus)
    }

    /// The larger side in percent; an absolute one needs the nominal value
    pub fn percent(&self, nominal: Option<f64>) -> Option<f64> {
        if self.unit == "%" {
            return Some(self.widest());
        }
        nominal
            .filter(|n| *n > 0.0 && self.unit != "ppm/K")
            .map(|n| self.widest() / n * 100.0)
    }

    fn is_valid(&self) -> bool {
        [self.minus, self.plus]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0)
    }
}

impl fmt::Display for Band {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if same_number(self.minus, self.plus) {
            write!(f, "±{} {}", self.plus, self.unit)
        } else {
            write!(f, "+{}/-{} {}", self.plus, self.minus, self.unit)
        }
    }
}

/// The value of one parameter; [`PassiveParam::check`] says which kinds a parameter takes
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PassiveValue {
    Flag(bool),
    /// In the unit of the parameter
    Number(f64),
    Band(Band),
    /// A word or a text
    Word(String),
}

fn same_number(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_REL * a.abs().max(b.abs())
}

impl PassiveValue {
    /// Whether two sources state the same: numbers up to rounding noise, words in any case
    pub fn agrees(&self, other: &PassiveValue) -> bool {
        match (self, other) {
            (PassiveValue::Number(a), PassiveValue::Number(b)) => same_number(*a, *b),
            (PassiveValue::Band(a), PassiveValue::Band(b)) => {
                a.unit == b.unit && same_number(a.minus, b.minus) && same_number(a.plus, b.plus)
            }
            (PassiveValue::Word(a), PassiveValue::Word(b)) => a.eq_ignore_ascii_case(b),
            _ => self == other,
        }
    }

    /// The number of a [`PassiveValue::Number`]
    pub fn number(&self) -> Option<f64> {
        match self {
            PassiveValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// The text of a [`PassiveValue::Word`]
    pub fn word(&self) -> Option<&str> {
        match self {
            PassiveValue::Word(w) => Some(w),
            _ => None,
        }
    }

    /// The answer of a [`PassiveValue::Flag`]
    pub fn flag(&self) -> Option<bool> {
        match self {
            PassiveValue::Flag(b) => Some(*b),
            _ => None,
        }
    }

    /// The band of a [`PassiveValue::Band`]
    pub fn band(&self) -> Option<&Band> {
        match self {
            PassiveValue::Band(b) => Some(b),
            _ => None,
        }
    }
}

impl fmt::Display for PassiveValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PassiveValue::Flag(true) => f.write_str("yes"),
            PassiveValue::Flag(false) => f.write_str("no"),
            PassiveValue::Number(n) => write!(f, "{n}"),
            PassiveValue::Band(b) => b.fmt(f),
            PassiveValue::Word(w) => f.write_str(w),
        }
    }
}

/// The technology of a capacitor or resistor. An inductor or bead has a core, shielding and construction instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Technology {
    /// Multilayer ceramic
    Mlcc,
    /// Single-layer ceramic disc
    CeramicDisc,
    /// Solid tantalum with a manganese dioxide cathode
    TaMno2,
    /// Tantalum with a polymer cathode
    TaPolymer,
    /// Tantalum, the cathode not stated
    Tantalum,
    /// Niobium oxide
    NbOxide,
    /// Aluminium with a wet electrolyte
    AlWet,
    /// Aluminium polymer
    AlPolymer,
    /// Aluminium with polymer and a wet electrolyte
    AlHybrid,
    /// Polypropylene film
    FilmPp,
    /// Polyester (PET) film
    FilmPet,
    /// Polyphenylene sulfide film
    FilmPps,
    /// Polyethylene naphthalate film
    FilmPen,
    /// A film capacitor, the film not stated
    Film,
    Mica,
    Glass,
    Silicon,
    /// Electric double layer
    Supercap,
    ThickFilm,
    ThinFilm,
    MetalFilm,
    MetalFoil,
    MetalOxide,
    CarbonFilm,
    CarbonComposition,
    Wirewound,
    /// A metal strip, plate or other metal element: a shunt
    MetalStrip,
}

impl Technology {
    /// Every technology, in declaration order
    pub const ALL: &'static [Technology] = {
        use Technology as T;
        &[
            T::Mlcc,
            T::CeramicDisc,
            T::TaMno2,
            T::TaPolymer,
            T::Tantalum,
            T::NbOxide,
            T::AlWet,
            T::AlPolymer,
            T::AlHybrid,
            T::FilmPp,
            T::FilmPet,
            T::FilmPps,
            T::FilmPen,
            T::Film,
            T::Mica,
            T::Glass,
            T::Silicon,
            T::Supercap,
            T::ThickFilm,
            T::ThinFilm,
            T::MetalFilm,
            T::MetalFoil,
            T::MetalOxide,
            T::CarbonFilm,
            T::CarbonComposition,
            T::Wirewound,
            T::MetalStrip,
        ]
    };

    /// The names, in the order of [`Technology::ALL`]
    pub const WORDS: &'static [&'static str] = &[
        "mlcc",
        "ceramic_disc",
        "ta_mno2",
        "ta_polymer",
        "tantalum",
        "nb_oxide",
        "al_wet",
        "al_polymer",
        "al_hybrid",
        "film_pp",
        "film_pet",
        "film_pps",
        "film_pen",
        "film",
        "mica",
        "glass",
        "silicon",
        "supercap",
        "thick_film",
        "thin_film",
        "metal_film",
        "metal_foil",
        "metal_oxide",
        "carbon_film",
        "carbon_composition",
        "wirewound",
        "metal_strip",
    ];

    /// The name the files use (`ta_polymer`)
    pub fn name(self) -> &'static str {
        // A test holds both lists to the declaration order
        Technology::WORDS[self as usize]
    }

    /// The technology of a name
    pub fn from_name(name: &str) -> Option<Technology> {
        let at = Technology::WORDS.iter().position(|w| *w == name)?;
        Technology::ALL.get(at).copied()
    }

    /// What a finding calls it (`solid tantalum (MnO2)`)
    pub fn describe(self) -> &'static str {
        match self {
            Technology::Mlcc => "multilayer ceramic",
            Technology::CeramicDisc => "ceramic disc",
            Technology::TaMno2 => "solid tantalum (MnO2)",
            Technology::TaPolymer => "tantalum polymer",
            Technology::Tantalum => "tantalum",
            Technology::NbOxide => "niobium oxide",
            Technology::AlWet => "wet aluminium electrolytic",
            Technology::AlPolymer => "aluminium polymer",
            Technology::AlHybrid => "aluminium hybrid polymer",
            Technology::FilmPp => "polypropylene film",
            Technology::FilmPet => "polyester film",
            Technology::FilmPps => "PPS film",
            Technology::FilmPen => "PEN film",
            Technology::Film => "film",
            Technology::Mica => "mica",
            Technology::Glass => "glass",
            Technology::Silicon => "silicon",
            Technology::Supercap => "supercapacitor",
            Technology::ThickFilm => "thick film",
            Technology::ThinFilm => "thin film",
            Technology::MetalFilm => "metal film",
            Technology::MetalFoil => "metal foil",
            Technology::MetalOxide => "metal oxide",
            Technology::CarbonFilm => "carbon film",
            Technology::CarbonComposition => "carbon composition",
            Technology::Wirewound => "wirewound",
            Technology::MetalStrip => "metal strip",
        }
    }

    /// Whether it is made only with a positive terminal
    pub fn is_polarized(self) -> bool {
        matches!(
            self,
            Technology::TaMno2
                | Technology::TaPolymer
                | Technology::Tantalum
                | Technology::NbOxide
                | Technology::AlWet
                | Technology::AlPolymer
                | Technology::AlHybrid
                | Technology::Supercap
        )
    }

    /// Whether it is a tantalum capacitor of any kind
    pub fn is_tantalum(self) -> bool {
        matches!(
            self,
            Technology::TaMno2 | Technology::TaPolymer | Technology::Tantalum
        )
    }

    /// Whether it is a film capacitor of any kind
    pub fn is_film_capacitor(self) -> bool {
        matches!(
            self,
            Technology::Film
                | Technology::FilmPp
                | Technology::FilmPet
                | Technology::FilmPps
                | Technology::FilmPen
        )
    }

    /// The technology of a capacitor a description or a distributor's word names (`CAP CER`, `TANT POLY`,
    /// `Aluminum Electrolytic Capacitors`); `None` for a text that names none, or a polymer one of unstated metal
    pub fn read_capacitor(text: &str) -> Option<Technology> {
        if let Some(t) = named(text, Technology::is_capacitor) {
            return Some(t);
        }
        let t = Words::new(text);
        let polymer = t.any(&["polymer", "poly", "os con", "ko cap", "sp cap"]);
        let aluminium = t.any(&["aluminium", "aluminum", "alum", "electrolytic"]);
        Some(if t.any(&["tantalum", "tant"]) && !t.any(&["niobium"]) {
            if polymer {
                Technology::TaPolymer
            } else if t.any(&["mno2", "manganese dioxide"]) {
                Technology::TaMno2
            } else {
                Technology::Tantalum
            }
        } else if t.any(&["niobium"]) {
            Technology::NbOxide
        } else if t.any(&[
            "supercap",
            "supercapacitor",
            "ultracapacitor",
            "edlc",
            "double layer",
        ]) {
            Technology::Supercap
        } else if aluminium && t.any(&["hybrid"]) {
            Technology::AlHybrid
        } else if aluminium && polymer {
            Technology::AlPolymer
        } else if aluminium {
            Technology::AlWet
        } else if t.any(&["polypropylene", "film pp", "pp film", "mkp"]) {
            Technology::FilmPp
        } else if t.any(&["polyester", "film pet", "pet film", "mkt"]) {
            Technology::FilmPet
        } else if t.any(&["polyphenylene", "film pps", "pps film"]) {
            Technology::FilmPps
        } else if t.any(&["polyethylene naphthalate", "film pen", "pen film"]) {
            Technology::FilmPen
        } else if t.any(&["film"]) {
            Technology::Film
        } else if t.any(&["mica"]) {
            Technology::Mica
        } else if t.any(&["ceramic disc", "disc ceramic", "ceramic disk"]) {
            Technology::CeramicDisc
        } else if t.any(&["mlcc", "ceramic", "cer"]) {
            Technology::Mlcc
        } else if t.any(&["silicon capacitor", "silicon cap"]) {
            Technology::Silicon
        } else {
            return None;
        })
    }

    /// The technology of a resistor a description or a distributor's word names (`Thin Film`, `RES THICK FILM`)
    pub fn read_resistor(text: &str) -> Option<Technology> {
        if let Some(t) = named(text, |t| !t.is_capacitor()) {
            return Some(t);
        }
        let t = Words::new(text);
        Some(if t.any(&["thick film"]) {
            Technology::ThickFilm
        } else if t.any(&["thin film"]) {
            Technology::ThinFilm
        } else if t.any(&["metal foil", "bulk metal", "foil"]) {
            Technology::MetalFoil
        } else if t.any(&["metal strip", "metal plate", "metal element"]) {
            Technology::MetalStrip
        } else if t.any(&["metal oxide"]) {
            Technology::MetalOxide
        } else if t.any(&["metal film"]) {
            Technology::MetalFilm
        } else if t.any(&["carbon film"]) {
            Technology::CarbonFilm
        } else if t.any(&["carbon composition", "carbon comp"]) {
            Technology::CarbonComposition
        } else if t.any(&["wirewound", "wire wound"]) {
            Technology::Wirewound
        } else {
            return None;
        })
    }

    /// Whether it is a capacitor's technology, not a resistor's
    pub fn is_capacitor(self) -> bool {
        self as usize <= Technology::Supercap as usize
    }
}

/// The technology whose own name the text is (`thick_film`)
fn named(text: &str, fits: impl Fn(Technology) -> bool) -> Option<Technology> {
    Technology::from_name(&text.trim().to_ascii_lowercase()).filter(|t| fits(*t))
}

impl fmt::Display for Technology {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A text as lower-case words with one space around each
struct Words(String);

impl Words {
    fn new(text: &str) -> Words {
        let mut out = String::from(" ");
        for word in text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            out.push_str(&word.to_lowercase());
            out.push(' ');
        }
        Words(out)
    }

    /// Whether one of the phrases stands in the text as whole words
    fn any(&self, phrases: &[&str]) -> bool {
        phrases.iter().any(|p| self.0.contains(&format!(" {p} ")))
    }
}

/// A dielectric code in its usual spelling: upper case, `NP0`, `NPO` and `COG` as `C0G`
pub fn dielectric_code(text: &str) -> String {
    let code = text.trim().to_ascii_uppercase();
    match code.as_str() {
        "NP0" | "NPO" | "COG" => "C0G".to_owned(),
        _ => code,
    }
}

/// Whether a digit names the highest temperature of a class 2 or 3 code
fn is_heat(digit: u8) -> bool {
    matches!(digit, b'2' | b'4'..=b'9')
}

/// How stable a ceramic is, by its dielectric code
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DielectricClass {
    /// Linear in temperature, no DC bias effect, no ageing, not piezoelectric (`C0G`, `U2J`)
    Class1,
    /// Ferroelectric: loses capacitance with DC bias, temperature and age, and is piezoelectric (`X7R`, `X5R`)
    Class2,
    /// High permittivity: loses more than half its capacitance over temperature (`Y5V`, `Z5U`)
    Class3,
}

impl DielectricClass {
    /// The class of an EIA code; `None` for a text that is no such code
    pub fn of(code: &str) -> Option<DielectricClass> {
        let code = dielectric_code(code);
        let [a, b, c] = *code.as_bytes() else {
            return None;
        };
        if !b.is_ascii_digit() {
            return None;
        }
        match (a, c) {
            // `X8G` and `X8M` are class 1 coefficients over the X8 temperatures
            (b'X', b'G' | b'M') => Some(DielectricClass::Class1),
            (b'X' | b'Y' | b'Z', b'U' | b'V') if is_heat(b) => Some(DielectricClass::Class3),
            (b'X' | b'Y' | b'Z', b'A'..=b'F' | b'L' | b'P' | b'R'..=b'T') if is_heat(b) => {
                Some(DielectricClass::Class2)
            }
            (
                b'A' | b'B' | b'C' | b'L' | b'M' | b'P' | b'R' | b'S' | b'T' | b'U' | b'V',
                b'G' | b'H' | b'J' | b'K' | b'L' | b'M' | b'N',
            ) => Some(DielectricClass::Class1),
            _ => None,
        }
    }

    /// Whether the ceramic is ferroelectric: bias, ageing, microphonics and distortion are its effects
    pub fn is_ferroelectric(self) -> bool {
        self != DielectricClass::Class1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_are_in_declaration_order() {
        for (i, s) in SPECS.iter().enumerate() {
            assert_eq!(s.param as usize, i, "{}", s.name);
            assert_eq!(PassiveParam::from_name(s.name), Some(s.param));
        }
        assert_eq!(SPECS.len(), PassiveParam::ColdRatio40 as usize + 1);
        assert_eq!(Technology::ALL.len(), Technology::WORDS.len());
        for (i, t) in Technology::ALL.iter().enumerate() {
            assert_eq!(*t as usize, i);
            assert_eq!(Technology::from_name(t.name()), Some(*t));
        }
        assert_eq!(Technology::ALL.len(), Technology::MetalStrip as usize + 1);
    }

    #[test]
    fn values_are_checked() {
        let word = |w: &str| PassiveValue::Word(w.to_owned());
        assert_eq!(
            PassiveParam::Dielectric.check(word(" np0")),
            Ok(word("C0G"))
        );
        assert!(PassiveParam::Technology.check(word("clay")).is_err());
        assert!(PassiveParam::Power.check(word("1W")).is_err());
        assert!(
            PassiveParam::Power
                .check(PassiveValue::Number(-1.0))
                .is_err()
        );
        assert!(
            PassiveParam::AecQ200
                .check(PassiveValue::Flag(false))
                .is_ok()
        );
    }

    #[test]
    fn values_agree() {
        assert!(PassiveValue::Number(1e-7).agrees(&PassiveValue::Number(1.000_000_01e-7)));
        assert!(!PassiveValue::Number(25.0).agrees(&PassiveValue::Number(50.0)));
        assert!(PassiveValue::Word("x7r".into()).agrees(&PassiveValue::Word("X7R".into())));
        assert!(!PassiveValue::Flag(true).agrees(&PassiveValue::Number(1.0)));
    }

    #[test]
    fn bands() {
        assert_eq!(Band::symmetric(5.0, "%").percent(None), Some(5.0));
        assert_eq!(Band::symmetric(1e-12, "F").percent(None), None);
        assert_eq!(Band::symmetric(1.0, "F").percent(Some(4.0)), Some(25.0));
        assert_eq!(Band::symmetric(25.0, "ppm/K").percent(Some(1.0)), None);
        let wide = Band {
            minus: 20.0,
            plus: 80.0,
            unit: "%".into(),
        };
        assert_eq!(wide.to_string(), "+80/-20 %");
        assert_eq!(wide.percent(None), Some(80.0));
    }

    #[test]
    fn capacitor_words() {
        for (text, want) in [
            ("CAP CER 0.1UF 50V X7R 0402", Some(Technology::Mlcc)),
            ("CAP TANT POLY 100UF 10V", Some(Technology::TaPolymer)),
            ("Tantalum Capacitors - Molded", Some(Technology::Tantalum)),
            ("CAP ALUM ELEC 100UF", Some(Technology::AlWet)),
            ("CAP ALUM HYB hybrid", Some(Technology::AlHybrid)),
            ("Aluminum - Polymer Capacitors", Some(Technology::AlPolymer)),
            ("CAP FILM PP 0.1UF", Some(Technology::FilmPp)),
            ("ta_mno2", Some(Technology::TaMno2)),
            ("Unpolarized capacitor", None),
            ("Polarized capacitor", None),
            ("polymer", None),
        ] {
            assert_eq!(Technology::read_capacitor(text), want, "{text}");
        }
    }

    #[test]
    fn resistor_words() {
        for (text, want) in [
            ("thick_film", Some(Technology::ThickFilm)),
            ("RES THIN FILM 10K", Some(Technology::ThinFilm)),
            ("Current sense, Metal Strip", Some(Technology::MetalStrip)),
            ("Wire Wound", Some(Technology::Wirewound)),
            ("Resistor", None),
        ] {
            assert_eq!(Technology::read_resistor(text), want, "{text}");
        }
    }

    #[test]
    fn dielectric_classes() {
        use DielectricClass::{Class1, Class2, Class3};
        for (code, want) in [
            ("C0G", Some(Class1)),
            ("NP0", Some(Class1)),
            ("U2J", Some(Class1)),
            ("X8G", Some(Class1)),
            ("x7r", Some(Class2)),
            ("X6S", Some(Class2)),
            ("X7T", Some(Class2)),
            ("X8L", Some(Class2)),
            ("Y5V", Some(Class3)),
            ("Z5U", Some(Class3)),
            ("X7", None),
            ("FILM", None),
        ] {
            assert_eq!(DielectricClass::of(code), want, "{code}");
        }
    }
}
