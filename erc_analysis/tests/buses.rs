//! The recogniser of the interfaces besides I2C on the test schematics (NET-28). What each schematic has is read from
//! its drawing by hand.

use erc_analysis::buses::{
    Inputs, Interface, InterfaceKind, Line, Member, MemberRole, Termination, Terminator, Told,
};
use erc_analysis::conduction::Conduction;
use erc_analysis::pins::Pins;
use erc_analysis::{Interfaces, PartClasses, Power, Values};
use erc_model::part_data::McuPins;
use erc_model::{
    Board, DirFiles, EcadPinType, Fact, Facts, Field, ImportOptions, Net, NetId, NetKind, Part,
    PartFlags, PartId, PinId, PinInst, Provenance, SheetId, Value,
};
use std::collections::BTreeMap;
use std::path::Path;

/// A CAN transceiver with a split termination
const DESIGN: &str = "ser-14_can_split_termination";

fn board(name: &str) -> Board {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let imported = erc_kicad::project::read(
        &DirFiles(dir),
        &format!("{name}.kicad_sch"),
        &ImportOptions::default(),
    )
    .unwrap();
    imported.design.boards.into_iter().next().unwrap()
}

fn found_with(board: &Board, mcu: &McuPins) -> Interfaces {
    let view = board.view(None);
    let classes = PartClasses::of(board);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let pins = Pins::of(view, &classes, &power, &BTreeMap::new(), mcu);
    let conduction = Conduction::of(view, &classes, &values, &power, &pins);
    Interfaces::of(Inputs {
        view,
        classes: &classes,
        values: &values,
        power: &power,
        pins: &pins,
        mcu,
        conduction: &conduction,
    })
}

fn found(board: &Board) -> Interfaces {
    found_with(board, &McuPins::default())
}

fn of_kind(found: &Interfaces, kind: InterfaceKind) -> Vec<&Interface> {
    found.interfaces.iter().filter(|i| i.kind == kind).collect()
}

/// The one interface of the kind
fn only(found: &Interfaces, kind: InterfaceKind) -> &Interface {
    let all = of_kind(found, kind);
    assert_eq!(all.len(), 1, "{} in {found:#?}", kind.name());
    all[0]
}

/// `SCK /SPI_SCK`, in the order of the lines
fn lines(board: &Board, interface: &Interface) -> Vec<String> {
    let line = |l: &Line| format!("{} {}", l.signal, board.net(l.net).name);
    interface.lines.iter().map(line).collect()
}

/// `U1 Controller`, in the order of the members
fn members(board: &Board, interface: &Interface) -> Vec<String> {
    let member = |m: &Member| format!("{} {:?}", board.part(m.part).designator, m.role);
    interface.members.iter().map(member).collect()
}

/// `R1 R2 120` for each termination, `missing`, or the reason it is not known
fn termination(board: &Board, interface: &Interface) -> String {
    match &interface.termination {
        Termination::NotNeeded => "not needed".to_owned(),
        Termination::Missing => "missing".to_owned(),
        Termination::Unknown(reason) => reason.clone(),
        Termination::Fitted(terminators) => {
            let one = |t: &Terminator| {
                let parts = t.parts.iter().map(|p| board.part(*p).designator.clone());
                let mut parts: Vec<String> = parts.collect();
                parts.sort();
                let ohms = t.ohms.map_or("?".to_owned(), |ohms| format!("{ohms:.1}"));
                format!("{} {ohms}", parts.join(" "))
            };
            let all: Vec<String> = terminators.iter().map(one).collect();
            all.join(", ")
        }
    }
}

/// The name and the termination of each interface of the kind
fn terminations(board: &Board, kind: InterfaceKind) -> BTreeMap<String, String> {
    let found = found(board);
    let all = of_kind(&found, kind).into_iter();
    all.map(|i| (i.name.clone().unwrap_or_default(), termination(board, i)))
        .collect()
}

fn table(rows: &[(&str, &str)]) -> BTreeMap<String, String> {
    let row = |(name, text): &(&str, &str)| ((*name).to_owned(), (*text).to_owned());
    rows.iter().map(row).collect()
}

#[test]
fn an_empty_design_has_none() {
    assert_eq!(found(&Board::default()), Interfaces::default());
}

#[test]
fn the_pins_of_a_line_are_on_its_net() {
    let board = board(DESIGN);
    let found = found(&board);
    assert!(!found.interfaces.is_empty());
    for line in found.interfaces.iter().flat_map(|i| &i.lines) {
        for pin in &line.pins {
            assert_eq!(board.pin(*pin).net, Some(line.net), "{}", line.signal);
        }
    }
}

