//! What the pins of the board's MCUs can do (NET-12): every STM32 from `data/stm32_pins.txt`, written by
//! `proto/stm32_pins`, whose README has the format, and the RP2350 from `data/rp2350_pins.txt`.
//!
//! A part is matched by its part numbers: the Mpn fields, else the Value, else the symbol's name, the first of them
//! that names a package. A name may leave characters open (`STM32G0B1C_B-C-E_Tx`, `STM32H743VITx`) or stop early
//! (`STM32G0B1`); a pin then has data only when every chip that fits gives the same. With the package known, the pin
//! number must carry the GPIO the symbol names there, else the pin has no data.
//!
//! What a pin does at reset, before firmware runs, is a role of its own ([`ResetRole`]): the reset input, a boot
//! pin, the debug port. Dedicated pins (`NRST`, `BOOT0`) have one too, where the package is known.
//!
//! The signals are named as the vendor's data names them. Not in it, so never listed: an STM32's trace pins, and the
//! alternate function number of an STM32F1's signals. On an RP2350 the signal `IO` of
//! `PIO0` to `PIO2` stands for any function a PIO program gives the pin.

use crate::mpn::mpns;
use erc_model::part_data::{McuPin, McuPins, OtherPin, OtherPinout, PeripheralSignal, ResetRole};
use erc_model::{PartId, View};
use std::collections::{BTreeMap, BTreeSet};
use std::str::Split;

/// The embedded data files
const DATA: [&str; 2] = [
    include_str!("../data/stm32_pins.txt"),
    include_str!("../data/rp2350_pins.txt"),
];

/// What the part numbers in the data start with
const PREFIXES: [&str; 3] = ["STM32", "RP2350", "RP2354"];

/// The shortest start of an STM32 part number that names a chip line (`STM32G0B1`)
const STM32_LINE_LEN: usize = 9;

/// The GPIOs, packages and signals of a chip family
#[derive(Default)]
struct Family<'a> {
    packages: Vec<Package<'a>>,
    /// By GPIO: the pin tables it has these roles and signals in (`1-4,7`), and the roles and signals
    pins: BTreeMap<&'a str, Vec<(&'a str, &'a str)>>,
}

/// One pinout and the part numbers that have it
struct Package<'a> {
    /// Part number (`STM32G0B1CETx`) and its pin table
    numbers: Vec<(&'a str, u16)>,
    /// `1:PC13 2:PC14 33:PA9+PA11`
    positions: &'a str,
}

/// The families of a data file
fn parse(text: &str) -> Vec<Family<'_>> {
    let mut families: Vec<Family> = Vec::new();
    for line in text.lines() {
        let Some((kind, rest)) = line.split_once(' ') else {
            continue;
        };
        if kind == "family" {
            families.push(Family::default());
            continue;
        }
        let Some(family) = families.last_mut() else {
            continue;
        };
        match kind {
            "package" => family.packages.extend(Package::read(rest)),
            "pin" => {
                let mut words = rest.splitn(3, ' ');
                if let (Some(gpio), Some(tables)) = (words.next(), words.next()) {
                    let signals = words.next().unwrap_or_default();
                    family.pins.entry(gpio).or_default().push((tables, signals));
                }
            }
            _ => {}
        }
    }
    families
}

impl<'a> Package<'a> {
    /// `LQFP48 STM32G0B1CBTx@17 STM32G0B1CCTx@17 = 1:PC13 2:PC14`
    fn read(text: &'a str) -> Option<Package<'a>> {
        let (head, positions) = text.split_once(" = ")?;
        let numbers = head
            .split(' ')
            .skip(1)
            .map(|word| {
                let (number, table) = word.split_once('@')?;
                Some((number, table.parse().ok()?))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Package { numbers, positions })
    }
}

impl Family<'_> {
    /// The roles and signals of a GPIO in a pin table; `None` when the table does not have it
    fn functions(&self, gpio: &str, table: u16) -> Option<Split<'_, char>> {
        let variants = self.pins.get(gpio)?;
        let (_, functions) = variants.iter().find(|(tables, _)| lists(tables, table))?;
        Some(functions.split(' '))
    }

    /// What a GPIO in a pin table does at reset; `None` when the table does not have it
    fn roles(&self, gpio: &str, table: u16) -> Option<BTreeSet<ResetRole>> {
        Some(self.functions(gpio, table)?.filter_map(role).collect())
    }

