//! What a pin's name says the pin is for, read with the class of its part and the names of its other pins
//! ([`Context`]). A name with several functions has the one that decides how the pin must be treated
//! (`~{WP}/IO2` is a write protect, `EN/UVLO` an enable, `RXD0/MODE0` a strap), or none.

use super::PinUse;
use super::context::{Context, Family, is_power_output_name};
use super::family::family_use;
use super::pin_text::{Function, PinText, alternates, stem};
use super::words::{input_use, word_use};
use crate::analog::sense_pin;
use crate::names::{Signal, interface_signals};
use crate::power::{GroundKind, NameRole, RailKind, read_name};
use erc_model::EcadPinType;
use erc_model::class::{PartClass, RegulatorKind};

/// What a pin is for and how sure that is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub what: PinUse,
    /// The name leaves the polarity open and the usual one is taken (`CS` without an active-low mark)
    pub assumed: bool,
    /// Read from the electrical type, the name saying nothing
    pub by_type: bool,
}

impl Reading {
    pub fn sure(what: PinUse) -> Reading {
        Reading {
            what,
            assumed: false,
            by_type: false,
        }
    }

    pub fn assumed(what: PinUse) -> Reading {
        Reading {
            assumed: true,
            ..Reading::sure(what)
        }
    }
}

/// What a rule says of one function of a name
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Use(Reading),
    /// The name means nothing on this part
    Nothing,
    /// The name means nothing here, and the electrical type misleads (the common pin of an isolated supply)
    NoUse,
}

impl From<PinUse> for Said {
    fn from(what: PinUse) -> Said {
        Said::Use(Reading::sure(what))
    }
}

/// The use of a pin by its name, else by its electrical type
pub fn read(pin: &PinText, context: &Context) -> Option<Reading> {
    let mut functions = alternates(pin.name);
    if functions.is_empty() {
        functions.push(String::new());
    }
    let shared = functions.len() > 1;
    let mut found = Vec::new();
    for raw in &functions {
        match function_use(&Function::new(raw, pin, shared, context), context) {
            Said::Use(reading) => found.push(reading),
            Said::Nothing => {}
            Said::NoUse => return None,
        }
    }
    if !found.is_empty() {
        return combined(&found, context);
    }
    by_type(pin.etype?, context).map(|what| Reading {
        by_type: true,
        ..Reading::sure(what)
    })
}

/// What a power pin whose name says nothing is
fn by_type(etype: EcadPinType, context: &Context) -> Option<PinUse> {
    let ic = !matches!(
        context.family,
        Family::Other | Family::Connector | Family::Transistor | Family::Diode | Family::Crystal
    );
    match etype {
        EcadPinType::NoConnect => Some(PinUse::NoConnect),
        EcadPinType::PowerIn if ic => Some(PinUse::Supply),
        // An amplifier's or memory's power output is a mistyped pin
        EcadPinType::PowerOut
            if ic
                && !matches!(
                    context.family,
                    Family::Amplifier | Family::Memory | Family::AnalogSwitch | Family::Oscillator
                ) =>
        {
            Some(PinUse::PowerOutput)
        }
        _ => None,
    }
}

const ENABLE: PinUse = PinUse::Enable { active_low: false };
const RESET: PinUse = PinUse::Reset { active_low: false };
const CHIP_SELECT: PinUse = PinUse::ChipSelect { active_low: false };
const WRITE_PROTECT: PinUse = PinUse::WriteProtect { active_low: false };
const HOLD: PinUse = PinUse::Hold { active_low: false };
const STANDBY: PinUse = PinUse::Standby { active_low: false };

/// Which function of a shared pin is its use: the first one, when every other function is among the second
const DECIDES: &[(PinUse, &[PinUse])] = &[
    (
        PinUse::Strap,
        &[
            PinUse::Data,
            PinUse::Interrupt,
            PinUse::ClockOut,
            PinUse::ClockIn,
            PinUse::Mode,
        ],
    ),
    // A BOOT0 shared with a port is read only when an option bit says so (RM0444 rev 5, nBOOT_SEL)
    (
        PinUse::Gpio,
        &[
            PinUse::Data,
            PinUse::Strap,
            PinUse::AnalogInput,
            PinUse::AnalogOutput,
            PinUse::ClockIn,
            PinUse::ClockOut,
            PinUse::CrystalIn,
            PinUse::CrystalOut,
            PinUse::Address,
            PinUse::Reference,
            PinUse::Interrupt,
            PinUse::Ground,
            PinUse::Supply,
            PinUse::Mode,
        ],
    ),
    (HOLD, &[RESET, PinUse::Data]),
    (WRITE_PROTECT, &[PinUse::Data]),
    (RESET, &[PinUse::Data, PinUse::Mode, PinUse::Interrupt]),
    (
        ENABLE,
        &[
            PinUse::Setting,
            PinUse::Mode,
            PinUse::SoftStart,
            PinUse::ClockIn,
            STANDBY,
        ],
    ),
    (
        PinUse::Feedback,
        &[PinUse::PowerOutput, PinUse::Sense, PinUse::Supply],
    ),
    (PinUse::SoftStart, &[PinUse::Setting, PinUse::Mode]),
    (PinUse::Setting, &[PinUse::Mode, PinUse::ClockIn]),
    (PinUse::CrystalIn, &[PinUse::ClockIn]),
    (PinUse::CrystalOut, &[PinUse::ClockOut]),
    (PinUse::ExposedPad, &[PinUse::Ground, PinUse::NoConnect]),
    (PinUse::Thermistor, &[PinUse::AnalogInput]),
    (CHIP_SELECT, &[PinUse::Data]),
    (PinUse::Mode, &[PinUse::Data, PinUse::ClockIn]),
    (PinUse::Sense, &[PinUse::AnalogInput]),
];

