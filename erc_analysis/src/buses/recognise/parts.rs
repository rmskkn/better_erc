//! What the pins of a part mean because of what the part is: `D` of a CAN transceiver, `DQ` of a thermometer

use super::words::{
    AUDIO, AUDIO_CLOCK, DATA, Word, can_signal, data_line, is_dram_word, is_i2c, look_up,
    mii_signal, split, stem,
};
use crate::buses::InterfaceKind;
use crate::class::PartClasses;
use crate::interface::{SdPin, can_line, sd_pins};
use crate::names::active_low;
use erc_model::class::{MemoryKind, TransceiverKind};
use erc_model::{PartClass, PartId, View};

/// What a part is on the interfaces it has
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
    /// A card socket or an eMMC, where `CMD` and `D0` mean nothing else
    Card,
    CanTransceiver,
    Rs485Transceiver,
    Rs232Transceiver,
    LinTransceiver,
    EthernetPhy,
    Dram,
    OneWire,
    /// A codec or an amplifier with a digital input; `sck` when that is what it calls the bit clock
    Audio {
        sck: bool,
    },
    /// A part with chip select, clock and data; `ce` when it has no other select than `CE`
    SpiDevice {
        ce: bool,
    },
    /// A part whose pins `DP` and `DM` are those of USB
    UsbPort,
    /// An array of protection diodes, which a line only passes
    Protection,
}

impl Use {
    /// Whether the part's own pins say more than the name of a net: the logic side of a CAN transceiver is no UART,
    /// whatever its net is called. A card may as well be wired for SPI.
    pub(super) fn overrides_net(self) -> bool {
        !matches!(
            self,
            Use::Card | Use::Audio { .. } | Use::SpiDevice { .. } | Use::UsbPort | Use::Protection
        )
    }

    /// Whether the part turns the interface into another one
    pub(super) fn is_transceiver(self) -> bool {
        matches!(
            self,
            Use::CanTransceiver
                | Use::Rs485Transceiver
                | Use::Rs232Transceiver
                | Use::LinTransceiver
                | Use::EthernetPhy
        )
    }
}

/// The name of each pin of a part, the chosen alternate function first
fn pin_names<'a>(view: View<'a>, part: PartId) -> Vec<&'a str> {
    let board = view.board;
    let pins = board.part(part).pins.iter().map(|p| board.pin(*p));
    pins.map(|p| p.alt.as_deref().unwrap_or(&p.name)).collect()
}

/// Whether one of the part's own texts has one of `phrases` (lower case)
fn says(view: View<'_>, part: PartId, phrases: &[&str]) -> bool {
    let board = view.board;
    let p = board.part(part);
    let symbol = p.symbol.map(|s| &board.symbols[s.index()]);
    let texts = [
        p.lib_id.as_str(),
        view.value_text(part).unwrap_or(""),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ];
    texts.iter().any(|text| {
        let text = text.to_lowercase();
        phrases.iter().any(|phrase| text.contains(phrase))
    })
}

/// Whether the part starts the transfers on the 1-Wire bus it has
pub(super) fn is_one_wire_controller(view: View<'_>, part: PartId) -> bool {
    says(view, part, &["1-wire master", "1-wire bridge", "to 1-wire"])
}