#[test]
fn a_can_bus_has_both_sides_of_its_transceiver() {
    let board = board(DESIGN);
    let found = found(&board);
    let all = of_kind(&found, InterfaceKind::Can);
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].name.as_deref(), Some("CAN1"));
    let expected = [
        "TX /CAN1_TX",
        "RX /CAN1_RX",
        "CAN_H /CAN1_H",
        "CAN_L /CAN1_L",
    ];
    assert_eq!(lines(&board, all[0]), expected);
    let expected = ["J1 Connector", "U1 Transceiver"];
    assert_eq!(members(&board, all[0]), expected);
}

#[test]
fn a_split_termination_counts_whole() {
    let expected = table(&[
        ("CAN1", "R1 R2 120.0"),
        ("CAN2", "R3 R4 120.0"),
        ("CAN3", "R5 R6 124.0"),
        ("CAN4", "R7 120.0"),
    ]);
    assert_eq!(terminations(&board(DESIGN), InterfaceKind::Can), expected);
}

#[test]
fn a_termination_whose_value_does_not_read_has_no_resistance() {
    let mut board = board(DESIGN);
    let resistor = board.part_by_designator("R7").unwrap();
    let part = &mut board.parts[resistor.index()];
    part.value.0.clear();
    for field in &mut part.fields {
        if field.name == "Value" {
            for fact in &mut field.value.0 {
                fact.value = "TERM".to_owned();
            }
        }
    }
    assert_eq!(terminations(&board, InterfaceKind::Can)["CAN4"], "R7 ?");
}

#[test]
fn a_switched_termination_is_not_known() {
    let expected = table(&[
        ("CAN1", "R1 can be switched on and off by Q1"),
        ("CAN2", "R2, R3 can be switched on and off by Q2, Q3"),
        ("CAN3", "R4 can be switched on and off by K3"),
        ("CAN4", "R6 can be switched on and off by K4"),
        ("CAN5", "R7 can be switched on and off by JP5"),
        ("CAN6", "R8 120.0"),
    ]);
    let board = board("ser-3_can_termination_switch");
    assert_eq!(terminations(&board, InterfaceKind::Can), expected);
}

#[test]
fn an_rs485_bus_ends_in_one_resistor_or_in_several() {
    let expected = table(&[
        ("RS1", "missing"),
        ("RS2", "R2 120.0"),
        ("RS3", "R3 can be switched on and off by JP3"),
        // Behind 10 Ω in each line
        ("RS4", "R43 R44 120.8"),
        // Its resistor is drawn and not fitted
        ("RS5", "missing"),
        ("RS6", "missing"),
        ("RS7", "R7 can be switched on and off by K7"),
        ("RS8", "missing"),
        // Two of 240 Ω in parallel
        ("RS9", "R91 R92 120.0"),
        ("RS10", "R101 120.0"),
        // One resistor for both ends of the bus
        ("RS11", "R111 60.0"),
        ("RS12", "R121 can be switched on and off by JP12"),
        (
            "RS13",
            "U13 has a termination inside, switched by its pins TERM_TX and TERM_RX",
        ),
        ("RS14", "R141 120.0"),
    ]);
    let board = board("ser-9_rs485_termination");
    assert_eq!(terminations(&board, InterfaceKind::Rs485), expected);
}

#[test]
fn a_can_transceiver_with_a_termination_inside_is_not_known() {
    let mut board = board(DESIGN);
    let transceiver = board.part_by_designator("U4").unwrap();
    let resistor = board.part_by_designator("R7").unwrap();
    for pin in board.part(resistor).pins.clone() {
        board.pins[pin.index()].net = None;
        for net in &mut board.nets {
            net.pins.retain(|p| *p != pin);
        }
    }
    assert_eq!(terminations(&board, InterfaceKind::Can)["CAN4"], "missing");
    let pins = board.part(transceiver).pins.clone();
    let is_line = |p: &PinId| board.pin(*p).name.contains("CAN");
    let spare = pins.iter().copied().rfind(|p| !is_line(p)).unwrap();
    board.pins[spare.index()].name = "TERM".to_owned();
    let expected = "U4 has a termination inside, switched by its pin TERM";
    assert_eq!(terminations(&board, InterfaceKind::Can)["CAN4"], expected);
}

