use super::context::Context;
use super::grammar::{Reading, read};
use super::pin_text::{PinText, Same, alternates, same_pin};
use super::*;
use crate::value::Values;
use erc_model::class::{LogicFamily, MemoryKind, RegulatorKind};
use erc_model::part_data::{McuPin, PartData, PeripheralSignal, PinData, PullSide};
use erc_model::{
    Board, EcadPinType, Facts, Field, Net, NetKind, Part, PartClass, PartFlags, PinInst,
    Provenance, SheetId, Value,
};

use EcadPinType as T;
use PinUse as U;

const BUCK: PartClass = PartClass::Regulator {
    kind: Some(RegulatorKind::Buck),
};
const BOOST: PartClass = PartClass::Regulator {
    kind: Some(RegulatorKind::Boost),
};
const LDO: PartClass = PartClass::Regulator {
    kind: Some(RegulatorKind::Ldo),
};
const FLASH: PartClass = PartClass::Memory {
    kind: Some(MemoryKind::Flash),
};
const EEPROM: PartClass = PartClass::Memory {
    kind: Some(MemoryKind::Eeprom),
};
const SRAM: PartClass = PartClass::Memory {
    kind: Some(MemoryKind::Sram),
};
const LOGIC: PartClass = PartClass::Logic {
    family: Some(LogicFamily::Lvc),
};
const FET: PartClass = PartClass::Mosfet { channel: None };
const BJT: PartClass = PartClass::Bjt { polarity: None };
const DIODE: PartClass = PartClass::Diode { kind: None };
const CAN: PartClass = PartClass::Transceiver { kind: None };