/// What a part is on its interfaces; nothing for a controller, whose pins say it themselves
pub(super) fn uses(view: View<'_>, classes: &PartClasses, part: PartId) -> Vec<Use> {
    let class = classes.get(part);
    let names = pin_names(view, part);
    let has = |use_: Use, signal: &str| {
        let mut words = names.iter().filter_map(|n| read_as(use_, n));
        words.any(|w| w.signal == signal)
    };
    let mut out = Vec::new();
    let is_card = class.is_connector() || matches!(class, PartClass::Memory { .. });
    if is_card && ["CMD", "CLK", "D0"].iter().all(|s| has(Use::Card, s)) {
        out.push(Use::Card);
    }
    if !class.is_ic() || class.is_programmable() {
        return out;
    }
    let kind = match class {
        PartClass::Transceiver { kind } => kind,
        _ => None,
    };
    let is_can = has(Use::CanTransceiver, "CAN_H") && has(Use::CanTransceiver, "CAN_L");
    let line = |signal: &str| has(Use::Rs485Transceiver, signal);
    let is_rs485 = line("A")
        && line("B")
        && match kind {
            Some(kind) => kind == TransceiverKind::Rs485,
            None => line("DE") && line("RE") && !says(view, part, &["lvd"]),
        };
    let is_dram = class
        == PartClass::Memory {
            kind: Some(MemoryKind::Dram),
        };
    let bck = names.iter().any(|n| is_bit_clock(n));
    let audio = Use::Audio { sck: !bck };
    let ce = Use::SpiDevice { ce: true };
    let select = Use::SpiDevice { ce: false };
    let spi = if has(select, "CS") { select } else { ce };
    // The straps of a PHY and the pins it shares with other functions leave these four
    let phy = |signal: &str| has(Use::EthernetPhy, signal);
    let has_management = ["MDC", "MDIO"].iter().all(|pin| {
        let mut functions = names.iter().flat_map(|n| n.split('/'));
        functions.any(|f| f == *pin)
    });
    let is_phy = has_management && phy("TXD0") && phy("RXD0");
    let known = [
        (
            Use::CanTransceiver,
            is_can || kind == Some(TransceiverKind::Can),
        ),
        (Use::Rs485Transceiver, is_rs485),
        (Use::Rs232Transceiver, kind == Some(TransceiverKind::Rs232)),
        (Use::LinTransceiver, kind == Some(TransceiverKind::Lin)),
        (
            Use::EthernetPhy,
            is_phy || kind == Some(TransceiverKind::EthPhy),
        ),
        (Use::Dram, is_dram),
        (
            Use::OneWire,
            says(view, part, &["1-wire", "1wire", "onewire"]),
        ),
        (audio, has(audio, "BCLK") && has(audio, "LRCLK")),
        (spi, !is_dram && is_spi_device(spi, &names)),
        (
            Use::UsbPort,
            has(Use::UsbPort, "D+") && has(Use::UsbPort, "D-"),
        ),
        (Use::Protection, is_protection(view, part, &names)),
    ];
    out.extend(known.iter().filter(|(_, is)| *is).map(|(use_, _)| *use_));
    out
}

fn is_bit_clock(name: &str) -> bool {
    let mut words = split(name).into_iter();
    words.any(|w| look_up(&w, AUDIO) == Some("BCLK"))
}

/// Whether a part has nothing but lines to protect and rails
fn is_protection(view: View<'_>, part: PartId, names: &[&str]) -> bool {
    const PINS: [&str; 14] = [
        "IO", "CH", "D", "GND", "VSS", "VN", "VP", "VCC", "VDD", "VBUS", "NC", "K", "A", "",
    ];
    let is_plain = |name: &&str| {
        let name = name.replace(['/', '+', '-'], "").to_uppercase();
        PINS.contains(&stem(&name).0)
    };
    names.iter().all(is_plain) && says(view, part, &["esd", "tvs"])
}

/// A chip select, a clock and a data pin; a memory with a data bus of eight lines or more is none
fn is_spi_device(use_: Use, names: &[&str]) -> bool {
    let signals: Vec<String> = names
        .iter()
        .filter_map(|n| read_as(use_, n))
        .map(|w| w.signal)
        .collect();
    let has = |signal: &str| signals.iter().any(|s| s == signal);
    let is_bus = |name: &&str| {
        let mut words = split(name).into_iter();
        words.any(|w| matches!(stem(&w), ("IO" | "DQ" | "D", number) if number.len() > 1))
    };
    let data = has("MOSI") || has("MISO") || has(DATA) || has("IO0");
    has("CS") && has("SCK") && data && !names.iter().any(is_bus)
}

/// The signal of a pin on a part that is `use_`: of its functions the first that is one
pub(super) fn read_as(use_: Use, name: &str) -> Option<Word> {
    match use_ {
        Use::Card => {
            let signal = match *sd_pins(name).first()? {
                SdPin::Cmd => "CMD".to_owned(),
                SdPin::Clk => "CLK".to_owned(),
                SdPin::Dat(n) => format!("D{n}"),
                SdPin::CardDetect => "CD".to_owned(),
                SdPin::WriteProtect => "WP".to_owned(),
            };
            Some(Word::of(InterfaceKind::Sd, signal))
        }
        // Either interface of a part with both, as its strap pins say
        Use::SpiDevice { .. } if is_i2c(name) => None,
        // `COL/CRS_DV` of a PHY: the first is a line of MII only
        Use::EthernetPhy => {
            let mut words = name.split('/').filter_map(|one| function(use_, one));
            let first = words.next()?;
            Some(words.find(|w| w.signal == "CRS_DV").unwrap_or(first))
        }
        _ => name.split('/').find_map(|one| function(use_, one)),
    }
}

