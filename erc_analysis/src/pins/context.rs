//! What a part's class and the names of all its pins say about one of them: `SS` is a chip select beside `SCK`
//! and a soft start beside `SW`, `S1` a channel beside `D1` and a select input alone.

use super::pin_text::{PinText, alternates, plain, stem};
use crate::feed::is_output_name;
use crate::names::gpio;
use erc_model::EcadPinType;
use erc_model::class::PartClass;
use std::collections::BTreeSet;

/// The kinds of part whose pin names mean different things
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Transistor,
    Diode,
    Crystal,
    Oscillator,
    /// A regulator, load switch or charger
    Converter,
    Memory,
    /// An MCU, SoC or FPGA
    Programmable,
    AnalogSwitch,
    /// A logic gate, buffer or translator
    Logic,
    /// An op-amp, comparator or current-sense amplifier
    Amplifier,
    /// A digital isolator or optocoupler
    Isolator,
    Transceiver,
    /// Its names tell what the mated part does
    Connector,
    /// An IC of no better known class
    Generic,
    /// A part whose pin names say nothing here
    Other,
}

/// SPI signals: a part with one of them has a chip select, not a soft start or a current sense
const SPI: &[&str] = &[
    "SCK", "SCLK", "MOSI", "MISO", "SDI", "SDO", "COPI", "CIPO", "SIMO", "SOMI",
];

/// A part as its pins' names are read
#[derive(Clone, Debug)]
pub struct Context {
    pub class: PartClass,
    pub family: Family,
    /// Every name of the part, one per `/`-separated function, upper case, without marks and separators
    pub names: BTreeSet<String>,
    /// The names without their trailing digits
    pub stems: BTreeSet<String>,
    /// Every name as written, upper case
    pub written: BTreeSet<String>,
    pub spi: bool,
    pub i2c: bool,
    /// Some pin is a tri-state output
    pub tristate: bool,
}

impl Context {
    /// The context of a part by its class, symbol name (without the library) and pins
    pub fn of(class: PartClass, symbol: &str, pins: &[PinText]) -> Context {
        let written: BTreeSet<String> = pins
            .iter()
            .flat_map(|p| alternates(p.name))
            .map(|a| a.to_uppercase())
            .collect();
        let names: BTreeSet<String> = written.iter().map(|a| plain(a)).collect();
        let stems: BTreeSet<String> = names.iter().map(|n| stem(n).to_owned()).collect();
        let has = |t: EcadPinType| pins.iter().any(|p| p.etype == Some(t));
        let mut context = Context {
            class,
            family: family_of(class),
            spi: SPI.iter().any(|s| stems.contains(*s)),
            i2c: stems.contains("SDA"),
            tristate: has(EcadPinType::TriState),
            names,
            stems,
            written,
        };
        let power = has(EcadPinType::PowerIn) || has(EcadPinType::PowerOut);
        context.family = context.inferred(symbol, power);
        context
    }

    pub fn has_stem(&self, any_of: &[&str]) -> bool {
        any_of.iter().any(|s| self.stems.contains(*s))
    }

    pub fn has_name(&self, any_of: &[&str]) -> bool {
        any_of.iter().any(|s| self.names.contains(*s))
    }

    /// The two halves of a pair `X_P`, `X_N` are both on the part, so `_N` marks no active-low signal
    pub fn is_pair(&self, name: &str) -> bool {
        let name = name.to_uppercase();
        [("_P", "_N"), ("_N", "_P")].iter().any(|(own, other)| {
            name.strip_suffix(own)
                .is_some_and(|x| self.written.contains(&format!("{x}{other}")))
        })
    }

    /// The family by the pins where the class does not tell: many symbols of converters, muxes and sense
    /// amplifiers have no description their class could be read from, and a load switch is easily taken for a
    /// mechanical one
    fn inferred(&self, symbol: &str, power: bool) -> Family {
        let unknown = matches!(
            self.class,
            PartClass::Ic | PartClass::Unknown | PartClass::Regulator { .. }
        );
        if unknown && is_logic_symbol(symbol) {
            return Family::Logic;
        }
        let vague = matches!(
            self.class,
            PartClass::Switch { .. }
                | PartClass::Battery
                | PartClass::Relay
                | PartClass::SolidStateRelay
                | PartClass::Motor
        );
        if self.family != Family::Generic && !vague {
            return self.family;
        }
        let input = self.has_stem(&["VIN", "IN", "PVIN", "VBUS"]);
        let converts = self.has_stem(&["SW", "LX", "BST", "CBOOT", "FB", "VFB"])
            || self.has_name(&["VINT"])
            || self.names.iter().any(|n| is_power_output_name(n));
        let mux = self.has_stem(&["COM"]) && self.has_stem(&["NO"])
            || self.names.contains("S1")
                && self.names.contains("D1")
                && self.has_stem(&["IN", "SEL"]);
        if power && input && converts && !self.spi {
            Family::Converter
        } else if mux {
            Family::AnalogSwitch
        } else if power && self.names.contains("+") && self.names.contains("-") {
            Family::Amplifier
        } else {
            self.family
        }
    }
}

/// `OUT`, `VOUT2`, `+VO`
pub fn is_power_output_name(name: &str) -> bool {
    is_output_name(name.trim_start_matches('+'))
}

fn family_of(class: PartClass) -> Family {
    match class {
        PartClass::Mosfet { .. } | PartClass::Bjt { .. } | PartClass::Transistor => {
            Family::Transistor
        }
        PartClass::Diode { .. } => Family::Diode,
        PartClass::Crystal => Family::Crystal,
        PartClass::Oscillator => Family::Oscillator,
        PartClass::Regulator { .. } | PartClass::LoadSwitch => Family::Converter,
        PartClass::Memory { .. } => Family::Memory,
        PartClass::Mcu | PartClass::Soc | PartClass::Fpga => Family::Programmable,
        PartClass::AnalogSwitch => Family::AnalogSwitch,
        PartClass::Translator { .. } | PartClass::Logic { .. } => Family::Logic,
        PartClass::Opamp | PartClass::Comparator => Family::Amplifier,
        PartClass::Isolator => Family::Isolator,
        PartClass::Transceiver { .. } => Family::Transceiver,
        PartClass::Connector { .. } | PartClass::Mated => Family::Connector,
        PartClass::Ic | PartClass::Unknown => Family::Generic,
        _ => Family::Other,
    }
}

/// `74LVC1G17`, `SN74AC595`: a logic family's name in the symbol's
fn is_logic_symbol(symbol: &str) -> bool {
    let symbol = symbol.to_uppercase();
    symbol.match_indices("74").any(|(at, _)| {
        let rest = &symbol[at + 2..];
        let digits = rest.trim_start_matches(|c: char| c.is_ascii_uppercase());
        (2..=4).contains(&(rest.len() - digits.len()))
            && digits.starts_with(|c: char| c.is_ascii_digit())
    })
}

/// Whether a name is a port of an MCU or an I/O expander (`PA5`, `GPIO17`, `IO3`)
pub fn is_gpio(name: &str) -> bool {
    gpio(name).is_some()
}