/// The use of a pin with several functions
fn combined(found: &[Reading], context: &Context) -> Option<Reading> {
    let first = *found.first()?;
    if found.iter().all(|r| r.what == first.what) {
        return Some(first);
    }
    let same = |a: PinUse, b: PinUse| std::mem::discriminant(&a) == std::mem::discriminant(&b);
    let decides = |top: PinUse, others: &[PinUse]| -> Option<Reading> {
        let mut tops = found.iter().filter(|r| same(r.what, top));
        let reading = *tops.next()?;
        // `RST/~{RST}`: two polarities of one function
        if tops.any(|r| r.what != reading.what) {
            return None;
        }
        found
            .iter()
            .all(|r| same(r.what, top) || others.iter().any(|o| same(r.what, *o)))
            .then_some(reading)
    };
    if context.family == Family::Programmable
        && let Some(reset) = decides(RESET, &[PinUse::Gpio, PinUse::Data])
    {
        return Some(reset);
    }
    DECIDES
        .iter()
        .find_map(|(top, others)| decides(*top, others))
}

/// What one function of a name is
fn function_use(f: &Function, context: &Context) -> Said {
    if is_exposed_pad(f, context) {
        return PinUse::ExposedPad.into();
    }
    if context.family == Family::Connector {
        return connector_use(f);
    }
    if f.etype == Some(EcadPinType::NoConnect)
        || matches!(f.stem(), "NC" | "DNC") && context.family != Family::AnalogSwitch
    {
        return PinUse::NoConnect.into();
    }
    if let Some(said) = family_use(f, context) {
        return said;
    }
    let bus_part = matches!(
        context.family,
        Family::Generic | Family::Programmable | Family::Transceiver
    );
    // `RXD0/MODE0`: read at reset, a data line after it
    let mode_strap = f.shared
        && f.etype == Some(EcadPinType::Bidirectional)
        && f.whole.len() == 5
        && f.stem() == "MODE";
    if mode_strap {
        return PinUse::Strap.into();
    }
    if matches!(f.whole.as_str(), "IO" | "GPIO") && bus_part {
        return PinUse::Gpio.into();
    }
    if f.pair && !f.is_untyped() && !f.is_power() && bus_part {
        return PinUse::Data.into();
    }
    let role = read_name(f.raw, false).role;
    if is_ground(f, role) {
        return PinUse::Ground.into();
    }
    if matches!(f.whole.as_str(), "COM" | "COMMON") && f.is_power() {
        return Said::NoUse;
    }
    if matches!(f.whole.as_str(), "TXEN" | "RXEN") {
        return PinUse::Data.into();
    }
    match word_use(f, context) {
        Some(Said::Use(reading)) => fits_type(reading, f, context),
        Some(said) => said,
        None => rail_use(f, role)
            .or_else(|| signal_use(f, context))
            .map_or(Said::Nothing, Said::from),
    }
}

fn is_exposed_pad(f: &Function, context: &Context) -> bool {
    let word =
        |w: Option<&String>, any_of: &[&str]| w.is_some_and(|w| any_of.contains(&w.as_str()));
    !matches!(context.family, Family::Transistor | Family::Connector)
        && !f.is(&[
            EcadPinType::Input,
            EcadPinType::Output,
            EcadPinType::Bidirectional,
        ])
        && (word(
            f.words.first(),
            &["EP", "EPAD", "EXP", "DAP", "THERMALPAD", "POWERPAD"],
        ) || word(f.words.last(), &["EP", "EPAD"])
            || matches!(f.whole.as_str(), "PAD" | "TAB" | "GNDPAD" | "THERMAL"))
}