/// The signal of one function of a pin
fn function(use_: Use, name: &str) -> Option<Word> {
    let words = split(name);
    match use_ {
        Use::Card => None,
        Use::CanTransceiver => can(name, &words),
        Use::Rs485Transceiver => rs485(&words),
        Use::Rs232Transceiver => rs232(&words),
        Use::LinTransceiver => lin(&words),
        Use::EthernetPhy => {
            let (signal, _) = mii_signal(&words)?;
            Some(Word::of(InterfaceKind::Rmii, signal))
        }
        Use::Dram => dram(name, &words),
        Use::OneWire => {
            let line = ["DQ", "OW", "OWIO", "IO", "DATA", "ONEWIRE", "1WIRE"];
            let has_line = words.iter().any(|w| line.contains(&stem(w).0));
            (has_line || words.concat() == "1WIRE").then(|| Word::of(InterfaceKind::OneWire, "DQ"))
        }
        Use::Audio { sck } => {
            let clock = |w: &String| look_up(w, AUDIO_CLOCK).filter(|_| sck);
            let signal = words
                .iter()
                .find_map(|w| look_up(w, AUDIO).or_else(|| clock(w)))?;
            // `~{SD}` and `~{SD_MODE}` shut the part down
            let is_low = name.contains("~{") || active_low(name).is_some();
            if signal == "SD" && (is_low || words.iter().any(|w| w == "MODE")) {
                return None;
            }
            Some(Word::of(InterfaceKind::I2s, signal))
        }
        Use::SpiDevice { ce } => words.iter().find_map(|w| spi(w, ce)),
        Use::UsbPort => {
            let signal = match only(&words)? {
                "DP" | "D+" => "D+",
                "DM" | "DN" | "D-" => "D-",
                _ => return None,
            };
            Some(Word::of(InterfaceKind::Usb, signal))
        }
        Use::Protection => None,
    }
}

/// The one word of a name that has no other
fn only(words: &[String]) -> Option<&str> {
    match words {
        [word] => Some(word),
        _ => None,
    }
}

/// A signal of a transceiver, with the number of its channel as the port
fn channel(kind: InterfaceKind, signal: &str, word: &str) -> Word {
    Word {
        port: stem(word).1.to_owned(),
        ..Word::of(kind, signal)
    }
}

/// A transceiver's logic pins, named from the controller's side
const LOGIC: &[(&str, &str)] = &[
    ("TXD", "TX"),
    ("TX", "TX"),
    ("DI", "TX"),
    ("D", "TX"),
    ("RXD", "RX"),
    ("RX", "RX"),
    ("RO", "RX"),
    ("R", "RX"),
];

fn can(name: &str, words: &[String]) -> Option<Word> {
    const GLUED: &[(&str, &str)] = &[
        ("TXCAN", "TX"),
        ("CANTX", "TX"),
        ("CTX", "TX"),
        ("RXCAN", "RX"),
        ("CANRX", "RX"),
        ("CRX", "RX"),
    ];
    let kind = InterfaceKind::Can;
    if let Some(half) = can_line(name) {
        return Some(channel(kind, can_signal(half), words.last()?));
    }
    let word = only(words)?;
    let signal = look_up(word, LOGIC).or_else(|| look_up(word, GLUED))?;
    Some(channel(kind, signal, word))
}

fn rs485(words: &[String]) -> Option<Word> {
    const BUS: &[(&str, &str)] = &[("A", "A"), ("B", "B"), ("Y", "Y"), ("Z", "Z")];
    const ENABLES: &[(&str, &str)] = &[("DE", "DE"), ("RE", "RE"), ("NRE", "RE"), ("REN", "RE")];
    let word = only(words)?;
    if let Some(signal) = look_up(word, BUS) {
        return Some(channel(InterfaceKind::Rs485, signal, word));
    }
    let signal = look_up(word, LOGIC).or_else(|| look_up(word, ENABLES))?;
    Some(channel(InterfaceKind::Uart, signal, word))
}

/// The logic side of an RS-232 transceiver: `T1IN`, `DIN1`, `R1OUT`, `ROUT1`
fn rs232(words: &[String]) -> Option<Word> {
    let word = only(words)?;
    let (number, letters): (String, String) = word.chars().partition(char::is_ascii_digit);
    let signal = match letters.as_str() {
        "TIN" | "DIN" => "TX",
        "ROUT" => "RX",
        _ => return None,
    };
    Some(Word {
        port: number,
        ..Word::of(InterfaceKind::Uart, signal)
    })
}