#[test]
fn a_termination_needs_both_lines() {
    let mut board = board(DESIGN);
    let net = board.net_by_name("/CAN1_L").unwrap();
    let pins = std::mem::take(&mut board.nets[net.index()].pins);
    for pin in pins {
        board.pins[pin.index()].net = None;
    }
    let expected = "CAN_L is not found on this board";
    assert_eq!(terminations(&board, InterfaceKind::Can)["CAN1"], expected);
}

#[test]
fn lvds_receivers_are_no_rs485() {
    let found = found(&board("ser-4_lvds_termination"));
    assert_eq!(
        of_kind(&found, InterfaceKind::Rs485),
        Vec::<&Interface>::new()
    );
}

#[test]
fn a_chain_and_a_buffer_are_of_the_spi_they_are_on() {
    let board = board("ser-18_shared_chip_select");
    let found = found(&board);
    let spi = only(&found, InterfaceKind::Spi);
    assert_eq!(spi.name.as_deref(), Some("SPI"));
    let expected = [
        "SCK /SPI_SCK",
        "MOSI /SPI_MOSI",
        "MISO /MISO_6",
        "MISO /MISO_7",
        "MISO /SDO_10",
        "MISO /SPI_MISO",
        "CS /CS_AB",
        "CS /CS_BUFFERED",
        "CS /CS_CHAIN",
        "CS /CS_PAIR",
        // The output of one sensor and the input of the next
        "data /CHAIN",
    ];
    assert_eq!(lines(&board, spi), expected);
    let members = members(&board, spi);
    assert_eq!(members.len(), 10);
    for member in ["U1 Controller", "U2 Device", "U10 Device", "U9 Unknown"] {
        assert!(
            members.iter().any(|m| m == member),
            "{member} in {members:?}"
        );
    }
    assert_eq!(spi.termination, Termination::NotNeeded);
}

#[test]
fn flash_control_pins_are_data_lines_only_where_a_controller_has_them() {
    let board = board("mem-4_flash_control_pins");
    let found = found(&board);
    assert_eq!(
        of_kind(&found, InterfaceKind::Spi),
        Vec::<&Interface>::new()
    );
    let qspi = only(&found, InterfaceKind::Qspi);
    assert_eq!(qspi.name.as_deref(), Some("SPI"));
    let lines = lines(&board, qspi);
    for line in [
        "SCK /SPI_SCK",
        "IO0 /SPI_MOSI",
        "IO1 /SPI_MISO",
        "IO2 /QUAD_IO2",
        "IO3 /QUAD_IO3",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line} in {lines:?}");
    }
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("HOLD_6") || l.contains("WP_3")),
        "{lines:?}"
    );
}

#[test]
fn a_uart_is_named_from_the_controllers_side() {
    let board = board("ser-8_flow_control_not_crossed");
    let found = found(&board);
    let link = |name: &str| {
        let all = of_kind(&found, InterfaceKind::Uart).into_iter();
        let mut named = all.filter(|i| i.name.as_deref() == Some(name));
        named.next().map(|i| (lines(&board, i), members(&board, i)))
    };
    let (lines, members) = link("LINK1").unwrap();
    // The bridge's pins are RXD, TXD, CTS and RTS in this order; the controller's are ports
    assert_eq!(
        lines,
        ["TX /LINK1_A", "RX /LINK1_B", "CTS /LINK1_R", "RTS /LINK1_C"]
    );
    assert_eq!(members, ["U1 Controller", "U2 Device"]);
}

#[test]
fn each_one_wire_bus_is_one_line() {
    let board = board("ser-22_parasitic_power");
    let found = found(&board);
    let all = of_kind(&found, InterfaceKind::OneWire);
    let nets: Vec<Vec<String>> = all.iter().map(|i| lines(&board, i)).collect();
    assert_eq!(nets.len(), 3);
    for net in ["DQ /TEMP_BUS", "DQ /TEMP_WIRED", "DQ /TEMP_HARD"] {
        assert!(nets.contains(&vec![net.to_owned()]), "{net} in {nets:?}");
    }
}

#[test]
fn a_card_line_goes_on_behind_a_series_resistor() {
    let board = board("mem-1_sd_pull_ups");
    let found = found(&board);
    let all = of_kind(&found, InterfaceKind::Sd);
    let ends: Vec<Vec<String>> = all.iter().map(|i| members(&board, i)).collect();
    assert_eq!(ends.len(), 2);
    let card = all
        .iter()
        .find(|i| members(&board, i).contains(&"J1 Connector".to_owned()));
    let card = lines(&board, card.unwrap());
    assert!(card.contains(&"D0 /SD_D0".to_owned()), "{card:?}");
    assert!(card.contains(&"D0 /SD_D0_MCU".to_owned()), "{card:?}");
}

