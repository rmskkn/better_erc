//! Pin names whose meaning the kind of part decides: `G` on a MOSFET, `S` on a mux, `OUT` on a regulator or an
//! op-amp.

use super::PinUse;
use super::context::{Context, Family, is_gpio};
use super::grammar::{Said, converter_output};
use super::pin_text::{Function, stem};
use super::words::known;
use crate::analog::{AmpPin, amp_pin};
use crate::power::{NameRole, RailKind, ground_pin_word, is_bootstrap_pin, read_name};
use erc_model::EcadPinType;
use erc_model::class::PartClass;

/// What the name is on this kind of part; `None` where the common words decide
pub fn family_use(f: &Function, context: &Context) -> Option<Said> {
    let or_nothing = |what: Option<PinUse>| Some(what.map_or(Said::Nothing, Said::from));
    match context.family {
        Family::Other => Some(Said::Nothing),
        Family::Transistor => or_nothing(transistor_use(f, context)),
        Family::Diode => or_nothing(diode_use(f, context)),
        Family::Crystal => or_nothing(
            known(&f.whole, f.low).or_else(|| ground_pin_word(f.raw).map(|_| PinUse::Ground)),
        ),
        Family::Oscillator => matches!(f.stem(), "OUT" | "CLK" | "CLKOUT" | "OUTPUT" | "Q")
            .then_some(PinUse::ClockOut.into()),
        Family::Isolator => isolator_use(f).map(Said::from),
        Family::Amplifier => amplifier_use(f, context).map(Said::from),
        Family::AnalogSwitch => switch_use(f, context).map(Said::from),
        Family::Logic => logic_use(f, context),
        Family::Memory => matches!(
            f.stem(),
            "D" | "DI"
                | "DO"
                | "IO"
                | "SI"
                | "SO"
                | "DQ"
                | "CLK"
                | "SCK"
                | "SCLK"
                | "CK"
                | "DQS"
                | "CMD"
                | "DAT"
                | "WE"
                | "CAS"
                | "RAS"
                | "CKE"
                | "DM"
                | "BA"
        )
        .then_some(PinUse::Data.into()),
        Family::Transceiver => match f.whole.as_str() {
            "A" | "B" | "D" | "R" | "DI" | "RO" | "CANH" | "CANL" | "Y" | "Z" | "LIN" => {
                Some(PinUse::Data.into())
            }
            // Slope or silent mode of a CAN transceiver
            "S" | "RS" => Some(PinUse::Mode.into()),
            _ => None,
        },
        Family::Converter => converter_use(f, context),
        Family::Programmable => programmable_use(f, context).map(Said::from),
        Family::Generic => generic_use(f),
        Family::Connector => None,
    }
}

/// A name without its channel number before and after (`1G2` is `G`)
fn unnumbered(name: &str) -> &str {
    let name = name
        .strip_prefix(|c: char| c.is_ascii_digit())
        .unwrap_or(name);
    name.strip_suffix(|c: char| c.is_ascii_digit())
        .unwrap_or(name)
}

fn transistor_use(f: &Function, context: &Context) -> Option<PinUse> {
    let fet = !matches!(context.class, PartClass::Bjt { .. });
    let bipolar = !matches!(context.class, PartClass::Mosfet { .. });
    match unnumbered(&f.whole) {
        "G" | "GATE" if fet => Some(PinUse::Gate),
        "D" | "DRAIN" if fet => Some(PinUse::Drain),
        "S" | "SOURCE" if fet => Some(PinUse::Source),
        "B" | "BASE" if bipolar => Some(PinUse::Base),
        "C" | "COLLECTOR" if bipolar => Some(PinUse::Collector),
        "E" | "EMITTER" if bipolar => Some(PinUse::Emitter),
        _ => None,
    }
}

fn diode_use(f: &Function, context: &Context) -> Option<PinUse> {
    // A LED's colour stands before the letter (`RK`, `GA`)
    let letter = |name: &str, letter: &str| {
        let name = stem(name);
        name == letter
            || name
                .strip_prefix(['R', 'G', 'B', 'W', 'Y'])
                .is_some_and(|rest| rest == letter)
    };
    let name = f.whole.as_str();
    if name == "CATHODE" || letter(name, "K") {
        return Some(PinUse::Cathode);
    }
    if name == "ANODE" || letter(name, "A") {
        // `A1`, `A2` of a bidirectional diode are no anodes, and `A` of a bare pair says little
        return context
            .names
            .iter()
            .any(|n| n == "CATHODE" || letter(n, "K"))
            .then_some(PinUse::Anode);
    }
    if name == "REF" {
        return Some(PinUse::Feedback);
    }
    if ground_pin_word(f.raw).is_some() {
        return Some(PinUse::Ground);
    }
    (name.contains("VDD") && f.etype == Some(EcadPinType::PowerIn)).then_some(PinUse::Supply)
}