    /// The signals of a GPIO in a pin table; `None` when the table does not have it
    fn signals(&self, gpio: &str, table: u16) -> Option<BTreeSet<PeripheralSignal>> {
        let of = |gpio: &str| Some(self.functions(gpio, table)?.filter_map(signal));
        let mut out: BTreeSet<PeripheralSignal> = of(gpio)?.collect();
        // The analog pad PC2_C of an STM32H7 reaches PC2 and its signals through a switch inside the chip
        if let Some(digital) = gpio.strip_suffix("_C").and_then(of) {
            out.extend(digital);
        }
        Some(out)
    }
}

/// Whether a list of ranges (`1-4,7`) has a number
fn lists(ranges: &str, number: u16) -> bool {
    ranges.split(',').any(|range| {
        let (first, last) = range.split_once('-').unwrap_or((range, range));
        first.parse::<u16>().is_ok_and(|a| a <= number)
            && last.parse::<u16>().is_ok_and(|b| number <= b)
    })
}

/// A role at reset as the data writes it
fn role(text: &str) -> Option<ResetRole> {
    Some(match text {
        "NRST" => ResetRole::Reset,
        "BOOT0" => ResetRole::Boot0,
        "BOOT0-IGNORED" => ResetRole::Boot0Ignored,
        "BOOT-LOW" => ResetRole::BootLow,
        "SWDIO" => ResetRole::Swdio,
        "SWCLK" => ResetRole::Swclk,
        "JTDI" => ResetRole::Jtdi,
        "JTDO" => ResetRole::Jtdo,
        "JTRST" => ResetRole::Jtrst,
        _ => return None,
    })
}

/// Whether a symbol's pin name can be a dedicated pin with this role: `~{RESET}` and `RUN` a reset, `QSPI_SS` the
/// boot pin of an RP2350
fn names_role(name: &str, role: ResetRole) -> bool {
    let words: &[&str] = match role {
        ResetRole::Reset => &["RST", "RESET", "RUN"],
        ResetRole::Boot0 | ResetRole::Boot0Ignored => &["BOOT"],
        ResetRole::BootLow => &["SS", "CS"],
        ResetRole::Swdio => &["SWD", "TMS"],
        ResetRole::Swclk => &["SWCLK", "SWCK", "TCK"],
        ResetRole::Jtdi => &["TDI"],
        ResetRole::Jtdo => &["TDO"],
        ResetRole::Jtrst => &["TRST"],
    };
    let name = name.to_ascii_uppercase();
    words.iter().any(|w| name.contains(w))
}

/// `USART1.TX:7`
fn signal(text: &str) -> Option<PeripheralSignal> {
    let (peripheral, rest) = text.split_once('.')?;
    let (signal, af) = match rest.split_once(':') {
        Some((signal, af)) => (signal, Some(af.parse().ok()?)),
        None => (rest, None),
    };
    Some(PeripheralSignal {
        peripheral: peripheral.to_owned(),
        signal: signal.to_owned(),
        af,
    })
}

/// One character of a part number as a part names it
#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    /// `x`
    Any,
    /// One of these, upper case
    Of(String),
}

impl Slot {
    /// Whether it can be this character of a part number of the data, whose `x` is any temperature range
    fn fits(&self, c: char) -> bool {
        match self {
            Slot::Any => true,
            Slot::Of(chars) => c == 'x' || chars.contains(c),
        }
    }

    fn is(&self, c: char) -> bool {
        matches!(self, Slot::Of(chars) if chars.chars().eq([c]))
    }
}

/// The part number a text starts with, when it is one the data may have. `_B-C-E_` is one character with three
/// choices, as KiCad names a symbol for several flash sizes; the number ends at any other character that is no
/// letter or digit, and before two or more `x` at its end.
fn part_number(text: &str) -> Option<Vec<Slot>> {
    let text = text.trim();
    let known = PREFIXES.iter().any(|p| {
        text.get(..p.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(p))
    });
    if !known {
        return None;
    }
    let mut slots = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some((chars, after)) = choices(rest) {
            slots.push(Slot::Of(chars));
            rest = after;
            continue;
        }
        if !c.is_ascii_alphanumeric() {
            break;
        }
        slots.push(match c {
            'x' => Slot::Any,
            _ => Slot::Of(c.to_ascii_uppercase().to_string()),
        });
        rest = &rest[c.len_utf8()..];
    }
    let open = slots.iter().rev().take_while(|s| **s == Slot::Any).count();
    if open > 1 {
        slots.truncate(slots.len() - open);
    }
    Some(slots)
}