fn lin(words: &[String]) -> Option<Word> {
    const BUS: &[(&str, &str)] = &[("LIN", "LIN"), ("LINBUS", "LIN"), ("BUS", "LIN")];
    if let Some(word) = words.iter().find(|w| look_up(w, BUS).is_some()) {
        return Some(channel(InterfaceKind::Lin, "LIN", word));
    }
    let word = only(words)?;
    let signal = look_up(word, LOGIC).filter(|_| word.len() > 1)?;
    Some(channel(InterfaceKind::Uart, signal, word))
}

/// `DQ3`, `LDQS#`, `CKE`
fn dram(name: &str, words: &[String]) -> Option<Word> {
    let word = words.concat();
    if !is_dram_word(&word) {
        return None;
    }
    let is_low = name.contains("~{") || active_low(name).is_some();
    let mark = if is_low { "#" } else { "" };
    Some(Word::of(InterfaceKind::Ddr, format!("{word}{mark}")))
}

/// A device names its data from its own side: its input is what the controller sends. `CE` is a select with `ce` only.
fn spi(word: &str, ce: bool) -> Option<Word> {
    const LINES: &[(&str, &str)] = &[
        ("SCK", "SCK"),
        ("SCLK", "SCK"),
        ("CLK", "SCK"),
        ("SI", "MOSI"),
        ("DI", "MOSI"),
        ("SDI", "MOSI"),
        ("DIN", "MOSI"),
        ("MOSI", "MOSI"),
        ("COPI", "MOSI"),
        ("SO", "MISO"),
        ("DO", "MISO"),
        ("SDO", "MISO"),
        ("DOUT", "MISO"),
        ("MISO", "MISO"),
        ("CIPO", "MISO"),
        ("SDIO", DATA),
        ("CS", "CS"),
        ("NCS", "CS"),
        ("CSN", "CS"),
        ("CSB", "CS"),
        ("CE", "CS"),
        ("NCE", "CS"),
        ("SS", "CS"),
        ("NSS", "CS"),
    ];
    let signal = match data_line(word, &["IO", "SIO", "SD"]) {
        Some(number) => format!("IO{number}"),
        None if !ce && matches!(stem(word).0, "CE" | "NCE") => return None,
        None => look_up(word, LINES)?.to_owned(),
    };
    Some(Word::of(InterfaceKind::Spi, signal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_mean_what_the_part_makes_of_them() {
        const SPI: Use = Use::SpiDevice { ce: false };
        use InterfaceKind::{Can, Ddr, I2s, Lin, OneWire, Rmii, Rs485, Spi, Uart};
        for (use_, name, kind, signal) in [
            (Use::CanTransceiver, "D", Can, "TX"),
            (Use::CanTransceiver, "CANH", Can, "CAN_H"),
            (Use::Rs485Transceiver, "A/Y", Rs485, "A"),
            (Use::Rs485Transceiver, "~{RE}", Uart, "RE"),
            (Use::Rs232Transceiver, "R2OUT", Uart, "RX"),
            (Use::LinTransceiver, "LIN", Lin, "LIN"),
            (Use::LinTransceiver, "TXD", Uart, "TX"),
            (Use::EthernetPhy, "RXD1/MODE1", Rmii, "RXD1"),
            (Use::EthernetPhy, "~{INT}/REFCLKO", Rmii, "REF_CLK"),
            (Use::Dram, "~{LDQS}", Ddr, "LDQS#"),
            (Use::Dram, "A10/AP", Ddr, "A10"),
            (Use::OneWire, "DQ", OneWire, "DQ"),
            (Use::Audio { sck: true }, "SCK", I2s, "BCLK"),
            (Use::Audio { sck: false }, "DIN", I2s, "SD"),
            (Use::SpiDevice { ce: true }, "~{CE}", Spi, "CS"),
            (Use::EthernetPhy, "COL/CRS_DV/MODE2", Rmii, "CRS_DV"),
            (SPI, "SO/IO_{1}", Spi, "MISO"),
            (SPI, "~{WP}/IO_{2}", Spi, "IO2"),
            (SPI, "DI(IO0)", Spi, "MOSI"),
        ] {
            let word = read_as(use_, name).map(|w| (w.kind, w.signal));
            assert_eq!(word, Some((kind, signal.to_owned())), "{name}");
        }
        assert_eq!(read_as(Use::Dram, "ZQ"), None);
        assert_eq!(read_as(Use::Audio { sck: false }, "SCK"), None);
        assert_eq!(read_as(Use::Audio { sck: false }, "~{SD_MODE}"), None);
        assert_eq!(read_as(SPI, "SDA/SDI"), None);
        assert_eq!(read_as(SPI, "CE"), None);
    }
}
