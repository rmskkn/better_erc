//! The recogniser of the interfaces besides I2C on the test schematics (NET-28). What each schematic has is read from
//! its drawing by hand.

use erc_analysis::buses::{
    Inputs, Interface, InterfaceKind, Line, Member, MemberRole, Termination, Terminator, Told,
};
use erc_analysis::conduction::Conduction;
use erc_analysis::pins::Pins;
use erc_analysis::{Interfaces, PartClasses, Power, Values};
use erc_model::part_data::McuPins;
use erc_model::{Board, DirFiles, ImportOptions};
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
    ]);
    let board = board("ser-9_rs485_termination");
    assert_eq!(terminations(&board, InterfaceKind::Rs485), expected);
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