/// The characters of `_B-C-E_` at the start of a text, and the text after it
fn choices(text: &str) -> Option<(String, &str)> {
    let (list, after) = text.strip_prefix('_')?.split_once('_')?;
    let mut chars = String::new();
    for choice in list.split('-') {
        let mut one = choice.chars();
        match (one.next(), one.next()) {
            (Some(c), None) if c.is_ascii_alphanumeric() => chars.push(c.to_ascii_uppercase()),
            _ => return None,
        }
    }
    (chars.len() > 1).then_some((chars, after))
}

/// How far a part's name says which part number it is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    /// The chip line or more, not the package
    Line,
    /// The package too
    Package,
}

/// How a part's name fits a part number of the data. An STM32's ends in the package, the temperature range `x` and
/// options that change the pinout (`STM32G0B1CETxN`); `TR` after it is the packing. An RP2350's ends in the package
/// (`RP2350A`), and the stepping after it changes no pin.
fn fit(number: &str, name: &[Slot]) -> Option<Fit> {
    let same = |name: &[Slot]| name.iter().zip(number.chars()).all(|(s, c)| s.fits(c));
    let Some(range) = number.find('x') else {
        let fit = if name.len() < number.len() {
            Fit::Line
        } else {
            Fit::Package
        };
        return same(name).then_some(fit);
    };
    if name.len() <= range {
        return (name.len() >= STM32_LINE_LEN && same(name)).then_some(Fit::Line);
    }
    let name = match name {
        [number @ .., t, r] if number.len() > range && t.is('T') && r.is('R') => number,
        _ => name,
    };
    (name.len() == number.len() && same(name)).then_some(Fit::Package)
}

/// A chip a part may be
#[derive(Clone, Copy)]
struct Candidate<'a> {
    family: &'a Family<'a>,
    table: u16,
    /// The GPIOs by pin number, when the package is known
    positions: Option<&'a str>,
}

/// The chips a name fits
fn candidates<'a>(families: &'a [Family<'a>], name: &[Slot]) -> Vec<Candidate<'a>> {
    let mut out: Vec<Candidate> = Vec::new();
    for family in families {
        for package in &family.packages {
            let mut seen = BTreeSet::new();
            for (number, table) in &package.numbers {
                let Some(fit) = fit(number, name) else {
                    continue;
                };
                if seen.insert(*table) {
                    out.push(Candidate {
                        family,
                        table: *table,
                        positions: (fit == Fit::Package).then_some(package.positions),
                    });
                }
            }
        }
    }
    out
}

/// The part numbers that may name a part, by source: its MPN fields, its Value, its symbol's name
type Names = [Vec<Vec<Slot>>; 3];

/// The [`Names`] of a part in the view
fn names(view: View, part: PartId) -> Names {
    let lib_id = view.board.part(part).lib_id.as_str();
    let symbol = lib_id.rsplit_once(':').map_or(lib_id, |(_, name)| name);
    [
        mpns(view, part)
            .into_iter()
            .filter_map(|(_, mpn)| part_number(mpn))
            .collect(),
        view.value_text(part)
            .and_then(part_number)
            .into_iter()
            .collect(),
        part_number(symbol).into_iter().collect(),
    ]
}

/// The chips a part may be, from the first source that names a package, else the first that names a chip line. All
/// MPN fields count: a part that may be bought as either must work as both.
fn chips<'a>(families: &'a [Family<'a>], names: &Names) -> Vec<Candidate<'a>> {
    let found = names.each_ref().map(|names| {
        names
            .iter()
            .flat_map(|name| candidates(families, name))
            .collect::<Vec<_>>()
    });
    for chips in &found {
        let packaged: Vec<Candidate> = chips
            .iter()
            .copied()
            .filter(|c| c.positions.is_some())
            .collect();
        if !packaged.is_empty() {
            return packaged;
        }
    }
    found
        .into_iter()
        .find(|c| !c.is_empty())
        .unwrap_or_default()
}

/// The GPIO a symbol's pin name starts with: `PA9` of `PA9`, `PA9/PA11` and `PA9-DBC`, `PC2_C`, `GPIO26` of
/// `GPIO26_ADC0`
fn gpio_name(name: &str) -> Option<&str> {
    let name = name.trim();
    let port = if name.starts_with("GPIO") {
        4
    } else if matches!(name.as_bytes(), [b'P', b'A'..=b'Z', ..]) {
        2
    } else {
        return None;
    };
    let digits = name[port..].bytes().take_while(u8::is_ascii_digit).count();
    let ends = |end: usize| !name[end..].starts_with(|c: char| c.is_ascii_alphanumeric());
    let mut end = port + digits;
    if name[end..].starts_with("_C") && ends(end + 2) {
        end += 2;
    }
    (digits > 0 && ends(end)).then(|| &name[..end])
}

/// The GPIOs at a pin number of a package: several where the package bonds them to one pin, or where the firmware
/// chooses between them (PA11 and PA9 of an STM32G0)
fn at<'a>(positions: &'a str, number: &str) -> Option<&'a str> {
    positions
        .split(' ')
        .filter_map(|p| p.split_once(':'))
        .find(|(n, _)| *n == number)
        .map(|(_, gpios)| gpios)
}