#[test]
fn usb_passes_series_resistors_and_ferrites() {
    let board = board("hs-7_usb_dp_dm_swapped");
    let found = found(&board);
    let all = of_kind(&found, InterfaceKind::Usb);
    assert_eq!(all.len(), 2);
    for usb in all {
        assert_eq!(usb.lines.len(), 4, "{:?}", lines(&board, usb));
        assert_eq!(usb.members.len(), 2, "{:?}", members(&board, usb));
    }
}

#[test]
fn mdio_is_one_interface_per_controller() {
    let found = found(&board("eth-3_mdio_pull_up"));
    assert_eq!(of_kind(&found, InterfaceKind::Mdio).len(), 3);
}

#[test]
fn a_lone_line_is_a_note() {
    let board = board("mem-10_ddr_reset_cke");
    let found = found(&board);
    let ddr = only(&found, InterfaceKind::Ddr);
    assert_eq!(ddr.lines.len(), 4);
    let devices = ddr.members.iter().filter(|m| m.role == MemberRole::Device);
    let devices = devices.map(|m| board.part(m.part).designator.as_str());
    assert!(devices.clone().any(|d| d == "U2") && devices.clone().any(|d| d == "U3"));
    assert!(matches!(ddr.termination, Termination::Unknown(_)));
    assert!(
        found.notes.iter().any(|n| n.contains("/SDR_CKE")),
        "{:?}",
        found.notes
    );
}

#[test]
fn a_debug_port_known_by_its_ports_needs_the_vendor_data() {
    let mut board = board("dbg-22_swd_pulls");
    // Names that say nothing leave only PA13 and PA14 of U4
    for (net, name) in [("/SWDIO4", "/PROBE_A"), ("/SWCLK4", "/PROBE_B")] {
        let net = board.net_by_name(net).unwrap();
        board.nets[net.index()].name = name.to_owned();
    }
    assert_eq!(of_kind(&found(&board), InterfaceKind::Debug).len(), 3);
    let mcu = erc_parts::db::mcu_pins(board.view(None));
    let found = found_with(&board, &mcu);
    let all = of_kind(&found, InterfaceKind::Debug);
    assert_eq!(all.len(), 4);
    let mut ports = all
        .iter()
        .filter(|i| lines(&board, i).iter().any(|l| l.contains("PROBE")));
    let port = ports.next().unwrap();
    assert_eq!(lines(&board, port), ["SWCLK /PROBE_B", "SWDIO /PROBE_A"]);
    assert_eq!(members(&board, port), ["J4 Connector", "U4 Device"]);
    assert!(port.lines.iter().all(|l| matches!(l.told, Told::Part(_))));
}

#[test]
fn a_debug_pin_used_as_an_output_is_no_debug_port() {
    let board = board("dbg-1_swd_not_connected");
    let mcu = erc_parts::db::mcu_pins(board.view(None));
    let found = found_with(&board, &mcu);
    let nets: Vec<String> = found
        .interfaces
        .iter()
        .flat_map(|i| lines(&board, i))
        .collect();
    assert!(
        !nets
            .iter()
            .any(|n| n.contains("LED_DRV") || n.contains("BTN")),
        "{nets:?}"
    );
}

/// The pins of a built part: name and net, numbered from 1
type PinNets<'a> = &'a [(&'a str, &'a str)];