/// A pin's name and type, and the use expected
type Row = (&'static str, EcadPinType, Option<PinUse>);

fn readings(class: PartClass, symbol: &str, rows: &[Row]) -> Vec<Option<Reading>> {
    let pins: Vec<PinText> = rows
        .iter()
        .map(|(name, etype, _)| PinText {
            name,
            etype: Some(*etype),
            inverted: false,
        })
        .collect();
    let context = Context::of(class, symbol, &pins);
    pins.iter().map(|pin| read(pin, &context)).collect()
}

#[track_caller]
fn check(class: PartClass, symbol: &str, rows: &[Row]) {
    let read: Vec<_> = rows
        .iter()
        .zip(readings(class, symbol, rows))
        .map(|((name, ..), reading)| (*name, reading.map(|r| r.what)))
        .collect();
    let expected: Vec<_> = rows.iter().map(|(name, _, what)| (*name, *what)).collect();
    assert_eq!(read, expected, "{symbol} as {class:?}");
}

const fn en(active_low: bool) -> Option<PinUse> {
    Some(U::Enable { active_low })
}

const fn oe(active_low: bool) -> Option<PinUse> {
    Some(U::OutputEnable { active_low })
}

const fn reset(active_low: bool) -> Option<PinUse> {
    Some(U::Reset { active_low })
}

const fn standby(active_low: bool) -> Option<PinUse> {
    Some(U::Standby { active_low })
}

const CS_LOW: Option<PinUse> = Some(U::ChipSelect { active_low: true });
const WP_LOW: Option<PinUse> = Some(U::WriteProtect { active_low: true });
const HOLD_LOW: Option<PinUse> = Some(U::Hold { active_low: true });

#[test]
fn converters() {
    check(
        BUCK,
        "Buck",
        &[
            ("VIN", T::PowerIn, Some(U::Supply)),
            ("EN/UVLO", T::Input, en(false)),
            ("BOOT", T::Passive, Some(U::Bootstrap)),
            ("SW", T::Output, Some(U::SwitchNode)),
            ("VFB/VOUT", T::Input, Some(U::Feedback)),
            ("SS/TR", T::Input, Some(U::SoftStart)),
            ("RT/CLK", T::Input, Some(U::Setting)),
            ("COMP", T::Output, Some(U::Compensation)),
            ("MODE/SYNC", T::Input, Some(U::Mode)),
            ("PG", T::OpenCollector, Some(U::PowerGood)),
            ("VCC", T::PowerOut, Some(U::InternalSupply)),
            ("PGND", T::PowerIn, Some(U::Ground)),
            ("NC", T::NoConnect, Some(U::NoConnect)),
            ("EP", T::PowerIn, Some(U::ExposedPad)),
        ],
    );
    check(
        BUCK,
        "DualBuck",
        &[
            ("PVIN1", T::PowerIn, Some(U::Supply)),
            ("ENA", T::Input, en(false)),
            ("ENB", T::Input, en(false)),
            ("FBA", T::Input, Some(U::Feedback)),
            ("FBB", T::Input, Some(U::Feedback)),
            ("LXA", T::Passive, Some(U::SwitchNode)),
            ("LX2", T::Passive, Some(U::SwitchNode)),
            ("CBOOT", T::Passive, Some(U::Bootstrap)),
            ("BST2", T::Passive, Some(U::Bootstrap)),
            ("ILIM", T::Passive, Some(U::Setting)),
            // Behind the inductor the pin only watches the output
            ("VOUT", T::Input, Some(U::Sense)),
            ("CS", T::Input, Some(U::Sense)),
        ],
    );
    check(
        BOOST,
        "Boost",
        &[
            ("IN", T::PowerIn, Some(U::Supply)),
            ("~{SHDN}", T::Input, standby(true)),
            ("LX", T::Passive, Some(U::SwitchNode)),
            ("OUT", T::Passive, Some(U::PowerOutput)),
            ("RUN", T::Input, en(false)),
        ],
    );
    check(
        LDO,
        "LDO",
        &[
            ("IN", T::PowerIn, Some(U::Supply)),
            ("OUT", T::PowerOut, Some(U::PowerOutput)),
            ("ADJ", T::Input, Some(U::Feedback)),
            ("CE", T::Input, en(false)),
            ("~{FAULT}", T::OpenCollector, Some(U::Interrupt)),
            ("GND", T::PowerIn, Some(U::Ground)),
        ],
    );
    check(
        PartClass::LoadSwitch,
        "LoadSwitch",
        &[
            ("IN", T::PowerIn, Some(U::Supply)),
            ("ON", T::Input, en(false)),
            ("CT", T::Passive, Some(U::Setting)),
            ("OUT", T::PowerOut, Some(U::PowerOutput)),
        ],
    );
}

/// A converter whose symbol tells no class is one by its pins
#[test]
fn converter_by_its_pins() {
    check(
        PartClass::Ic,
        "TPS0000",
        &[
            ("VIN", T::PowerIn, Some(U::Supply)),
            ("SW", T::PowerOut, Some(U::SwitchNode)),
            ("SS", T::Passive, Some(U::SoftStart)),
            ("DIS", T::Input, en(true)),
        ],
    );
}

#[test]
fn mcu() {
    check(
        PartClass::Mcu,
        "STM32",
        &[
            ("PA9/USART1_TX", T::Bidirectional, Some(U::Gpio)),
            ("PA13", T::Bidirectional, Some(U::Gpio)),
            ("PF2-NRST", T::Bidirectional, reset(true)),
            ("NRST", T::Input, reset(true)),
            ("BOOT0", T::Input, Some(U::Strap)),
            // A strap only when an option bit says so
            ("PA14-BOOT0", T::Bidirectional, Some(U::Gpio)),
            ("PA11[PA9]", T::Bidirectional, Some(U::Gpio)),
            ("PA0_C", T::Bidirectional, Some(U::AnalogInput)),
            ("VCAP1", T::PowerOut, Some(U::InternalSupply)),
            ("VREF+", T::Input, Some(U::Reference)),
            ("VDDA", T::PowerIn, Some(U::Supply)),
            ("VBAT", T::PowerIn, Some(U::Supply)),
            ("VSSA", T::PowerIn, Some(U::Ground)),
            ("PDR_ON", T::Input, Some(U::Mode)),
        ],
    );
    check(
        PartClass::Mcu,
        "Other",
        &[
            ("RUN", T::Input, reset(true)),
            ("~{MCLR}", T::Input, reset(true)),
            ("CHIP_PU", T::Input, reset(true)),
            ("~{RESET}/PB5", T::Bidirectional, reset(true)),
            ("P0.18", T::Bidirectional, Some(U::Gpio)),
            ("GPIO26_ADC0", T::Bidirectional, Some(U::Gpio)),
            ("XIN", T::Input, Some(U::CrystalIn)),
            ("XOUT", T::Output, Some(U::CrystalOut)),
            ("USB_DP", T::Bidirectional, Some(U::Data)),
            ("SWCLK", T::Input, Some(U::Data)),
            ("QSPI_SD0", T::Bidirectional, Some(U::Data)),
        ],
    );
}

#[test]
fn memories() {
    check(
        FLASH,
        "Flash",
        &[
            ("~{CS}", T::Input, CS_LOW),
            ("CLK", T::Input, Some(U::Data)),
            ("DI/IO0", T::Bidirectional, Some(U::Data)),
            ("WP#/IO2", T::Bidirectional, WP_LOW),
            ("~{HOLD}/~{RESET}/IO3", T::Bidirectional, HOLD_LOW),
            ("VCC", T::PowerIn, Some(U::Supply)),
        ],
    );
    check(
        FLASH,
        "Unmarked",
        &[
            ("SS", T::Input, CS_LOW),
            ("SCK", T::Input, Some(U::Data)),
            ("WP", T::Input, WP_LOW),
        ],
    );
    check(
        EEPROM,
        "Eeprom",
        &[
            ("A0", T::Input, Some(U::Address)),
            ("A2", T::Input, Some(U::Address)),
            ("SDA", T::Bidirectional, Some(U::Data)),
            ("SCL", T::Input, Some(U::Data)),
            ("WP", T::Input, Some(U::WriteProtect { active_low: false })),
            (
                "~{WC}",
                T::Input,
                Some(U::WriteProtect { active_low: false }),
            ),
        ],
    );
    check(
        SRAM,
        "Sram",
        &[
            ("A0", T::Input, Some(U::Data)),
            ("A17", T::Input, Some(U::Data)),
            ("DQ7", T::Bidirectional, Some(U::Data)),
            ("~{CE}", T::Input, CS_LOW),
            ("~{OE}", T::Input, oe(true)),
            ("~{WE}", T::Input, Some(U::Data)),
        ],
    );
}

#[test]
fn discretes() {
    check(
        FET,
        "Q_Dual",
        &[
            ("G1", T::Input, Some(U::Gate)),
            ("S1", T::Passive, Some(U::Source)),
            ("D2", T::Passive, Some(U::Drain)),
            ("B", T::Passive, None),
        ],
    );
    check(
        BJT,
        "Q_NPN",
        &[
            ("B", T::Input, Some(U::Base)),
            ("C", T::Passive, Some(U::Collector)),
            ("E", T::Passive, Some(U::Emitter)),
        ],
    );
    check(
        DIODE,
        "LED",
        &[
            ("K", T::Passive, Some(U::Cathode)),
            ("A", T::Passive, Some(U::Anode)),
        ],
    );
    // Two ends of a bidirectional clamp
    check(
        DIODE,
        "TVS",
        &[("A1", T::Passive, None), ("A2", T::Passive, None)],
    );
    check(
        DIODE,
        "TL431",
        &[
            ("REF", T::Passive, Some(U::Feedback)),
            ("K", T::Passive, Some(U::Cathode)),
            ("A", T::Passive, Some(U::Anode)),
        ],
    );
}

#[test]
fn amplifiers_switches_and_logic() {
    check(
        PartClass::Opamp,
        "Opamp",
        &[
            ("+", T::Input, Some(U::AnalogInput)),
            ("-", T::Input, Some(U::AnalogInput)),
            ("~", T::Output, Some(U::AnalogOutput)),
            ("V+", T::PowerIn, Some(U::Supply)),
            ("V-", T::PowerIn, Some(U::Supply)),
        ],
    );
    check(
        PartClass::AnalogSwitch,
        "Mux",
        &[
            ("S", T::Input, Some(U::Mode)),
            ("COM", T::Passive, Some(U::Channel)),
            ("NO1", T::Passive, Some(U::Channel)),
            ("NC1", T::Passive, Some(U::Channel)),
            ("~{EN}", T::Input, oe(true)),
            ("VCC", T::PowerIn, Some(U::Supply)),
        ],
    );
    check(
        PartClass::AnalogSwitch,
        "Switch",
        &[
            ("S1", T::Passive, Some(U::Channel)),
            ("D1", T::Passive, Some(U::Channel)),
            ("IN1", T::Input, Some(U::Mode)),
        ],
    );
    check(
        LOGIC,
        "74LVC245",
        &[
            ("A0", T::TriState, Some(U::Data)),
            ("1B2", T::TriState, Some(U::Data)),
            ("DIR", T::Input, Some(U::Direction)),
            ("OE#", T::Input, oe(true)),
        ],
    );
    check(
        PartClass::Translator { class: None },
        "SN74AVC4T245",
        &[
            ("1DIR", T::Input, Some(U::Direction)),
            ("2~{OE}", T::Input, oe(true)),
            ("~{1OE}", T::Input, oe(true)),
        ],
    );
    // One unnamed input of a tri-state gate is its output enable, which one stays open
    check(
        LOGIC,
        "74LVC1G125",
        &[
            ("~", T::Input, None),
            ("~", T::TriState, Some(U::Data)),
            ("GND", T::PowerIn, Some(U::Ground)),
        ],
    );
    check(
        LOGIC,
        "74LVC1G17",
        &[
            ("~", T::Input, Some(U::Data)),
            ("~", T::Output, Some(U::Data)),
        ],
    );
}

#[test]
fn transceivers_and_sensors() {
    check(
        CAN,
        "Can",
        &[
            ("TXD", T::Input, Some(U::Data)),
            ("CANH", T::Bidirectional, Some(U::Data)),
            ("S", T::Input, Some(U::Mode)),
            ("STB", T::Input, standby(false)),
            ("DE", T::Input, oe(false)),
            ("~{RE}", T::Input, oe(true)),
        ],
    );
    check(
        PartClass::Ic,
        "Sensor",
        &[
            ("nRST", T::Input, reset(true)),
            ("RESETB", T::Input, reset(true)),
            ("INT1", T::Output, Some(U::Interrupt)),
            ("DRDY", T::Output, Some(U::Interrupt)),
            ("SDA", T::Bidirectional, Some(U::Data)),
            ("A0", T::Input, Some(U::Address)),
            ("AIN0", T::Input, Some(U::AnalogInput)),
            ("ADC_IN1", T::Input, Some(U::AnalogInput)),
            ("ADC1_IN3", T::Bidirectional, Some(U::AnalogInput)),
            ("IN+", T::Input, Some(U::Sense)),
            ("RBIAS", T::Passive, Some(U::Setting)),
            ("REGOUT", T::Passive, Some(U::InternalSupply)),
            // An output controls something else
            ("EN_OUT", T::Output, None),
            ("RXD0/MODE0", T::Bidirectional, Some(U::Strap)),
            ("PAD", T::PowerIn, Some(U::ExposedPad)),
            ("C1P", T::Passive, None),
        ],
    );
    // A radio's `CE` stands beside its chip select
    check(
        PartClass::Ic,
        "Radio",
        &[
            ("CSN", T::Input, CS_LOW),
            ("SCK", T::Input, Some(U::Data)),
            ("CE", T::Input, en(false)),
            ("TX_P", T::Output, Some(U::Data)),
            ("TX_N", T::Output, Some(U::Data)),
        ],
    );
}

#[test]
fn connectors_say_little() {
    check(
        PartClass::Connector { kind: None },
        "Conn",
        &[
            ("GND", T::Passive, Some(U::Ground)),
            ("VCC", T::PowerIn, Some(U::Supply)),
            ("VBUS", T::Passive, None),
            ("RESET", T::Passive, None),
            ("SHIELD", T::Passive, None),
        ],
    );
}

/// Unmarked selects and resets take the usual polarity, as an assumption
#[test]
fn open_polarity_is_assumed() {
    let rows: &[Row] = &[
        ("CS", T::Input, CS_LOW),
        ("SCK", T::Input, None),
        ("RESET", T::Input, reset(false)),
        ("~{RST}", T::Input, reset(true)),
    ];
    let assumed: Vec<bool> = readings(PartClass::Ic, "Ic", rows)
        .iter()
        .map(|r| r.is_some_and(|r| r.assumed))
        .collect();
    assert_eq!(assumed, [true, false, true, false]);
}

#[test]
fn names_taken_apart() {
    assert_eq!(alternates("EN/UVLO"), ["EN", "UVLO"]);
    assert_eq!(alternates("PF2-NRST"), ["PF2", "NRST"]);
    assert_eq!(alternates("PA11[PA9]"), ["PA11", "PA9"]);
    assert_eq!(alternates("V_{CC}"), ["VCC"]);
    assert_eq!(alternates("/OE"), ["~{OE}"]);
    assert_eq!(same_pin("RESET#", "~{RESET}"), Some(Same::Exact));
    assert_eq!(same_pin("en", "EN/UVLO"), Some(Same::Function));
    assert_eq!(same_pin("VREF+", "VREF-"), None);
    assert_eq!(same_pin("EN1", "EN2"), None);
}

/// A pin of a test part: its name, type, unit and net
type BoardPin = (&'static str, EcadPinType, u32, &'static str);

fn sch() -> Provenance {
    Provenance::Schematic {
        file: "a.kicad_sch".to_owned(),
    }
}

fn add(b: &mut Board, designator: &str, lib: &str, pins: &[BoardPin]) -> PartId {
    let part = PartId::from_index(b.parts.len());
    let mut ids = Vec::new();
    for (i, (name, etype, unit, net)) in pins.iter().enumerate() {
        let id = PinId::from_index(b.pins.len());
        let net = b.net_by_name(net).unwrap_or_else(|| {
            b.nets.push(Net {
                name: (*net).to_owned(),
                kind: NetKind::Named,
                class: Facts::default(),
                pins: Vec::new(),
                labels: Vec::new(),
            });
            NetId::from_index(b.nets.len() - 1)
        });
        b.nets[net.index()].pins.push(id);
        b.pins.push(PinInst {
            part,
            number: (i + 1).to_string(),
            name: (*name).to_owned(),
            unit: *unit,
            etype: Facts::one(Fact::new(*etype, sch())),
            hidden: false,
            net: Some(net),
            no_connect: false,
            alt: None,
        });
        ids.push(id);
    }
    b.parts.push(Part {
        designator: designator.to_owned(),
        blank_fields: Vec::new(),
        symbol: None,
        lib_id: lib.to_owned(),
        sheet: SheetId(0),
        units: Vec::new(),
        fields: vec![Field::new("Value", Fact::new("x".to_owned(), sch()))],
        value: Facts::one(Fact::new(Value::parse("x").0, sch())),
        flags: PartFlags::default(),
        variants: Vec::new(),
        pins: ids,
        ties: Vec::new(),
    });
    part
}

fn model(b: &Board, data: &BTreeMap<PartId, PartEntry>, mcu: &McuPins) -> Pins {
    let view = b.view(None);
    let classes = PartClasses::of(b);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    Pins::of(view, &classes, &power, data, mcu)
}

fn level(fact: Option<&Fact<Level>>) -> Option<(Level, bool)> {
    fact.map(|f| (f.value, f.source.is_estimate()))
}

#[test]
fn data_goes_before_the_generic_levels() {
    let mut b = Board::default();
    let u1 = add(
        &mut b,
        "U1",
        "Memory_Flash:W25Q128JVS",
        &[
            ("~{CS}", T::Input, 1, "CS"),
            ("CLK", T::Input, 1, "SCK"),
            ("VCC", T::PowerIn, 1, "+3V3"),
            ("GND", T::PowerIn, 1, "GND"),
        ],
    );
    let entry = PartEntry {
        file: "flash.toml".to_owned(),
        entry: "EXAMPLE".to_owned(),
        data: PartData {
            pins: vec![PinData {
                names: vec!["/CS".to_owned()],
                supply: Some("VCC".to_owned()),
                abs_max: Some(Level::AboveSupply(0.4)),
                vih: Some(Level::OfSupply(0.8)),
                when_open: Some(WhenOpen::Forbidden),
                pull: Some(InnerPull {
                    side: PullSide::Up,
                    ohms: None,
                    doc: "table 1".to_owned(),
                }),
                doc: "table 1".to_owned(),
                ..PinData::default()
            }],
            ..PartData::default()
        },
    };
    let pins = model(&b, &BTreeMap::from([(u1, entry)]), &McuPins::default());
    let ids = &b.part(u1).pins;
    let select = pins.get(ids[0]).unwrap();
    assert_eq!(
        level(select.vih.as_ref()),
        Some((Level::OfSupply(0.8), false))
    );
    assert_eq!(
        select.vil, None,
        "half of the data is not filled up with guesses"
    );
    assert_eq!(
        select.when_open.as_ref().unwrap().value,
        WhenOpen::Forbidden
    );
    assert_eq!(select.pull.as_ref().unwrap().value.side, PullSide::Up);
    assert_eq!(
        select.supply.as_ref().map(|f| f.value),
        b.net_by_name("+3V3")
    );
    assert_eq!(select.highest_volts(None), None);
    let highest = select.highest_volts(Some(3.0)).unwrap().value;
    assert!((highest - 3.4).abs() < 1e-9, "{highest}");
    let clock = pins.get(ids[1]).unwrap();
    assert_eq!(
        level(clock.vih.as_ref()),
        Some((Level::OfSupply(0.7), true))
    );
    assert_eq!(
        level(clock.vil.as_ref()),
        Some((Level::OfSupply(0.3), true))
    );
    assert_eq!(
        clock.supply.as_ref().map(|f| f.value),
        b.net_by_name("+3V3")
    );
    assert_eq!(clock.reset, None);
    let supply = pins.get(ids[2]).unwrap();
    assert_eq!((supply.drive.as_ref(), supply.vih.as_ref()), (None, None));
}

#[test]
fn a_port_with_a_crystal_is_an_oscillator_pin() {
    let mut b = Board::default();
    let u1 = add(
        &mut b,
        "U1",
        "MCU_ST_STM32G0:STM32G0B1CBTx",
        &[
            ("PF0", T::Bidirectional, 1, "OSC"),
            ("PF1", T::Bidirectional, 1, "LED"),
            ("VDD", T::PowerIn, 1, "+3V3"),
        ],
    );
    add(
        &mut b,
        "Y1",
        "Device:Crystal",
        &[("1", T::Passive, 1, "OSC"), ("2", T::Passive, 1, "GND")],
    );
    let ids = b.part(u1).pins.clone();
    let port = |gpio: &str, signal: &str| McuPin {
        gpio: gpio.to_owned(),
        signals: vec![PeripheralSignal {
            peripheral: "RCC".to_owned(),
            signal: signal.to_owned(),
            af: None,
        }],
    };
    let mcu = McuPins {
        pins: BTreeMap::from([
            (ids[0], port("PF0", "OSC_IN")),
            (ids[1], port("PF1", "OSC_OUT")),
        ]),
        ..McuPins::default()
    };
    let pins = model(&b, &BTreeMap::new(), &mcu);
    assert_eq!(pins.what(ids[0]), Some(U::CrystalIn));
    assert_eq!(pins.what(ids[1]), Some(U::Gpio));
    assert_eq!(pins.get(ids[1]).unwrap().reset, None);
}

#[test]
fn the_gates_of_a_dual_mosfet() {
    let on = |gates: [&'static str; 2], units: [u32; 2], names: [&'static str; 6]| {
        let mut b = Board::default();
        let q1 = add(
            &mut b,
            "Q1",
            "Transistor_FET:Q_Dual_NMOS",
            &[
                (names[0], T::Input, units[0], gates[0]),
                (names[1], T::Passive, units[0], "SA"),
                (names[2], T::Passive, units[0], "DA"),
                (names[3], T::Input, units[1], gates[1]),
                (names[4], T::Passive, units[1], "SB"),
                (names[5], T::Passive, units[1], "DB"),
            ],
        );
        let pins = model(&b, &BTreeMap::new(), &McuPins::default());
        let ids = b.part(q1).pins.clone();
        (pins.transistors(b.view(None), q1), ids)
    };
    let dual = |units, names| on(["GA", "GB"], units, names);
    let one_net = |names| on(["RAIL", "RAIL"], [1, 1], names);
    let two = |ids: &[PinId]| {
        vec![
            TransistorPins {
                control: ids[0],
                source: vec![ids[1]],
                drain: vec![ids[2]],
            },
            TransistorPins {
                control: ids[3],
                source: vec![ids[4]],
                drain: vec![ids[5]],
            },
        ]
    };
    let (by_unit, ids) = dual([1, 2], ["G", "S", "D", "G", "S", "D"]);
    assert_eq!(by_unit, two(&ids));
    let (by_number, ids) = dual([1, 1], ["G1", "S1", "D1", "G2", "S2", "D2"]);
    assert_eq!(by_number, two(&ids));
    let (pads, ids) = one_net(["G", "S", "D", "G", "S", "D"]);
    assert_eq!(pads.len(), 1);
    assert_eq!(pads[0].source, [ids[1], ids[4]]);
    let (shifter, ids) = one_net(["G1", "S1", "D1", "G2", "S2", "D2"]);
    assert_eq!(shifter, two(&ids));
    let (open, _) = dual([1, 1], ["G", "S", "D", "G", "S", "D"]);
    assert_eq!(open, []);
}

#[test]
fn levels_while_running() {
    assert_eq!(U::Enable { active_low: false }.runs_high(), Some(true));
    assert_eq!(U::Reset { active_low: true }.runs_high(), Some(true));
    assert_eq!(U::Standby { active_low: false }.runs_high(), Some(false));
    assert_eq!(U::Data.runs_high(), None);
}
