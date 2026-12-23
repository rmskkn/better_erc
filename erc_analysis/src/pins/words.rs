//! The words of control, setting and supply pins, and what a word means on which kind of part.

use super::PinUse;
use super::context::{Context, Family};
use super::grammar::{Reading, Said};
use super::pin_text::{Function, stem};
use erc_model::EcadPinType;

/// Uses only an input can have
pub fn input_use(what: PinUse) -> bool {
    matches!(
        what,
        PinUse::Enable { .. }
            | PinUse::OutputEnable { .. }
            | PinUse::Reset { .. }
            | PinUse::ChipSelect { .. }
            | PinUse::WriteProtect { .. }
            | PinUse::Hold { .. }
            | PinUse::Standby { .. }
            | PinUse::Address
            | PinUse::Strap
            | PinUse::Mode
            | PinUse::Direction
    )
}

/// The use the words of a name state: the whole name, else its last word (`VDD_EN`), else its first
/// (`RESET_CORE`). `None` when no word is known.
pub fn word_use(f: &Function, context: &Context) -> Option<Said> {
    if let Some(reading) = one_word(&f.whole, f, context) {
        return Some(Said::Use(reading));
    }
    let [first, .., last] = f.words.as_slice() else {
        return None;
    };
    // A first word that names a part of the chip or a quantity says nothing of the pin (`REF_CLK`, `SENSE_OUT`)
    let head = one_word(first, f, context).filter(|r| {
        first != "DIS"
            && !matches!(
                r.what,
                PinUse::InternalSupply
                    | PinUse::Setting
                    | PinUse::Compensation
                    | PinUse::Bootstrap
                    | PinUse::CrystalIn
                    | PinUse::CrystalOut
                    | PinUse::Sense
                    | PinUse::Feedback
            )
            && (r.what != PinUse::Reference || first.starts_with("VREF"))
    });
    let tail = one_word(last, f, context).filter(|r| {
        last != "DIS"
            && r.what != PinUse::InternalSupply
            && (context.family == Family::Converter || !matches!(last.as_str(), "ADJ" | "FEEDBACK"))
    });
    match (head, tail) {
        // `EN_FAULT`, `RESET_PG`: which of the two the pin is stays open
        (Some(a), Some(b)) if a.what != b.what && is_state(a.what) && is_state(b.what) => {
            Some(Said::Nothing)
        }
        (_, Some(reading)) | (Some(reading), None) => Some(Said::Use(reading)),
        (None, None) => None,
    }
}

fn is_state(what: PinUse) -> bool {
    matches!(
        what,
        PinUse::Reset { .. }
            | PinUse::Standby { .. }
            | PinUse::PowerGood
            | PinUse::Interrupt
            | PinUse::Enable { .. }
    )
}

/// Words that carry a glued `B` or `N` for active low (`RESETB`, `INTN`)
const GLUED: &[&str] = &[
    "RESET", "RST", "CS", "EN", "FLT", "FAULT", "INT", "IRQ", "OE", "WP", "HOLD", "SHDN", "SHTD",
    "DRDY", "ALERT", "PG", "CE", "STBY", "SLEEP", "PWRDN",
];

/// Words that carry a channel letter (`ENA` beside `ENB`, `FBB`)
const CHANNELS: &[&str] = &["EN", "FB", "PG", "SS", "COMP", "OE", "RT", "ILIM"];

/// The word without a glued active-low or channel letter, and whether it is active low
fn unglued<'w>(word: &'w str, low: bool, context: &Context) -> (&'w str, bool) {
    let Some((at, letter)) = word.char_indices().next_back() else {
        return (word, low);
    };
    let base = &word[..at];
    if known(word, low).is_some() || base.len() < 2 {
        return (word, low);
    }
    let first_channel = context.stems.contains(&format!("{base}A"));
    if GLUED.contains(&base) && (letter == 'N' || letter == 'B' && !first_channel) {
        return (base, true);
    }
    let channel = matches!(letter, 'A' | 'B') || matches!(letter, 'C' | 'D') && first_channel;
    if channel && CHANNELS.contains(&base) {
        return (base, low);
    }
    (word, low)
}

