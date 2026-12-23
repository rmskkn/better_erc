//! What the name of a net or a pin says on its own: the interface, the signal and the port

use crate::buses::InterfaceKind;
use crate::interface::{can_line, is_high_speed_lane, is_mipi_lane};
use crate::names::{Half, Interface, Signal, name_signals, uart_pin, uart_words};
use crate::pin_name::functions;

/// SPI data whose direction the name leaves open
pub(super) const DATA: &str = "data";

/// Most data lines of a QSPI, SD or eMMC port
const DATA_LINES_MAX: u8 = 8;

/// Reads the words of a name as a signal of one kind
type Read = fn(&[String]) -> Option<Word>;

/// Words and the signal each stands for
type Table = [(&'static str, &'static str)];

/// A signal as a name tells it
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Word {
    pub(super) kind: InterfaceKind,
    pub(super) signal: String,
    /// The rest of the name, which tells two ports of a kind apart (`SPI1`)
    pub(super) port: String,
}

impl Word {
    /// A signal of a part that has one port of the kind
    pub(super) fn of(kind: InterfaceKind, signal: impl Into<String>) -> Word {
        Word {
            kind,
            signal: signal.into(),
            port: String::new(),
        }
    }

    /// `signal` read from `words`; `used` are the words it took, each with what is left of it for the port
    fn from(
        kind: InterfaceKind,
        signal: impl Into<String>,
        words: &[String],
        used: &[(usize, String)],
    ) -> Word {
        let left = words.iter().enumerate().map(|(i, word)| {
            let taken = used.iter().find(|(at, _)| *at == i);
            taken.map_or(word.as_str(), |(_, left)| left.as_str())
        });
        let port: Vec<&str> = left.filter(|w| !w.is_empty()).collect();
        Word {
            kind,
            signal: signal.into(),
            port: port.join("_"),
        }
    }
}

/// The interface signal a name stands for; `None` when it stands for none, for several, or for one of I2C. The
/// functions of a pin name are apart at `/`; pass a net name without its sheet path.
pub(super) fn read(name: &str) -> Option<Word> {
    let mut found: Option<Word> = None;
    for one in name.split('/') {
        let one = clean(one);
        if is_i2c(&one) {
            return None;
        }
        let Some(word) = read_one(&one) else {
            continue;
        };
        match &mut found {
            Some(known) if known.kind == word.kind && known.signal == word.signal => {}
            // `SWDIO/TMS` is one line of the debug port, whichever it speaks
            Some(known) if known.kind == word.kind && word.kind == InterfaceKind::Debug => {
                known.signal = format!("{}/{}", known.signal, word.signal);
            }
            Some(_) => return None,
            None => found = Some(word),
        }
    }
    found
}

/// Whether a name stands for a line of I2C, which has an analysis of its own
pub(super) fn is_i2c(name: &str) -> bool {
    let mut signals = name.split('/').flat_map(name_signals);
    signals.any(|s| s.interface() == Interface::I2c)
}

/// A name without KiCad's markup: `~{CS}` is `CS`, `IO_{1}` is `IO1`
fn clean(name: &str) -> String {
    name.replace("_{", "")
        .replace("^{", "")
        .replace(['~', '{', '}', '#'], "")
}

/// The words of a name in upper case, without its markup; the sign of a pair stays on its word (`D+`)
pub(super) fn split(name: &str) -> Vec<String> {
    let name = clean(name).to_uppercase();
    let mut words: Vec<String> = Vec::new();
    for chunk in name.split(['_', '.', ' ', '(', ')', ',']) {
        let body = chunk.trim_end_matches(['+', '-']);
        let sign = &chunk[body.len()..];
        let before = words.len();
        words.extend(body.split('-').filter(|w| !w.is_empty()).map(str::to_owned));
        if sign.is_empty() {
            continue;
        }
        match words[before..].last_mut() {
            Some(last) => last.push_str(sign),
            None => words.push(sign.to_owned()),
        }
    }
    words
}

/// A word and the digits it ends in
pub(super) fn stem(word: &str) -> (&str, &str) {
    word.split_at(word.trim_end_matches(|c: char| c.is_ascii_digit()).len())
}

/// The signal of `table` a word stands for, the digits it ends in left out
pub(super) fn look_up(word: &str, table: &Table) -> Option<&'static str> {
    let (stem, _) = stem(word);
    let row = table.iter().find(|(word, _)| *word == stem);
    row.map(|(_, signal)| *signal)
}