/// What `of` says of a pin on every chip the part may be, by the chip's family, the GPIO and the pin table: `None`
/// when they differ, or when a known package has another GPIO at the pin number. A chip of an unknown package that
/// lacks the GPIO is not the part, so it is passed over.
fn agreed<T: Ord>(
    chips: &[Candidate],
    gpio: &str,
    number: &str,
    of: impl Fn(&Family, &str, u16) -> Option<BTreeSet<T>>,
) -> Option<BTreeSet<T>> {
    let mut agreed: Option<BTreeSet<T>> = None;
    for chip in chips {
        let found: BTreeSet<T> = match chip.positions {
            Some(positions) => {
                let gpios = at(positions, number)?;
                if !gpios.split('+').any(|g| g == gpio) {
                    return None;
                }
                gpios
                    .split('+')
                    .filter_map(|g| of(chip.family, g, chip.table))
                    .flatten()
                    .collect()
            }
            None => match of(chip.family, gpio, chip.table) {
                Some(found) => found,
                None => continue,
            },
        };
        match &agreed {
            Some(a) if *a != found => return None,
            Some(_) => {}
            None => agreed = Some(found),
        }
    }
    agreed
}

/// The signals a pin can carry on every chip the part may be
fn signals(chips: &[Candidate], gpio: &str, number: &str) -> Option<BTreeSet<PeripheralSignal>> {
    agreed(chips, gpio, number, |family, gpio, table| {
        family.signals(gpio, table)
    })
}

/// What a GPIO does at reset on every chip the part may be
fn gpio_roles(chips: &[Candidate], gpio: &str, number: &str) -> Option<BTreeSet<ResetRole>> {
    agreed(chips, gpio, number, |family, gpio, table| {
        family.roles(gpio, table)
    })
}

/// What a dedicated pin does at reset, when every chip the part may be has the role at the pin number and the
/// symbol's name for the pin fits it
fn dedicated_role(chips: &[Candidate], name: &str, number: &str) -> Option<ResetRole> {
    let mut roles = chips
        .iter()
        .map(|chip| at(chip.positions?, number)?.split('+').find_map(role));
    let first = roles.next()??;
    (names_role(name, first) && roles.all(|r| r == Some(first))).then_some(first)
}

/// Words in a pin's name that say it is a supply on some package
const SUPPLY_WORDS: [&str; 5] = ["VSS", "VDD", "VBAT", "VREF", "GND"];

/// The pins of `part` that are something else on the chips a part number fits than the GPIO the symbol names. A name
/// with a supply beside the GPIO (`PC6/VSS`) covers a package that has no GPIO there.
fn other_pins(view: View, part: PartId, chips: &[Candidate]) -> Vec<OtherPin> {
    let port = |gpio: &str| gpio.trim_end_matches("_C").to_owned();
    let mut out = Vec::new();
    for id in &view.board.part(part).pins {
        let pin = view.board.pin(*id);
        let Some(gpio) = gpio_name(&pin.name) else {
            continue;
        };
        let has: Vec<Option<&str>> = chips
            .iter()
            .filter_map(|chip| chip.positions)
            .map(|positions| at(positions, &pin.number))
            .collect();
        let named = has
            .iter()
            .flatten()
            .any(|gpios| gpios.split('+').any(|g| port(g) == port(gpio)));
        let Some(first) = has.first().filter(|_| !named) else {
            continue;
        };
        if first.is_none() && SUPPLY_WORDS.iter().any(|w| pin.name.contains(w)) {
            continue;
        }
        out.push(OtherPin {
            pin: *id,
            has: first.map(str::to_owned),
        });
    }
    out
}