/// A connector's own pins: the signal names on it belong to what it mates with
fn connector_use(f: &Function) -> Said {
    match read_name(f.raw, false).role {
        NameRole::Ground(k) if is_return(k) => PinUse::Ground.into(),
        NameRole::Rail(RailKind::Supply | RailKind::Analog)
            if f.etype == Some(EcadPinType::PowerIn) =>
        {
            PinUse::Supply.into()
        }
        _ if f.whole == "NC" => PinUse::NoConnect.into(),
        _ => Said::Nothing,
    }
}

/// A ground a part returns its current to, not a shell or earth contact
fn is_return(kind: GroundKind) -> bool {
    !matches!(kind, GroundKind::Chassis | GroundKind::Earth)
}

fn is_ground(f: &Function, role: NameRole) -> bool {
    let letters = |s: &str, max: usize| s.len() <= max && s.chars().all(|c| c.is_ascii_uppercase());
    // `PGND1`, `GNDIO`, `PVSS`: more than the net name grammar takes
    let word = |w: &str| {
        let w = stem(w);
        w == "RTN"
            || w.split_once("GND")
                .is_some_and(|(before, after)| letters(before, 4) && letters(after, 3))
            || w.split_once("VSS").is_some_and(|(before, after)| {
                !before.is_empty() && letters(before, 1) && letters(after, 9)
            })
    };
    match role {
        NameRole::Ground(kind) if is_return(kind) => true,
        NameRole::Signal => false,
        _ => f.words.iter().any(|w| word(w)),
    }
}

/// A use the electrical type speaks against is none: an enable that is an output controls another part
fn fits_type(reading: Reading, f: &Function, context: &Context) -> Said {
    let input = f.etype == Some(EcadPinType::Input);
    match reading.what {
        PinUse::PowerGood | PinUse::Interrupt if input => Said::Nothing,
        PinUse::ChipSelect { .. }
            if f.etype == Some(EcadPinType::Output)
                && matches!(
                    context.family,
                    Family::Programmable | Family::Generic | Family::Transceiver
                ) =>
        {
            PinUse::Data.into()
        }
        what if input_use(what) && f.is_output() => Said::Nothing,
        _ => Said::Use(reading),
    }
}

/// Names of rails a part takes, against a bare voltage
const POWER_WORDS: &[&str] = &[
    "VDD", "VCC", "VIN", "VBUS", "BAT", "VSYS", "VIO", "VPP", "VMOT", "VPWR", "VSUP", "VEE", "V+",
    "V-", "VNEG", "VPOS", "PWR", "POWER",
];

/// A pin named as a rail (`VDD`, `V+`, `VBUS`, `VREF`)
fn rail_use(f: &Function, role: NameRole) -> Option<PinUse> {
    let NameRole::Rail(kind) = role else {
        return None;
    };
    if kind == RailKind::Reference {
        return Some(PinUse::Reference);
    }
    // `+3V3` on a module: taken or given, the name does not tell
    let named = POWER_WORDS.iter().any(|w| f.whole.contains(w));
    let taken = f.etype == Some(EcadPinType::PowerIn) || f.is_untyped() && named;
    if taken {
        return Some(PinUse::Supply);
    }
    if f.etype != Some(EcadPinType::Input) {
        return None;
    }
    if kind == RailKind::Usb {
        return Some(PinUse::Sense);
    }
    // A supply pin typed as an input
    let supply = matches!(f.whole.as_str(), "V+" | "V-")
        || [
            "VDD", "VCC", "AVDD", "AVCC", "DVDD", "DVCC", "PVDD", "PVCC", "IOVDD",
        ]
        .iter()
        .any(|w| f.whole.starts_with(w));
    supply.then_some(PinUse::Supply)
}

/// Words of digital lines beyond the interface signals: JTAG and SWD, Ethernet MII, USB, SMBus
const DATA_WORDS: &[&str] = &[
    "TCK", "TMS", "TDI", "TDO", "SWDIO", "SWCLK", "SWO", "MDIO", "MDC", "TXD", "RXD", "RTS", "CTS",
    "TX", "RX", "TXEN", "TXER", "RXER", "RXDV", "CRS", "COL", "SMBDATA", "SMBCLK", "TXP", "TXN",
    "RXP", "RXN", "USBDP", "USBDM",
];

/// Signal words of a serial memory interface's lines
const SERIAL_WORDS: &[&str] = &[
    "SCK", "SCLK", "CLK", "CMD", "D", "DI", "DO", "DAT", "DATA", "IO", "SD", "SI", "SO", "CS",
    "SS", "CE", "DQS",
];