/// A board of parts: designator, symbol, value and pins. A net is a rail or a ground by its name.
fn built(parts: &[(&str, &str, &str, PinNets<'_>)]) -> Board {
    fn drawn<T>(value: T) -> Fact<T> {
        let file = "built.kicad_sch".to_owned();
        Fact::new(value, Provenance::Schematic { file })
    }
    let mut board = Board::default();
    for (designator, symbol, value, pins) in parts {
        let part = PartId::from_index(board.parts.len());
        let mut ids = Vec::new();
        for (i, (name, net)) in pins.iter().enumerate() {
            let pin = PinId::from_index(board.pins.len());
            let net = board.net_by_name(net).unwrap_or_else(|| {
                let is_named = net.starts_with('/');
                board.nets.push(Net {
                    name: (*net).to_owned(),
                    kind: if is_named {
                        NetKind::Named
                    } else {
                        NetKind::Power
                    },
                    class: Facts::default(),
                    pins: Vec::new(),
                    labels: Vec::new(),
                });
                NetId::from_index(board.nets.len() - 1)
            });
            board.nets[net.index()].pins.push(pin);
            board.pins.push(PinInst {
                part,
                number: (i + 1).to_string(),
                name: (*name).to_owned(),
                unit: 1,
                etype: Facts::one(drawn(EcadPinType::Passive)),
                hidden: false,
                net: Some(net),
                no_connect: false,
                alt: None,
            });
            ids.push(pin);
        }
        board.parts.push(Part {
            designator: (*designator).to_owned(),
            symbol: None,
            lib_id: (*symbol).to_owned(),
            sheet: SheetId(0),
            units: Vec::new(),
            fields: vec![Field::new("Value", drawn((*value).to_owned()))],
            blank_fields: Vec::new(),
            value: Facts::one(drawn(Value::parse(value).0)),
            flags: PartFlags::default(),
            variants: Vec::new(),
            pins: ids,
            ties: Vec::new(),
        });
    }
    board
}

const MCU: &str = "MCU_ST_STM32G0:STM32G071KBTx";
const HEADER: &str = "Connector_Generic:Conn_01x04";
const RESISTOR: &str = "Device:R";
const MAX3485: &str = "Interface_UART:MAX3485";
const MAX3491: &str = "Interface_UART:MAX3491";

/// `SPI SCK /SPI_SCK, CS /CS` for each interface
fn summary(board: &Board) -> Vec<String> {
    let found = found(board);
    let one = |i: &Interface| format!("{} {}", i.kind.name(), lines(board, i).join(", "));
    found.interfaces.iter().map(one).collect()
}

#[test]
fn a_sensor_on_i2c_is_no_spi() {
    let sensor = [
        ("SCK", "/I2C_SCL"),
        ("SDI", "/I2C_SDA"),
        ("SDO", "GND"),
        ("CSB", "+3V3"),
    ];
    let mcu = [("PB6", "/I2C_SCL"), ("PB7", "/I2C_SDA")];
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("U2", "Sensor_Pressure:BMP280", "BMP280", &sensor),
    ]);
    assert_eq!(summary(&board), Vec::<String>::new());
}

#[test]
fn a_net_named_for_what_stands_beside_a_line_is_none() {
    for net in [
        "/TX_LED",
        "/CAN_RX_LED",
        "/SD_CLK_LED",
        "/1WIRE_PWR_EN",
        "/CAN_STB_L",
    ] {
        let board = built(&[
            ("U1", MCU, "STM32G071KBTx", &[("PA2/USART2_TX", net)]),
            ("U2", "Custom:Load", "Load", &[("ON", net)]),
        ]);
        assert_eq!(summary(&board), Vec::<String>::new(), "{net}");
    }
}

#[test]
fn rs485_named_with_plus_and_minus_goes_on_to_its_connector() {
    let transceiver = [
        ("RO", "/RX"),
        ("~{RE}", "/DIR"),
        ("DE", "/DIR"),
        ("DI", "/TX"),
        ("A", "/BUS_A"),
        ("B", "/BUS_B"),
    ];
    let board = built(&[
        ("U1", MAX3485, "MAX3485", &transceiver),
        ("R1", RESISTOR, "10", &[("", "/BUS_A"), ("", "/RS485_D+")]),
        ("R2", RESISTOR, "10", &[("", "/BUS_B"), ("", "/RS485_D-")]),
        (
            "R3",
            RESISTOR,
            "120",
            &[("", "/RS485_D+"), ("", "/RS485_D-")],
        ),
        (
            "J1",
            HEADER,
            "Bus",
            &[("Pin_1", "/RS485_D+"), ("Pin_2", "/RS485_D-")],
        ),
    ]);
    let found = found(&board);
    let bus = only(&found, InterfaceKind::Rs485);
    assert_eq!(of_kind(&found, InterfaceKind::Usb).len(), 0);
    assert_eq!(
        lines(&board, bus),
        ["A /BUS_A", "A /RS485_D+", "B /BUS_B", "B /RS485_D-"]
    );
    assert!(members(&board, bus).contains(&"J1 Connector".to_owned()));
    assert_eq!(termination(&board, bus), "R3 120.0");
}

/// A MAX3491 whose driver and receiver are on these nets, with one resistor
fn full_duplex(y: &str, z: &str, resistor: PinNets<'_>) -> Board {
    let transceiver = [
        ("RO", "/RO"),
        ("~{RE}", "/RE"),
        ("DE", "/DE"),
        ("DI", "/DI"),
        ("Y", y),
        ("Z", z),
        ("B", "/BUS_B"),
        ("A", "/BUS_A"),
    ];
    let header = [
        ("Pin_1", y),
        ("Pin_2", z),
        ("Pin_3", "/BUS_A"),
        ("Pin_4", "/BUS_B"),
    ];
    built(&[
        ("U1", MAX3491, "MAX3491", &transceiver),
        ("J1", HEADER, "Bus", &header),
        ("R1", RESISTOR, "120", resistor),
    ])
}