/// The number of a data line: 3 for `IO3` when `stems` has `IO`
pub(super) fn data_line(word: &str, stems: &[&str]) -> Option<u8> {
    let (stem, digits) = stem(word);
    let number = digits.parse::<u8>().ok()?;
    (stems.contains(&stem) && number < DATA_LINES_MAX).then_some(number)
}

fn read_one(name: &str) -> Option<Word> {
    let words = split(name);
    if is_mipi_lane(name) {
        return lane(InterfaceKind::Mipi, &words);
    }
    if is_high_speed_lane(name) {
        return lane(InterfaceKind::HighSpeed, &words);
    }
    let special: [Read; 10] = [
        management,
        debug,
        single_wire,
        rs485,
        can,
        mii,
        qspi,
        i2s,
        card,
        dram,
    ];
    special
        .iter()
        .find_map(|read| read(&words))
        .or_else(|| spi(&words))
        .or_else(|| handshake(&words))
        .or_else(|| plain(name, &words))
}

/// One line of a pair: `D0+` of `DSI_D0_P`, `TX0-` of `PCIE_TX0_N`
fn lane(kind: InterfaceKind, words: &[String]) -> Option<Word> {
    let last = words.last()?;
    let alone = matches!(last.as_str(), "P" | "N" | "M" | "+" | "-") && words.len() > 1;
    let at = words.len() - if alone { 2 } else { 1 };
    let mut used = vec![(at, String::new())];
    let (name, half) = if alone {
        used.push((words.len() - 1, String::new()));
        (words[at].as_str(), last.as_str())
    } else {
        let half = last.len() - last.trim_end_matches(['P', 'N', '+', '-']).len();
        last.split_at(last.len() - half.min(1))
    };
    let sign = match half {
        "P" | "+" => "+",
        "" => "",
        _ => "-",
    };
    Some(Word::from(kind, format!("{name}{sign}"), words, &used))
}

/// The first word of `table`, those at `not` left out, with its place
fn first(words: &[String], table: &Table, not: Option<usize>) -> Option<(usize, &'static str)> {
    let mut others = words.iter().enumerate().filter(|(i, _)| Some(*i) != not);
    others.find_map(|(i, word)| Some((i, look_up(word, table)?)))
}

/// Takes the first word of `table`; the number behind it goes to the port
fn take(kind: InterfaceKind, words: &[String], table: &Table, not: Option<usize>) -> Option<Word> {
    let (at, signal) = first(words, table, not)?;
    let number = stem(&words[at]).1.to_owned();
    Some(Word::from(kind, signal, words, &[(at, number)]))
}

/// The place of the word that names one of `interfaces`, its number left out
fn prefix(words: &[String], interfaces: &[&str]) -> Option<usize> {
    words.iter().position(|w| interfaces.contains(&stem(w).0))
}

fn management(words: &[String]) -> Option<Word> {
    const LINES: &Table = &[("MDIO", "MDIO"), ("MDC", "MDC")];
    take(InterfaceKind::Mdio, words, LINES, None)
}

fn debug(words: &[String]) -> Option<Word> {
    const RESETS: &Table = &[
        ("TRST", "TRST"),
        ("NTRST", "TRST"),
        ("JTRST", "TRST"),
        ("NJTRST", "TRST"),
    ];
    let function = |word: &str| {
        let mut known = functions(stem(word).0).into_iter().map(|f| f.function);
        known.find(|f| f.is_debug()).map(|f| f.name())
    };
    let mut signals: Vec<&str> = Vec::new();
    let mut used = Vec::new();
    for (i, word) in words.iter().enumerate() {
        if let Some(signal) = function(word).or_else(|| look_up(word, RESETS)) {
            used.push((i, stem(word).1.to_owned()));
            if !signals.contains(&signal) {
                signals.push(signal);
            }
        }
    }
    let signal = signals.join("/");
    (!signal.is_empty()).then(|| Word::from(InterfaceKind::Debug, signal, words, &used))
}