fn isolator_use(f: &Function) -> Option<PinUse> {
    match f.stem() {
        "A" | "ANODE" => return Some(PinUse::Anode),
        "K" | "CATHODE" => return Some(PinUse::Cathode),
        "C" => return Some(PinUse::Collector),
        "E" => return Some(PinUse::Emitter),
        "B" => return Some(PinUse::Base),
        _ => {}
    }
    // `INA`, `OUT3`, `VIB`
    let channel = f
        .whole
        .strip_suffix(|c: char| matches!(c, 'A'..='F' | '1'..='6'))?;
    matches!(channel, "IN" | "OUT" | "I" | "O" | "VI" | "VO").then_some(PinUse::Data)
}

fn amplifier_use(f: &Function, context: &Context) -> Option<PinUse> {
    let comparator = context.class == PartClass::Comparator;
    let opamp = context.class == PartClass::Opamp;
    match amp_pin(f.raw, f.etype) {
        Some((AmpPin::InP | AmpPin::InN, _)) if comparator || opamp => Some(PinUse::AnalogInput),
        Some((AmpPin::InP | AmpPin::InN, _)) => Some(PinUse::Sense),
        Some((AmpPin::Out, _)) if comparator => Some(PinUse::Data),
        Some((AmpPin::Out, _)) => Some(PinUse::AnalogOutput),
        None => matches!(f.whole.as_str(), "V-" | "VS-" | "-VS" | "VEE").then_some(PinUse::Supply),
    }
}

fn switch_use(f: &Function, context: &Context) -> Option<PinUse> {
    let name = f.whole.as_str();
    let rail = matches!(
        read_name(f.raw, false).role,
        NameRole::Ground(_) | NameRole::Rail(RailKind::Supply | RailKind::Analog)
    );
    if rail || f.etype == Some(EcadPinType::PowerIn) && name != "COM" {
        return None;
    }
    let input = f.etype == Some(EcadPinType::Input);
    match f.stem() {
        // `S1` beside `D1` is the source side of a channel, alone the select input
        "S" => {
            let channel = name != "S" && context.names.contains(&format!("D{}", &name[1..]));
            Some(if channel {
                PinUse::Channel
            } else {
                PinUse::Mode
            })
        }
        "IN" | "SEL" => Some(PinUse::Mode),
        "A" if input => Some(PinUse::Mode),
        "E" | "EN" | "OE" | "INH" => Some(PinUse::OutputEnable { active_low: f.low }),
        "NC" if !context.has_stem(&["NO", "COM"]) => Some(PinUse::NoConnect),
        _ => is_channel(name).then_some(PinUse::Channel),
    }
}

/// `COM1`, `NO2A`, `Y7`, `1D+`, `2B1`
fn is_channel(name: &str) -> bool {
    let terminal = name.strip_suffix(['A', 'B', 'C', 'D']).unwrap_or(name);
    if [name, terminal].iter().any(|n| {
        matches!(
            stem(n),
            "COM" | "NO" | "NC" | "I" | "Y" | "X" | "Z" | "D" | "IO"
        )
    }) {
        return true;
    }
    let half = name.strip_suffix(['+', '-']);
    match half {
        Some(line) => unnumbered(line) == "D",
        None => matches!(unnumbered(name), "D" | "A" | "B" | "S"),
    }
}

fn logic_use(f: &Function, context: &Context) -> Option<Said> {
    let name = f.whole.as_str();
    if name.is_empty() {
        // The unnamed pins of a gate; one input of a tri-state gate is its output enable
        let output = f.is(&[
            EcadPinType::Output,
            EcadPinType::TriState,
            EcadPinType::OpenCollector,
        ]);
        let input = f.etype == Some(EcadPinType::Input) && !context.tristate;
        return Some(if output || input {
            PinUse::Data.into()
        } else {
            Said::Nothing
        });
    }
    if matches!(f.stem(), "SRCLK" | "RCLK" | "CLK" | "CP" | "SHCP" | "STCP") {
        return Some(PinUse::ClockIn.into());
    }
    // `1A2`, `B4`, `QH`, `2Y`
    let gate = name
        .strip_prefix(|c: char| c.is_ascii_digit())
        .unwrap_or(name);
    let gate = gate
        .strip_suffix(['A', 'B', 'Y'])
        .filter(|g| !g.is_empty())
        .unwrap_or(gate);
    let gate = gate
        .strip_suffix(|c: char| c.is_ascii_digit())
        .unwrap_or(gate);
    let shifted = name
        .strip_prefix('Q')
        .is_some_and(|rest| rest.len() == 1 && ("A"..="H").contains(&rest));
    let line = matches!(gate, "A" | "B" | "D" | "I" | "Y" | "Q") || name == "SER" || shifted;
    (line && !f.is_power()).then_some(PinUse::Data.into())
}