fn one_word(word: &str, f: &Function, context: &Context) -> Option<Reading> {
    let written = stem(word);
    if written == "CHIPPU" {
        return Some(Reading::sure(PinUse::Reset { active_low: true }));
    }
    if written == "CSN" && context.stems.contains("CSP") {
        return Some(Reading::sure(PinUse::Sense));
    }
    // The bank a control pin is for stands before the word on bus drivers (`1DIR`, `2OE`)
    let banked = written.trim_start_matches(|c: char| c.is_ascii_digit());
    let written = if matches!(banked, "DIR" | "OE") {
        banked
    } else {
        written
    };
    let (base, low) = unglued(written, f.low, context);
    select_word(base, low, context)
        .or_else(|| class_word(word, base, low, f, context).map(Reading::sure))
        .or_else(|| {
            let what = known(base, low)?;
            // Many symbols leave the bar of a reset away
            let open = matches!(what, PinUse::Reset { active_low: false });
            Some(if open {
                Reading::assumed(what)
            } else {
                Reading::sure(what)
            })
        })
}

/// Selects and the pins of serial memories, whose active-low mark many symbols leave out
fn select_word(word: &str, low: bool, context: &Context) -> Option<Reading> {
    let family = context.family;
    let memory = family == Family::Memory;
    let usually_low = |what: PinUse| {
        Some(if low {
            Reading::sure(what)
        } else {
            Reading::assumed(what)
        })
    };
    let select = PinUse::ChipSelect { active_low: true };
    match word {
        "CS" if family == Family::Converter && !context.spi => Some(Reading::sure(PinUse::Sense)),
        "CS" | "NSS" | "SCS" => usually_low(select),
        "SS" if context.spi || matches!(family, Family::Memory | Family::Programmable) => {
            usually_low(select)
        }
        "SS" if family == Family::Converter => Some(Reading::sure(PinUse::SoftStart)),
        "CE" if family == Family::Converter => {
            Some(Reading::sure(PinUse::Enable { active_low: low }))
        }
        "CE" if memory => usually_low(select),
        // A radio's `CE` beside its `CSN`
        "CE" if context.spi && context.has_stem(&["CS", "CSN", "SS", "NSS", "SCS"]) => {
            Some(Reading::sure(PinUse::Enable { active_low: low }))
        }
        "CE" if context.spi => usually_low(select),
        "WP" if memory && context.spi => usually_low(PinUse::WriteProtect { active_low: true }),
        // The write control of an I2C EEPROM is barred as it takes writes while low: high protects the memory
        "WC" if memory => Some(Reading::sure(PinUse::WriteProtect { active_low: false })),
        "HOLD" if memory && context.spi => usually_low(PinUse::Hold { active_low: true }),
        "OE" if memory => usually_low(PinUse::OutputEnable { active_low: true }),
        _ => None,
    }
}

/// Words that mean something only on some parts
fn class_word(
    word: &str,
    base: &str,
    low: bool,
    f: &Function,
    context: &Context,
) -> Option<PinUse> {
    let family = context.family;
    let numbered = word != base;
    let input = f.etype == Some(EcadPinType::Input);
    match base {
        "RUN" if family == Family::Programmable => Some(PinUse::Reset { active_low: true }),
        "RUN" | "ON" if family == Family::Converter => Some(PinUse::Enable { active_low: low }),
        "PD" | "OFF"
            if (input || f.etype == Some(EcadPinType::Passive))
                && matches!(
                    family,
                    Family::Converter | Family::Amplifier | Family::Transceiver | Family::Generic
                ) =>
        {
            Some(PinUse::Standby { active_low: low })
        }
        "STB" if matches!(family, Family::Transceiver | Family::Converter) => {
            Some(PinUse::Standby { active_low: low })
        }
        "DE" | "RE" if family == Family::Transceiver => {
            Some(PinUse::OutputEnable { active_low: low })
        }
        "BOOT" if family == Family::Programmable => Some(PinUse::Strap),
        "MR" | "CLR" if matches!(family, Family::Logic | Family::Generic) => {
            Some(PinUse::Reset { active_low: low })
        }
        "XTAL" if numbered => match (f.etype, word) {
            (Some(EcadPinType::Input), _) => Some(PinUse::CrystalIn),
            (Some(EcadPinType::Output), _) => Some(PinUse::CrystalOut),
            (_, "XTAL1") => Some(PinUse::CrystalIn),
            (_, "XTAL2") => Some(PinUse::CrystalOut),
            _ => None,
        },
        // A battery monitor's cell taps
        "VC" if numbered && context.names.contains("VC0") => Some(PinUse::Sense),
        "SYNC" if !f.is_output() => Some(PinUse::Mode),
        "TS" if family == Family::Converter || context.has_stem(&["BAT", "VBAT", "PACK"]) => {
            Some(PinUse::Thermistor)
        }
        "A" | "SA" | "AD" if numbered => address_use(base, context),
        _ => None,
    }
}