/// 1-Wire and LIN. `LIN` alone is as often an audio input or the low side of a gate driver, so it needs `BUS`.
fn single_wire(words: &[String]) -> Option<Word> {
    let one_wire = |w: &String| matches!(w.as_str(), "ONEWIRE" | "1WIRE" | "OWIRE");
    let apart = |w: &[String]| matches!((w[0].as_str(), w[1].as_str()), ("1" | "ONE", "WIRE"));
    if words.iter().any(one_wire) || words.windows(2).any(apart) {
        return Some(Word::from(InterfaceKind::OneWire, "DQ", words, &[]));
    }
    let bus = words.iter().position(|w| stem(w).0 == "BUS");
    let lin = prefix(words, &["LIN"]).and(bus);
    let used = match prefix(words, &["LINBUS"]) {
        Some(_) => Vec::new(),
        None => vec![(lin?, String::new())],
    };
    Some(Word::from(InterfaceKind::Lin, "LIN", words, &used))
}

/// Whether a word names RS-485 or RS-422
fn is_rs485(word: &str) -> bool {
    ["RS485", "RS422", "485", "422"].iter().any(|name| {
        word.strip_prefix(name)
            .is_some_and(|rest| stem(rest).0.is_empty())
    })
}

fn rs485(words: &[String]) -> Option<Word> {
    const LINES: &Table = &[("A", "A"), ("B", "B"), ("Y", "Y"), ("Z", "Z")];
    let at = words.iter().position(|w| is_rs485(w))?;
    take(InterfaceKind::Rs485, words, LINES, Some(at))
}

/// The bus line of a half
pub(super) fn can_signal(half: Half) -> &'static str {
    match half {
        Half::Pos => "CAN_H",
        Half::Neg => "CAN_L",
    }
}

fn can(words: &[String]) -> Option<Word> {
    const GLUED: &Table = &[
        ("TXCAN", "TX"),
        ("CANTX", "TX"),
        ("RXCAN", "RX"),
        ("CANRX", "RX"),
    ];
    const LINES: &Table = &[
        ("H", "CAN_H"),
        ("L", "CAN_L"),
        ("TX", "TX"),
        ("TXD", "TX"),
        ("RX", "RX"),
        ("RXD", "RX"),
    ];
    let kind = InterfaceKind::Can;
    let bus = |(i, word): (usize, &String)| Some((i, can_line(word)?));
    if let Some((at, half)) = words.iter().enumerate().find_map(bus) {
        let number = stem(&words[at]).1.to_owned();
        return Some(Word::from(kind, can_signal(half), words, &[(at, number)]));
    }
    if let Some(word) = take(kind, words, GLUED, None) {
        return Some(word);
    }
    let at = prefix(words, &["CAN", "FDCAN", "CANFD", "MCAN"])?;
    take(kind, words, LINES, Some(at))
}

/// The signal of a MII, RMII or RGMII pin from its words, and the words it takes
pub(super) fn mii_signal(words: &[String]) -> Option<(String, std::ops::Range<usize>)> {
    const LINES: &Table = &[
        ("TXEN", "TX_EN"),
        ("TXCTL", "TX_CTL"),
        ("TXCTRL", "TX_CTL"),
        ("TXCLK", "TX_CLK"),
        ("GTXCLK", "TX_CLK"),
        ("TXC", "TX_CLK"),
        ("TXER", "TX_ER"),
        ("RXDV", "RX_DV"),
        ("RXCTL", "RX_CTL"),
        ("RXCTRL", "RX_CTL"),
        ("RXCLK", "RX_CLK"),
        ("RXC", "RX_CLK"),
        ("RXER", "RX_ER"),
        ("RXERR", "RX_ER"),
        ("CRSDV", "CRS_DV"),
        ("CRS", "CRS"),
        ("COL", "COL"),
        ("REFCLK", "REF_CLK"),
        ("REFCLKO", "REF_CLK"),
    ];
    let signal = |text: &str| {
        let data = |side: &'static str| Some(format!("{side}{}", data_line(text, &[side])?));
        data("TXD")
            .or_else(|| data("RXD"))
            .or_else(|| look_up(text, LINES).map(str::to_owned))
    };
    // `TX_EN` before `TX`, `CRS_DV` before `CRS`
    [2, 1].into_iter().find_map(|length| {
        let mut windows = words.windows(length).enumerate();
        windows.find_map(|(i, w)| Some((signal(&w.concat())?, i..i + length)))
    })
}