#[test]
fn a_full_duplex_transceiver_on_two_wires_has_the_lines_of_its_receiver() {
    let board = full_duplex("/BUS_A", "/BUS_B", &[("", "/DE"), ("", "GND")]);
    let found = found(&board);
    let bus = only(&found, InterfaceKind::Rs485);
    assert_eq!(lines(&board, bus), ["A /BUS_A", "B /BUS_B"]);
    assert_eq!(termination(&board, bus), "missing");
}

#[test]
fn a_full_duplex_bus_needs_its_termination_at_the_receiver() {
    let ends = |resistor: PinNets<'_>| {
        let board = full_duplex("/BUS_Y", "/BUS_Z", resistor);
        let found = found(&board);
        termination(&board, only(&found, InterfaceKind::Rs485))
    };
    assert_eq!(ends(&[("", "/BUS_A"), ("", "/BUS_B")]), "R1 120.0");
    let expected = "R1 between Y and Z, nothing between A and B";
    assert_eq!(ends(&[("", "/BUS_Y"), ("", "/BUS_Z")]), expected);
}

#[test]
fn a_line_passes_a_protection_array() {
    let array = [
        ("I/O1", "/USB_DP"),
        ("GND", "GND"),
        ("I/O2", "/USB_DM"),
        ("I/O2", "/CONN_DM"),
        ("VBUS", "+5V"),
        ("I/O1", "/CONN_DP"),
    ];
    let connector = [("D+", "/CONN_DP"), ("D-", "/CONN_DM")];
    let mcu = [("PA12", "/USB_DP"), ("PA11", "/USB_DM")];
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("U2", "Custom:USB_ESD", "ESD array", &array),
        ("J1", "Connector:USB_B_Micro", "USB", &connector),
    ]);
    let found = found(&board);
    let usb = only(&found, InterfaceKind::Usb);
    assert_eq!(usb.lines.len(), 4);
    let members = members(&board, usb);
    assert_eq!(members.len(), 2, "{members:?}");
    assert!(!members.iter().any(|m| m.starts_with("U2")));
}

#[test]
fn a_uart_named_from_the_device_is_turned_where_its_pins_agree() {
    let link = |to_tx: &str, to_rx: &str| {
        let mcu = [("PA9/USART1_TX", to_tx), ("PA10/USART1_RX", to_rx)];
        let gps = [("RXD", "/GPS_RX"), ("TXD", "/GPS_TX")];
        summary(&built(&[
            ("U1", MCU, "STM32G071KBTx", &mcu),
            ("U2", "RF_GPS:NEO-M8N", "NEO-M8N", &gps),
            ("R1", RESISTOR, "22", &[("", "/GPS_RX"), ("", "/GPS_RX_R")]),
        ]))
    };
    assert_eq!(
        link("/GPS_RX_R", "/GPS_TX"),
        ["UART TX /GPS_RX, TX /GPS_RX_R, RX /GPS_TX"]
    );
    // Not crossed: the names stay
    assert_eq!(
        link("/GPS_TX", "/GPS_RX_R"),
        ["UART TX /GPS_TX, RX /GPS_RX, RX /GPS_RX_R"]
    );
}

#[test]
fn a_shutdown_pin_is_no_audio_data() {
    let amplifier = [
        ("DIN", "/I2S_DATA"),
        ("BCLK", "/I2S_BCLK"),
        ("LRCLK", "/I2S_LRCLK"),
        ("~{SD_MODE}", "/AMP_ON"),
    ];
    let mcu = [
        ("PB5", "/I2S_DATA"),
        ("PB3", "/I2S_BCLK"),
        ("PA15", "/I2S_LRCLK"),
        ("PA1", "/AMP_ON"),
    ];
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("U2", "Audio:MAX98357A", "MAX98357A", &amplifier),
    ]);
    let found = found(&board);
    let lines = lines(&board, only(&found, InterfaceKind::I2s));
    assert_eq!(lines.len(), 3, "{lines:?}");
}