/// The part numbers of `part` whose package has another pinout than its symbol: of the MPN fields, or of the Value
/// when no field names an MCU
fn other_pinouts(families: &[Family], view: View, part: PartId) -> Vec<OtherPinout> {
    let known = |text: &&str| part_number(text).is_some();
    let mut numbers: Vec<&str> = mpns(view, part)
        .into_iter()
        .map(|(_, mpn)| mpn)
        .filter(known)
        .collect();
    if numbers.is_empty() {
        numbers.extend(view.value_text(part).filter(known));
    }
    numbers
        .into_iter()
        .filter_map(|number| {
            let chips = candidates(families, &part_number(number)?);
            let pins = other_pins(view, part, &chips);
            (!pins.is_empty()).then(|| OtherPinout {
                part,
                number: number.to_owned(),
                pins,
            })
        })
        .collect()
}

/// The pins of the board's fitted MCUs the vendor data covers (NET-12)
pub fn mcu_pins(view: View) -> McuPins {
    let named: Vec<(PartId, Names)> = view
        .fitted_components()
        .map(|part| (part, names(view, part)))
        .filter(|(_, names)| names.iter().any(|n| !n.is_empty()))
        .collect();
    let mut out = McuPins::default();
    if named.is_empty() {
        return out;
    }
    let families: Vec<Family> = DATA.into_iter().flat_map(parse).collect();
    for (part, names) in named {
        out.other_pinouts
            .extend(other_pinouts(&families, view, part));
        let chips = chips(&families, &names);
        for id in &view.board.part(part).pins {
            let pin = view.board.pin(*id);
            let Some(gpio) = gpio_name(&pin.name) else {
                if let Some(role) = dedicated_role(&chips, &pin.name, &pin.number) {
                    out.reset_roles.insert(*id, vec![role]);
                }
                continue;
            };
            if let Some(roles) = gpio_roles(&chips, gpio, &pin.number)
                && !roles.is_empty()
            {
                out.reset_roles.insert(*id, roles.into_iter().collect());
            }
            if let Some(signals) = signals(&chips, gpio, &pin.number) {
                out.pins.insert(
                    *id,
                    McuPin {
                        gpio: gpio.to_owned(),
                        signals: signals.into_iter().collect(),
                    },
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::{Board, ImportOptions, MemFiles};
    use std::path::Path;

    fn families() -> Vec<Family<'static>> {
        DATA.into_iter().flat_map(parse).collect()
    }

    /// The part numbers of the data a name fits, and whether it names their package
    fn fitting(name: &str) -> Vec<(&'static str, bool)> {
        let Some(name) = part_number(name) else {
            return Vec::new();
        };
        let mut out: Vec<(&str, bool)> = families()
            .iter()
            .flat_map(|f| &f.packages)
            .flat_map(|p| &p.numbers)
            .filter_map(|(number, _)| Some((*number, fit(number, &name)? == Fit::Package)))
            .collect();
        out.sort_unstable();
        out
    }

    fn board(file: &str) -> Board {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../test_schematics/sources")
            .join(file);
        let text = std::fs::read_to_string(path).unwrap();
        let files = MemFiles::default().with(file, text.as_str());
        let imported = erc_kicad::project::read(&files, file, &ImportOptions::default()).unwrap();
        imported.design.boards.into_iter().next().unwrap()
    }

    /// GPIO and signals (`USART1.TX:1`) of the pins of a part with data, by pin number
    fn pins_of(board: &Board, designator: &str) -> BTreeMap<String, (String, Vec<String>)> {
        let part = board.part_by_designator(designator).unwrap();
        let text = |s: &PeripheralSignal| match s.af {
            Some(af) => format!("{}.{}:{af}", s.peripheral, s.signal),
            None => format!("{}.{}", s.peripheral, s.signal),
        };
        mcu_pins(board.view(None))
            .pins
            .iter()
            .filter(|(id, _)| board.pin(**id).part == part)
            .map(|(id, pin)| {
                let signals = pin.signals.iter().map(text).collect();
                (board.pin(*id).number.clone(), (pin.gpio.clone(), signals))
            })
            .collect()
    }

    #[test]
    fn every_line_of_the_data_reads() {
        for text in DATA {
            let families = parse(text);
            let count = |kind: &str| text.lines().filter(|l| l.starts_with(kind)).count();
            assert_eq!(families.len(), count("family "));
            assert_eq!(
                families.iter().map(|f| f.packages.len()).sum::<usize>(),
                count("package ")
            );
            assert_eq!(
                families
                    .iter()
                    .flat_map(|f| f.pins.values())
                    .map(Vec::len)
                    .sum::<usize>(),
                count("pin ")
            );
            for family in &families {
                for (_, signals) in family.pins.values().flatten() {
                    for word in signals.split(' ').filter(|w| !w.is_empty()) {
                        assert!(signal(word).is_some() || role(word).is_some(), "{word}");
                    }
                }
                for package in &family.packages {
                    for gpios in package.positions.split(' ').filter(|p| !p.is_empty()) {
                        let (_, gpios) = gpios.split_once(':').unwrap();
                        for (gpio, (number, table)) in gpios
                            .split('+')
                            .filter(|g| role(g).is_none())
                            .flat_map(|g| package.numbers.iter().map(move |n| (g, n)))
                        {
                            assert_eq!(gpio_name(gpio), Some(gpio));
                            assert!(family.signals(gpio, *table).is_some(), "{number} {gpio}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn table_lists() {
        assert!(lists("1-4,7", 1) && lists("1-4,7", 4) && lists("1-4,7", 7));
        assert!(!lists("1-4,7", 5) && !lists("11", 1));
    }

    #[test]
    fn part_numbers_name_chips() {
        for (name, number) in [
            ("STM32G0B1CBT6", "STM32G0B1CBTx"),
            ("STM32G0B1CET6TR", "STM32G0B1CETx"),
            ("STM32G0B1CET6N", "STM32G0B1CETxN"),
            ("STM32H743VITx", "STM32H743VITx"),
            ("stm32f103c8t6 (LQFP48)", "STM32F103C8Tx"),
            ("RP2350A0A2", "RP2350A"),
        ] {
            assert_eq!(fitting(name), [(number, true)], "{name}");
        }
        assert_eq!(
            fitting("STM32G0B1C_B-C-E_Tx"),
            [
                ("STM32G0B1CBTx", true),
                ("STM32G0B1CCTx", true),
                ("STM32G0B1CETx", true),
            ]
        );
        assert_eq!(fitting("RP2350").len(), 2);
        let line = fitting("STM32G0B1Cxxx");
        assert!(!line.is_empty() && line.iter().all(|(_, package)| !package));
        assert_eq!(line, fitting("STM32G0B1C"));
        for name in ["STM32", "STM32G0 FT pin", "STM32G0_FT_PIN", "RP2040", "MCU"] {
            assert!(fitting(name).is_empty(), "{name}");
        }
    }

    #[test]
    fn gpio_names() {
        for (name, gpio) in [
            ("PA9", "PA9"),
            ("PA9/PA11", "PA9"),
            ("PF2-NRST", "PF2"),
            ("PB4(NJTRST)", "PB4"),
            ("PC2_C", "PC2_C"),
            ("GPIO26_ADC0", "GPIO26"),
        ] {
            assert_eq!(gpio_name(name), Some(gpio), "{name}");
        }
        for name in ["PG", "PA", "VDD", "PDR_ON", "PA0x", "GPIO", ""] {
            assert_eq!(gpio_name(name), None, "{name}");
        }
    }

    #[test]
    fn signals_of_a_pin() {
        let families = families();
        let has = |name: &str, gpio: &str, number: &str, peripheral: &str, signal: &str| {
            let chips = candidates(&families, &part_number(name).unwrap());
            signals(&chips, gpio, number).map(|s| {
                s.iter()
                    .any(|s| s.peripheral == peripheral && s.signal == signal)
            })
        };
        // Pin 33 carries PA11, or PA9 when the firmware remaps it
        assert_eq!(has("STM32G0B1CET6", "PA11", "33", "USB", "DM"), Some(true));
        assert_eq!(
            has("STM32G0B1CET6", "PA11", "33", "USART1", "TX"),
            Some(true)
        );
        // Pin 31 is PC7, on the N variant VDDIO2
        assert_eq!(has("STM32G0B1CET6", "PC7", "31", "TIM3", "CH2"), Some(true));
        assert_eq!(has("STM32G0B1CET6N", "PC7", "31", "TIM3", "CH2"), None);
        // PC2_C has the ADC inputs of its own and reaches PC2 through a switch
        assert_eq!(
            has("STM32H743VIT6", "PC2_C", "17", "SPI2", "MISO"),
            Some(true)
        );
        assert_eq!(
            has("STM32H743VIT6", "PC2_C", "17", "ADC3", "INP0"),
            Some(true)
        );
        // The ADC inputs of an RP2350 are on other GPIOs in its two packages
        assert_eq!(has("RP2350A", "GPIO26", "40", "ADC", "IN0"), Some(true));
        assert_eq!(has("RP2350B", "GPIO26", "27", "ADC", "IN0"), Some(false));
        assert_eq!(has("RP2350", "GPIO26", "40", "ADC", "IN0"), None);
        assert_eq!(has("RP2350", "GPIO0", "2", "UART0", "TX"), Some(true));
    }

    #[test]
    fn stm32_on_a_schematic() {
        let pins = pins_of(&board("i2c-1_no_pull_ups.kicad_sch"), "U201");
        assert_eq!(pins.len(), 15);
        let (gpio, signals) = &pins["17"];
        assert_eq!(gpio, "PA9");
        assert_eq!(signals, &["I2C1.SCL:4", "TIM1.CH2:2", "USART1.TX:1"]);
        // SWDIO is a role at reset, not a signal
        assert_eq!(pins["19"], ("PA13".to_owned(), Vec::new()));
    }

    #[test]
    fn roles_at_reset() {
        use ResetRole::*;
        let families = families();
        let gpio = |name: &str, gpio: &str, number: &str| {
            let chips = candidates(&families, &part_number(name).unwrap());
            gpio_roles(&chips, gpio, number).map(|r| r.into_iter().collect::<Vec<_>>())
        };
        assert_eq!(gpio("STM32G0B1CET6", "PF2", "10"), Some(vec![Reset]));
        assert_eq!(
            gpio("STM32G0B1CET6", "PA14", "36"),
            Some(vec![Boot0Ignored, Swclk])
        );
        assert_eq!(gpio("STM32G0B1CET6", "PA0", "11"), Some(Vec::new()));
        assert_eq!(gpio("STM32G474RET6", "PB8", "61"), Some(vec![Boot0]));
        assert_eq!(gpio("STM32G474RET6", "PB4", "57"), Some(vec![Jtrst]));
        // Without a package the GPIO decides
        assert_eq!(gpio("STM32G474", "PG10", "?"), Some(vec![Reset]));
        let pin = |chip: &str, name: &str, number: &str| {
            let chips = candidates(&families, &part_number(chip).unwrap());
            dedicated_role(&chips, name, number)
        };
        assert_eq!(pin("STM32H743VIT6", "NRST", "14"), Some(Reset));
        assert_eq!(pin("STM32H743VIT6", "BOOT0", "94"), Some(Boot0));
        assert_eq!(pin("STM32H743VIT6", "VDD", "94"), None);
        assert_eq!(pin("STM32H743VIT6", "NRST", "15"), None);
        assert_eq!(pin("STM32H743", "BOOT0", "94"), None);
        assert_eq!(pin("RP2350A", "RUN", "26"), Some(Reset));
        assert_eq!(pin("RP2350B", "~{QSPI_SS}", "75"), Some(BootLow));
    }

    #[test]
    fn a_pin_at_another_position_has_no_data() {
        // The symbol numbers its two pins 1 and 2, the package 10 and 11
        assert!(pins_of(&board("clk-5_internal_pull.kicad_sch"), "U1").is_empty());
    }

    #[test]
    fn without_a_package_the_name_decides() {
        let pins = pins_of(&board("usb-20_dead_battery.kicad_sch"), "U1");
        assert_eq!(pins.len(), 4);
        let (gpio, signals) = &pins["5"];
        assert_eq!(gpio, "PA9");
        assert!(signals.iter().any(|s| s == "UCPD1.DBCC1"), "{signals:?}");
    }
}