fn mii(words: &[String]) -> Option<Word> {
    const MODES: [&str; 4] = ["RMII", "RGMII", "GMII", "MII"];
    prefix(words, &MODES).or_else(|| prefix(words, &["ETH", "ENET", "EMAC"]))?;
    let (signal, taken) = mii_signal(words)?;
    // `ETH_RMII_REF_CLK` and `ETH_TXD0` are of one port
    let named = words.len() > taken.len() + 1;
    let mode = |i: usize| named && MODES.contains(&words[i].as_str());
    let used: Vec<(usize, String)> = (0..words.len())
        .filter(|i| taken.contains(i) || mode(*i))
        .map(|i| (i, String::new()))
        .collect();
    Some(Word::from(InterfaceKind::Rmii, signal, words, &used))
}

fn qspi(words: &[String]) -> Option<Word> {
    const NAMES: [&str; 9] = [
        "QSPI", "QUADSPI", "OSPI", "OCTOSPI", "OCTOSPIM", "XSPI", "HSPI", "QMI", "QUAD",
    ];
    const LINES: &Table = &[
        ("CLK", "SCK"),
        ("SCLK", "SCK"),
        ("SCK", "SCK"),
        ("CS", "CS"),
        ("NCS", "CS"),
        ("CSN", "CS"),
        ("SS", "CS"),
        ("NSS", "CS"),
        ("CE", "CS"),
        ("DQS", "DQS"),
        ("RWDS", "DQS"),
    ];
    let kind = InterfaceKind::Qspi;
    let at = prefix(words, &NAMES)?;
    // The bank of an STM32: `QUADSPI_BK1_IO0` beside `QUADSPI_CLK`
    let bank = words.iter().position(|w| stem(w).0 == "BK");
    let bank = bank.map(|i| (i, String::new()));
    let data = |word: &String| data_line(word, &["IO", "SIO", "SD", "D", "DQ"]);
    let (i, signal, left) = match words.iter().position(|w| data(w).is_some()) {
        Some(i) => (i, format!("IO{}", data(&words[i])?), String::new()),
        None => {
            let (i, signal) = first(words, LINES, Some(at))?;
            (i, signal.to_owned(), stem(&words[i]).1.to_owned())
        }
    };
    let used: Vec<(usize, String)> = [(i, left)].into_iter().chain(bank).collect();
    Some(Word::from(kind, signal, words, &used))
}

/// The words of an audio port, on a part or beside `I2S`
pub(super) const AUDIO: &Table = &[
    ("BCLK", "BCLK"),
    ("BCK", "BCLK"),
    ("WS", "LRCLK"),
    ("LRCK", "LRCLK"),
    ("LRCLK", "LRCLK"),
    ("LRC", "LRCLK"),
    ("FS", "LRCLK"),
    ("FSYNC", "LRCLK"),
    ("MCLK", "MCLK"),
    ("MCK", "MCLK"),
    ("SD", "SD"),
    ("SDI", "SD"),
    ("SDO", "SD"),
    ("SDIN", "SD"),
    ("SDOUT", "SD"),
    ("DIN", "SD"),
    ("DOUT", "SD"),
    ("DATA", "SD"),
    ("SDATA", "SD"),
];

/// The bit clock under a name it shares with SPI
pub(super) const AUDIO_CLOCK: &Table = &[
    ("SCK", "BCLK"),
    ("SCLK", "BCLK"),
    ("CK", "BCLK"),
    ("CLK", "BCLK"),
];

fn i2s(words: &[String]) -> Option<Word> {
    /// Words no other interface has
    const OWN: &Table = &[("BCLK", "BCLK"), ("LRCK", "LRCLK"), ("LRCLK", "LRCLK")];
    let kind = InterfaceKind::I2s;
    match prefix(words, &["I2S", "SAI", "TDM"]) {
        Some(at) => {
            take(kind, words, AUDIO, Some(at)).or_else(|| take(kind, words, AUDIO_CLOCK, Some(at)))
        }
        None => take(kind, words, OWN, None),
    }
}