fn converter_use(f: &Function, context: &Context) -> Option<Said> {
    if is_bootstrap_pin(f.raw) || f.whole == "BS" {
        return Some(PinUse::Bootstrap.into());
    }
    let name = f.whole.as_str();
    let phase = name.strip_suffix(['A', 'B', 'C', 'D']).unwrap_or(name);
    if matches!(f.stem(), "SW" | "LX" | "PH" | "PHASE") || matches!(phase, "SW" | "LX" | "PH") {
        return Some(PinUse::SwitchNode.into());
    }
    if let Some(said) = converter_output(f, context) {
        return Some(said);
    }
    let given = f.etype == Some(EcadPinType::PowerOut);
    match f.stem() {
        "IN" | "PVIN" | "AVIN" | "VIN" | "+VIN" if f.etype != Some(EcadPinType::Output) => {
            Some(PinUse::Supply.into())
        }
        // The return rails of an isolated module, and a pass-through sense of a charger's battery or bus
        "-VO" | "-VOUT" | "-VIN" => Some(Said::NoUse),
        "VBUS" | "BAT" if f.is(&[EcadPinType::Input, EcadPinType::Bidirectional]) => {
            Some(Said::Nothing)
        }
        // The internal bus of a power mux
        "VINT" if f.is_power() && context.names.contains("VBUS") => {
            Some(PinUse::PowerOutput.into())
        }
        "VCC" | "PVCC" | "VDD" | "DVDD" if given => Some(PinUse::InternalSupply.into()),
        "TC" | "CT" => Some(PinUse::Setting.into()),
        "TR" | "TRK" | "TRACK" => Some(PinUse::SoftStart.into()),
        "VC" => Some(PinUse::Compensation.into()),
        "OC" | "ERROR" | "ERR" if f.etype == Some(EcadPinType::OpenCollector) => {
            Some(PinUse::Interrupt.into())
        }
        _ => None,
    }
}

fn programmable_use(f: &Function, context: &Context) -> Option<PinUse> {
    if f.words
        .iter()
        .any(|w| matches!(w.as_str(), "LX" | "VLX" | "VLXSMPS"))
    {
        return Some(PinUse::SwitchNode);
    }
    if f.whole == "VCORE" && f.etype != Some(EcadPinType::PowerIn) {
        return Some(PinUse::InternalSupply);
    }
    let upper = f.raw.to_uppercase();
    // The direct analog pads of an STM32H7 (`PA0_C`)
    if upper
        .strip_suffix("_C")
        .is_some_and(|port| port.starts_with('P') && is_gpio(port))
    {
        return Some(PinUse::AnalogInput);
    }
    // `GPIO26_ADC0`, but not a port that is the reset too (`PF2_NRST`)
    let carries = f.words.first().is_some_and(|w| is_gpio(w))
        && !f
            .words
            .iter()
            .any(|w| matches!(known(w, true), Some(PinUse::Reset { .. })));
    let fabric = context.class == PartClass::Fpga && upper.starts_with("IO_");
    (fabric || carries || is_gpio(f.raw)).then_some(PinUse::Gpio)
}

fn generic_use(f: &Function) -> Option<Said> {
    // Flying capacitors of a charge pump
    let pump = matches!(f.stem(), "CP" | "CN")
        || f.whole
            .strip_prefix('C')
            .and_then(|rest| rest.strip_suffix(['P', 'N']))
            .is_some_and(|n| n.len() == 1 && stem(n).is_empty());
    if pump {
        return Some(Said::Nothing);
    }
    let given = f.etype == Some(EcadPinType::PowerOut);
    if given && matches!(f.stem(), "VCORE" | "DVDD" | "VDD") {
        return Some(PinUse::InternalSupply.into());
    }
    let port = f.stem() == "P" && f.whole != "P" && f.etype == Some(EcadPinType::Bidirectional);
    (port || is_gpio(f.raw)).then_some(PinUse::Gpio.into())
}