#[test]
fn chip_enable_is_a_select_only_without_another() {
    let radio = [
        ("CE", "/NRF_ON"),
        ("CSN", "/NRF_CSN"),
        ("SCK", "/SCK"),
        ("MOSI", "/MOSI"),
        ("MISO", "/MISO"),
    ];
    let mcu = [
        ("PA0", "/NRF_ON"),
        ("PA1", "/NRF_CSN"),
        ("PA5", "/SCK"),
        ("PA7", "/MOSI"),
        ("PA6", "/MISO"),
    ];
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("U2", "RF:nRF24L01P", "nRF24L01P", &radio),
    ]);
    assert_eq!(
        summary(&board),
        ["SPI SCK /SCK, MOSI /MOSI, MISO /MISO, CS /NRF_CSN"]
    );
}

#[test]
fn numbered_selects_are_of_the_spi_they_name() {
    let nets = ["/SPI_SCK", "/SPI_MOSI", "/SPI_MISO", "/SPI_CS0", "/SPI_CS1"];
    let mcu = nets.map(|n| ("PA1", n));
    let header = nets.map(|n| ("Pin", n));
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("J1", HEADER, "Header", &header),
    ]);
    let expected = "SPI SCK /SPI_SCK, MOSI /SPI_MOSI, MISO /SPI_MISO, CS /SPI_CS0, CS /SPI_CS1";
    assert_eq!(summary(&board), [expected]);
}

#[test]
fn a_card_wired_for_spi_is_spi() {
    let nets = ["/SD_CLK", "/SD_MOSI", "/SD_MISO", "/SD_CS"];
    let mcu = nets.map(|n| ("PA1", n));
    let socket = [
        ("DAT3/CD", "/SD_CS"),
        ("CMD", "/SD_MOSI"),
        ("CLK", "/SD_CLK"),
        ("DAT0", "/SD_MISO"),
    ];
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("J1", "Connector:Micro_SD_Card", "Card", &socket),
    ]);
    let expected = "SPI SCK /SD_CLK, MOSI /SD_MOSI, MISO /SD_MISO, CS /SD_CS";
    assert_eq!(summary(&board), [expected]);
}

#[test]
fn a_flash_has_four_data_lines_only_on_a_controller_with_such_a_port() {
    let nets = ["/SCK", "/MOSI", "/MISO", "/CS"];
    let build = |third: &str, fourth: &str| {
        let mut mcu = nets.map(|n| ("PA1", n)).to_vec();
        mcu.extend([("PA2", third), ("PA3", fourth)]);
        let flash = [
            ("~{CS}", "/CS"),
            ("DO/IO_{1}", "/MISO"),
            ("~{WP}/IO_{2}", third),
            ("DI/IO_{0}", "/MOSI"),
            ("CLK", "/SCK"),
            ("~{HOLD}/IO_{3}", fourth),
        ];
        let board = built(&[
            ("U1", MCU, "STM32G071KBTx", &mcu),
            ("U2", "Memory_Flash:W25Q128JVS", "W25Q128JVS", &flash),
        ]);
        let found = found(&board);
        let kinds: Vec<InterfaceKind> = found.interfaces.iter().map(|i| i.kind).collect();
        kinds
    };
    assert_eq!(
        build("/FLASH_~{WP}", "/FLASH_~{HOLD}"),
        [InterfaceKind::Spi]
    );
    assert_eq!(build("/FLASH_IO2", "/FLASH_IO3"), [InterfaceKind::Qspi]);
}

/// A PHY without a class of its own, by its pins, with a strap and a line that the mode leaves unused
#[test]
fn straps_of_a_phy_are_no_uart() {
    let phy = [
        ("MDC", "/ETH_MDC"),
        ("MDIO", "/ETH_MDIO"),
        ("TXD0", "/ETH_TXD0"),
        ("TXD1", "/ETH_TXD1"),
        ("TXEN", "/ETH_TX_EN"),
        ("RXD0/MODE0", "/RXD0"),
        ("RXD1/MODE1", "/ETH_RXD1"),
        ("COL/CRS_DV/MODE2", "/ETH_DV"),
        ("TXD2", "/TXD2_NU"),
        ("RXER/RXD4/PHYAD0", "/PHYAD0"),
    ];
    let nets = [
        "/ETH_MDC",
        "/ETH_MDIO",
        "/ETH_TXD0",
        "/ETH_TXD1",
        "/ETH_TX_EN",
        "/ETH_RXD0",
        "/ETH_RXD1",
        "/ETH_DV",
    ];
    let mcu = nets.map(|n| ("PA1", n));
    let board = built(&[
        ("U1", MCU, "STM32H743VITx", &mcu),
        ("U2", "Custom:Net_PHY", "Net_PHY", &phy),
        ("R1", RESISTOR, "33", &[("", "/RXD0"), ("", "/ETH_RXD0")]),
        ("R2", RESISTOR, "4.7k", &[("", "/PHYAD0"), ("", "GND")]),
    ]);
    let found = found(&board);
    assert_eq!(of_kind(&found, InterfaceKind::Uart).len(), 0, "{found:#?}");
    let lines = lines(&board, only(&found, InterfaceKind::Rmii));
    for line in ["RXD0 /RXD0", "RXD0 /ETH_RXD0", "CRS_DV /ETH_DV"] {
        assert!(lines.iter().any(|l| l == line), "{line} in {lines:?}");
    }
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("TXD2") || l.contains("PHYAD"))
    );
}