/// Analog, data and clock pins
fn signal_use(f: &Function, context: &Context) -> Option<PinUse> {
    if f.is_power() {
        return None;
    }
    analog_use(f, context)
        .or_else(|| is_data(f, context).then_some(PinUse::Data))
        .or_else(|| match f.etype? {
            EcadPinType::Input if f.stem().ends_with("CLK") => Some(PinUse::ClockIn),
            EcadPinType::Output if f.stem().ends_with("CLK") => Some(PinUse::ClockOut),
            _ => None,
        })
}

fn analog_use(f: &Function, context: &Context) -> Option<PinUse> {
    let whole = f.whole.as_str();
    // `AIN0`, `AIN0P`, `ADC1`: the number between the word and the half
    let half = whole.trim_end_matches(['P', 'N', '+', '-']);
    let numbered = half != stem(half) && whole.len() - half.len() <= 1;
    let sensor = matches!(context.family, Family::Generic | Family::Amplifier);
    let input = f.etype == Some(EcadPinType::Input);
    if sensor && sense_pin(f.raw, f.etype).is_some() {
        return Some(PinUse::Sense);
    }
    // `ADC_IN1`, `ADC1_IN3`, `ADC_CH2`
    let of_adc = matches!(f.words.as_slice(), [adc, input, ..]
        if stem(adc) == "ADC" && matches!(stem(input), "IN" | "AIN" | "VIN" | "CH"));
    let channel = of_adc
        || numbered && matches!(stem(half), "AIN" | "ADC" | "AN")
        || sensor
            && input
            && (numbered && matches!(stem(half), "VIN" | "AI")
                || matches!(whole, "AIN" | "AINP" | "AINN"));
    if channel && f.etype != Some(EcadPinType::Output) {
        return Some(PinUse::AnalogInput);
    }
    let converter = matches!(f.stem(), "DAC" | "AOUT")
        || whole
            .strip_prefix("VOUT")
            .is_some_and(|c| c.len() == 1 && ("A"..="H").contains(&c));
    let gives = f.is(&[EcadPinType::Output, EcadPinType::Passive]);
    (converter && gives && context.family != Family::Converter).then_some(PinUse::AnalogOutput)
}

fn is_data(f: &Function, context: &Context) -> bool {
    let whole = f.whole.as_str();
    let bidirectional = f.etype == Some(EcadPinType::Bidirectional);
    let numbered = f.stem() != whole;
    if matches!(whole, "DATA" | "EEDATA") || bidirectional && numbered && whole.contains("BUS") {
        return true;
    }
    // Driver arrays: `I1`..`I7`, `O1`..`O7`
    if context.family == Family::Generic
        && numbered
        && (f.stem() == "I" && f.etype == Some(EcadPinType::Input)
            || f.stem() == "O" && f.is(&[EcadPinType::Output, EcadPinType::OpenCollector]))
    {
        return true;
    }
    let first = f.words.first().map(String::as_str);
    let last = f.words.last().map_or("", |w| stem(w));
    if f.words.len() > 1
        && matches!(
            first,
            Some("SPI" | "QSPI" | "OSPI" | "SDIO" | "SDMMC" | "SD")
        )
        && SERIAL_WORDS.contains(&last)
    {
        return true;
    }
    let signal = interface_signals([f.raw]).iter().any(|s| *s != Signal::Cs);
    let word = |w: &str| DATA_WORDS.contains(&w) || DATA_WORDS.contains(&stem(w));
    signal
        || f.words.iter().any(|w| word(w))
        || word(whole)
        || !f.is_untyped() && numbered && matches!(f.stem(), "DATA" | "D" | "DQ" | "SD")
        || is_usb(f, context)
}

/// `USB_UP_P`, `USBDM_DN1` and a bare `DP` beside `DM`
fn is_usb(f: &Function, context: &Context) -> bool {
    let half = matches!(
        f.words.last().map(String::as_str),
        Some("DP" | "DM" | "P" | "N")
    );
    half && f.raw.to_uppercase().contains("USB")
        || matches!(f.whole.as_str(), "DP" | "DM")
            && context.names.contains("DP")
            && context.names.contains("DM")
            && !f.is_untyped()
}

/// Whether the pin is a regulator's output by name, and what it is on a converter with a switching node
pub(super) fn converter_output(f: &Function, context: &Context) -> Option<Said> {
    if !is_power_output_name(&f.whole) {
        return None;
    }
    let external = context.has_stem(&["SW", "LX", "PH", "PHASE"]);
    let boosts = matches!(
        context.class,
        PartClass::Regulator {
            kind: Some(RegulatorKind::Boost | RegulatorKind::BuckBoost)
        }
    );
    // Behind an external inductor the output pin of a buck only watches the voltage
    Some(
        if f.etype == Some(EcadPinType::PowerOut) || !external || boosts {
            PinUse::PowerOutput.into()
        } else if f.etype == Some(EcadPinType::Input) {
            PinUse::Sense.into()
        } else {
            Said::Nothing
        },
    )
}