/// `A0`..`A2` beside `SDA` set the I²C address; a parallel memory's address lines are its bus
fn address_use(base: &str, context: &Context) -> Option<PinUse> {
    let highest = context
        .names
        .iter()
        .filter_map(|n| n.strip_prefix(base)?.parse::<u32>().ok())
        .max()?;
    let memory = context.family == Family::Memory;
    if (memory || context.family == Family::Generic) && context.i2c && highest <= 3 {
        Some(PinUse::Address)
    } else {
        (memory && base == "A").then_some(PinUse::Data)
    }
}

/// Words that mean the same on every part
pub fn known(word: &str, low: bool) -> Option<PinUse> {
    Some(match word {
        "EN" | "ENABLE" | "ENA" | "ONOFF" | "PWREN" | "CHIPEN" => {
            PinUse::Enable { active_low: low }
        }
        "DIS" | "DISABLE" | "INHIBIT" => PinUse::Enable { active_low: !low },
        "OE" => PinUse::OutputEnable { active_low: low },
        "MCLR" | "XRES" => PinUse::Reset { active_low: true },
        "RESET" | "RST" | "NRST" | "XRST" | "CRESET" | "SRCLR" | "SRST" | "EXTRST" => {
            PinUse::Reset { active_low: low }
        }
        "WP" => PinUse::WriteProtect { active_low: low },
        "HOLD" => PinUse::Hold { active_low: low },
        "SHDN" | "SHTD" | "SDN" | "SHUTDOWN" | "SHUT" | "STBY" | "STANDBY" | "SLEEP" | "SLP"
        | "PWDN" | "PWRDN" | "POWERDOWN" => PinUse::Standby { active_low: low },
        "PG" | "PGOOD" | "PGD" | "POK" | "PWRGD" | "PWROK" => PinUse::PowerGood,
        "INT" | "IRQ" | "ALERT" | "ALRT" | "DRDY" | "FAULT" | "FLT" | "FLG" | "PME" => {
            PinUse::Interrupt
        }
        "PHYAD" | "CFGSEL" | "RMIISEL" | "REGOFF" | "INTSEL" | "NINTSEL" | "BOOTSEL"
        | "BOOTMODE" | "STRAP" | "RPIBOOT" | "NONREM" | "BCEN" => PinUse::Strap,
        "ADDR" | "ADR" | "ADDRESS" | "SLA" => PinUse::Address,
        "MODE" | "SEL" | "VSEL" | "PDRON" => PinUse::Mode,
        "DIR" => PinUse::Direction,
        "FB" | "VFB" | "ADJ" | "FEEDBACK" | "VFBSMPS" | "VOS" => PinUse::Feedback,
        "UVLO" | "OVLO" | "OVP" | "POVP" | "ILIM" | "OCSET" | "CLIM" | "ISET" | "RSET" | "VSET"
        | "IPROG" | "PROG" | "RT" | "FREQ" | "FSW" | "RBIAS" | "REXT" | "RREF" | "IREF" | "RFB"
        | "TRIP" | "ITRIP" | "RCLASS" | "DITH" | "CDC" | "TMR" | "TIMER" | "ZQ" => PinUse::Setting,
        "COMP" | "VCOMP" | "ITH" => PinUse::Compensation,
        "BST" | "BTST" | "CBOOT" | "RBOOT" => PinUse::Bootstrap,
        "VCAP" | "INTVCC" | "REGOUT" | "VREGOUT" | "CRFILT" | "PLLFILT" | "REGCAP" | "DCAP"
        | "VDDCR" => PinUse::InternalSupply,
        "REF" | "VREF" | "VREFP" | "VREFN" | "AREF" | "REFIN" | "REFOUT" | "VREF+" | "VREF-" => {
            PinUse::Reference
        }
        "SENSE" | "SNS" | "VSENSE" | "ISENSE" | "ISNS" | "ISP" | "ISN" | "VBUSDET" | "SRP"
        | "SRN" | "CSP" => PinUse::Sense,
        "NTC" | "THERM" | "THM" => PinUse::Thermistor,
        "XIN" | "XI" | "XTALI" | "XTALIN" | "OSCIN" | "OSCI" | "XTALP" => PinUse::CrystalIn,
        "XOUT" | "XO" | "XTALO" | "XTALOUT" | "OSCOUT" | "OSCO" | "XTALN" => PinUse::CrystalOut,
        "CLKIN" | "REFCLK" | "MCLK" | "XCLK" | "EXTCLK" | "MREFCLK" => PinUse::ClockIn,
        "CLKOUT" | "MCO" | "REFCLKO" => PinUse::ClockOut,
        _ => return None,
    })
}