fn card(words: &[String]) -> Option<Word> {
    const NAMES: [&str; 8] = [
        "SDMMC", "SDIO", "SD", "MMC", "EMMC", "SDHC", "USDHC", "SDCARD",
    ];
    const LINES: &Table = &[
        ("CMD", "CMD"),
        ("CLK", "CLK"),
        ("CK", "CLK"),
        ("CD", "CD"),
        ("DET", "CD"),
        ("WP", "WP"),
    ];
    let kind = InterfaceKind::Sd;
    let at = prefix(words, &NAMES)?;
    let data = |word: &String| data_line(word, &["D", "DAT", "DATA"]);
    match words.iter().position(|w| data(w).is_some()) {
        Some(i) => {
            let signal = format!("D{}", data(&words[i])?);
            Some(Word::from(kind, signal, words, &[(i, String::new())]))
        }
        None => take(kind, words, LINES, Some(at)),
    }
}

/// Whether a word is a pin of a DRAM: `DQ3`, `BA0`, `CKE`. `ZQ` is none, it goes to a resistor only.
pub(super) fn is_dram_word(word: &str) -> bool {
    const NUMBERED: [&str; 5] = ["D", "DQ", "A", "BA", "BG"];
    const LINES: [&str; 34] = [
        "DQS", "DQSN", "DQSP", "LDQS", "UDQS", "LDQSN", "UDQSN", "DM", "DQM", "LDM", "UDM", "LDQM",
        "UDQM", "CK", "CKN", "CKP", "CLK", "CLKN", "CLKP", "CKE", "CS", "CSN", "NCS", "RAS",
        "RASN", "CAS", "CASN", "WE", "WEN", "ODT", "RESET", "RESETN", "RSTN", "ACT",
    ];
    let (stem, digits) = stem(word);
    LINES.contains(&stem) || NUMBERED.contains(&stem) && !digits.is_empty()
}

fn dram(words: &[String]) -> Option<Word> {
    let is_name = |w: &String| {
        ["DDR", "LPDDR", "SDRAM", "DRAM", "SDR"].contains(&stem(w).0)
            || w.starts_with("DDR") && w[3..].starts_with(|c: char| c.is_ascii_digit())
    };
    let name = words.iter().position(is_name)?;
    let mut others = (0..words.len()).filter(|i| *i != name);
    let at = others.find(|i| is_dram_word(&words[*i]))?;
    let used = [(at, String::new())];
    Some(Word::from(InterfaceKind::Ddr, &words[at], words, &used))
}

/// The words of SPI that mean something else without it: `SPI1_CLK`
fn spi(words: &[String]) -> Option<Word> {
    const LINES: &Table = &[
        ("CLK", "SCK"),
        ("CK", "SCK"),
        ("SI", "MOSI"),
        ("SO", "MISO"),
        ("CE", "CS"),
        ("DI", DATA),
        ("DO", DATA),
        ("SIO", DATA),
        ("SDIO", DATA),
        ("DATA", DATA),
    ];
    let at = prefix(words, &["SPI"])?;
    take(InterfaceKind::Spi, words, LINES, Some(at))
}

/// The lines beside the data of a UART
fn handshake(words: &[String]) -> Option<Word> {
    const LINES: &Table = &[
        ("RTS", "RTS"),
        ("NRTS", "RTS"),
        ("CTS", "CTS"),
        ("NCTS", "CTS"),
    ];
    const DIRECTION: &Table = &[("DE", "DE"), ("RE", "RE"), ("NRE", "RE")];
    let kind = InterfaceKind::Uart;
    if let Some(word) = take(kind, words, LINES, None) {
        return Some(word);
    }
    let port = prefix(words, &["UART", "USART", "LPUART"]);
    let at = port.or_else(|| words.iter().position(|w| is_rs485(w)))?;
    take(kind, words, DIRECTION, Some(at))
}