#[test]
fn a_bus_whose_nets_are_on_two_sheets_is_one() {
    let nets = ["/MCU/SCK", "/MCU/MOSI", "/Front/MISO", "/Front/CS"];
    let mcu = nets.map(|n| ("PA1", n));
    let header = nets.map(|n| ("Pin", n));
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("J1", HEADER, "Header", &header),
    ]);
    let expected = "SPI SCK /MCU/SCK, MOSI /MCU/MOSI, MISO /Front/MISO, CS /Front/CS";
    assert_eq!(summary(&board), [expected]);
}

#[test]
fn halves_with_different_ports_are_one() {
    let debug = [("PA13", "/SWDIO"), ("PA14-BOOT0", "/SWCLK_BOOT0")];
    let header = [("Pin_1", "/SWDIO"), ("Pin_2", "/SWCLK_BOOT0")];
    let plug = [("Pin_1", "/B6_D+"), ("Pin_2", "/B7_D-")];
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &debug),
        ("J1", HEADER, "Debug", &header),
        ("J2", HEADER, "Plug", &plug),
    ]);
    let expected = [
        "USB D+ /B6_D+, D- /B7_D-",
        "SWD/JTAG SWCLK /SWCLK_BOOT0, SWDIO /SWDIO",
    ];
    assert_eq!(summary(&board), expected);
}

#[test]
fn an_analog_switch_and_an_amplifier_make_no_line() {
    let switch = [("D+", "/SBU_A"), ("D-", "/SBU_B")];
    let contacts = [("Pin_1", "/SBU_A"), ("Pin_2", "/SBU_B")];
    let mcu = [("PA2/USART2_TX", "/LOG_TX"), ("PA3/USART2_RX", "/LOG_RX")];
    let header = [("Pin_1", "/LOG_TX"), ("Pin_2", "/LOG_RX")];
    let board = built(&[
        ("U1", MCU, "STM32G071KBTx", &mcu),
        ("U2", "Analog_Switch:TS3USB221", "TS3USB221", &switch),
        (
            "U3",
            "Amplifier_Operational:TLV9001",
            "TLV9001",
            &[("+", "/SENSE")],
        ),
        ("R1", RESISTOR, "1k", &[("", "/LOG_TX"), ("", "/SENSE")]),
        ("J1", HEADER, "Contacts", &contacts),
        ("J2", HEADER, "Log", &header),
    ]);
    let found = found(&board);
    assert_eq!(of_kind(&found, InterfaceKind::Usb).len(), 0);
    let uart = only(&found, InterfaceKind::Uart);
    assert_eq!(lines(&board, uart), ["TX /LOG_TX", "RX /LOG_RX"]);
    assert_eq!(members(&board, uart).len(), 2);
}

#[test]
fn a_shared_pin_with_nothing_on_its_net_is_no_uart() {
    let hub = [
        ("PIO20/UART_TX/OCS4_N", "/~{OCS4}"),
        ("PIO19/UART_RX/OCS3_N", "/~{OCS3}"),
    ];
    let board = built(&[("U1", "Custom:Hub", "Hub", &hub)]);
    assert_eq!(summary(&board), Vec::<String>::new());
}

#[test]
fn usb_c_contacts_on_ports_of_a_microcontroller_are_no_lanes() {
    let contacts = [("TX1+", "/IO5"), ("TX2+", "/IO6")];
    let plug = ("J1", "Connector:USB_C_Plug", "Plug", &contacts[..]);
    let mcu = [("PB13", "/IO5"), ("PB5", "/IO6")];
    let board = built(&[("U1", MCU, "STM32G071KBTx", &mcu), plug]);
    assert_eq!(summary(&board), Vec::<String>::new());
}
