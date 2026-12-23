//! The recogniser of the interfaces besides I2C on the test schematics.

use erc_analysis::buses::Inputs;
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

#[test]
fn the_pins_of_a_line_are_on_its_net() {
    let board = board(DESIGN);
    let view = board.view(None);
    let classes = PartClasses::of(&board);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let mcu = McuPins::default();
    let pins = Pins::of(view, &classes, &power, &BTreeMap::new(), &mcu);
    let conduction = Conduction::of(view, &classes, &values, &power, &pins);
    let found = Interfaces::of(Inputs {
        view,
        classes: &classes,
        values: &values,
        power: &power,
        pins: &pins,
        mcu: &mcu,
        conduction: &conduction,
    });
    for line in found.interfaces.iter().flat_map(|i| &i.lines) {
        for pin in &line.pins {
            assert_eq!(board.pin(*pin).net, Some(line.net), "{}", line.signal);
        }
    }
}