/// SPI, UART and USB under their usual names
fn plain(name: &str, words: &[String]) -> Option<Word> {
    let signals = name_signals(name);
    let [signal] = signals[..] else {
        return None;
    };
    let digits = |w: &str| w.chars().filter(char::is_ascii_digit).collect::<String>();
    let used = |is: &dyn Fn(&str) -> bool| -> Vec<(usize, String)> {
        let taken = words.iter().enumerate().filter(|(_, w)| is(w));
        taken.map(|(i, w)| (i, digits(w))).collect()
    };
    let named = |w: &str| !name_signals(w).is_empty();
    match signal.interface() {
        Interface::I2c | Interface::Can => None,
        // `TX1_P`: a lane of USB-C or of another pair, no UART
        Interface::Uart if words.iter().any(|w| matches!(w.as_str(), "P" | "N")) => {
            lane(InterfaceKind::HighSpeed, words)
        }
        Interface::Uart => {
            let lines = uart_words(name);
            if lines.iter().any(|line| *line != lines[0]) {
                return None;
            }
            let used = used(&|w| uart_pin(w).is_some());
            Some(Word::from(InterfaceKind::Uart, signal.name(), words, &used))
        }
        Interface::Usb => {
            let half = |w: &str| matches!(stem(w).0, "D" | "P" | "N" | "M" | "DP" | "DM" | "DN");
            let used = used(&|w| half(w) || named(w));
            Some(Word::from(InterfaceKind::Usb, signal.name(), words, &used))
        }
        Interface::Spi => {
            let text = match signal {
                Signal::SpiData => DATA,
                signal => signal.name(),
            };
            Some(Word::from(InterfaceKind::Spi, text, words, &used(&named)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tell_the_signal_and_the_port() {
        use InterfaceKind::*;
        for (name, kind, signal, port) in [
            ("SPI1_SCK", Spi, "SCK", "SPI1"),
            ("SPI2_CLK", Spi, "SCK", "SPI2"),
            ("FLASH_~{CS}", Spi, "CS", "FLASH"),
            ("QUADSPI_BK1_IO3", Qspi, "IO3", "QUADSPI"),
            ("~{QSPI_SS}", Qspi, "CS", "QSPI"),
            ("TXD1", Uart, "TX", "1"),
            ("USART1_TX", Uart, "TX", "USART1"),
            ("UART1_~{RTS}", Uart, "RTS", "UART1"),
            ("RS485_A", Rs485, "A", "RS485"),
            ("CAN1_H", Can, "CAN_H", "CAN1"),
            ("CANL2", Can, "CAN_L", "2"),
            ("FDCAN2_RX", Can, "RX", "FDCAN2"),
            ("LIN1_BUS", Lin, "LIN", "LIN1"),
            ("1-WIRE", OneWire, "DQ", "1_WIRE"),
            ("I2S2_WS", I2s, "LRCLK", "I2S2"),
            ("I2S2_CK", I2s, "BCLK", "I2S2"),
            ("SAI1_SD_A", I2s, "SD", "SAI1_A"),
            ("USB_D+", Usb, "D+", "USB"),
            ("USB_OTG_FS_DM", Usb, "D-", "USB_OTG_FS"),
            ("SWDIO", Debug, "SWDIO", ""),
            ("PB6/SWDIO/TMS", Debug, "SWDIO/TMS", ""),
            ("TCK_2", Debug, "TCK", "2"),
            ("SDMMC1_D0", Sd, "D0", "SDMMC1"),
            ("EMMC_CK", Sd, "CLK", "EMMC"),
            ("ETH_MDC", Mdio, "MDC", "ETH"),
            ("ETH_RMII_REF_CLK", Rmii, "REF_CLK", "ETH"),
            ("ETH_TX_EN", Rmii, "TX_EN", "ETH"),
            ("RMII_CRS_DV", Rmii, "CRS_DV", "RMII"),
            ("RGMII1_TXD3", Rmii, "TXD3", "RGMII1"),
            ("DSI_D0P", Mipi, "D0+", "DSI"),
            ("CSI0_CLK_N", Mipi, "CLK-", "CSI0"),
            ("DDR_DQS0", Ddr, "DQS0", "DDR"),
            ("DDR3_A12", Ddr, "A12", "DDR3"),
            ("PCIE_TX0_P", HighSpeed, "TX0+", "PCIE"),
            ("TX1_P", HighSpeed, "TX1+", ""),
        ] {
            let word = read(name);
            let told = word.map(|w| (w.kind, w.signal, w.port));
            let expected = Some((kind, signal.to_owned(), port.to_owned()));
            assert_eq!(told, expected, "{name}");
        }
    }

    #[test]
    fn other_names_tell_nothing() {
        for name in [
            "PA2/USART2_TX/SPI1_SCK",
            "PA2",
            "I2C1_SCL",
            "SCL/SCK",
            "MCU_TX_GPS_RX",
            "LIN",
            "DDR_VREF",
            "ETH_RST",
            "SD_EN",
            "A",
            "",
        ] {
            assert_eq!(read(name), None, "{name}");
        }
    }
}
