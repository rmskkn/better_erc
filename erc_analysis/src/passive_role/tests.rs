use super::*;
use crate::class::PartClasses;
use crate::conduction::Conduction;
use crate::feed::Feeds;
use crate::pins::Pins;
use crate::power::Power;
use crate::power_tree::PowerTree;
use crate::value::Values;
use erc_model::part_data::{McuPins, PartData, PartEntry, Required, RequiredKind, RequiredTo};
use erc_model::{Board, DirFiles, ImportOptions, Provenance};
use std::collections::BTreeSet;
use std::path::Path;

/// The roles of the test schematic's passives, one circuit per role with lookalikes beside them
const EXPECTED: &str = "\
C1 InputCap InputBulk Bulk
C2 Decoupling
L1 PowerInductor
C3 OutputCap InputCap Bulk
C4 Bootstrap
R1 FeedbackDivider
R2 FeedbackDivider
C5 FeedForward
C6 SoftStart
R3 SetResistor
R4 Compensation
C7 Compensation
C8 Compensation
R5 Snubber
C9 Snubber
R33 Divider
R34 Divider
R6 SetResistor
C10 SetBypass
C11 NoiseFilter
C12 OutputCap Decoupling
C13 InternalSupply
C14 RefDecoupling
FB1 RailFilter
C15 FilterCorner
R7 Pull
C16 CrystalLoad
C17 CrystalLoad
R8 OscillatorResistor
C18 Decoupling
R9 AdcDivider
R10 AdcDivider
C19 FilterCorner
R11 FilterCorner ConnectorSeries
C20 FilterCorner
R12 SeriesTermination
R13 GateResistor
R14 Pull
C21 GateCap
R15 Shunt
R16 LedResistor
R17 Pull
R18 Link
C30 Hold
R19 Gain
R20 Gain
C23 FeedbackCap
C24 Coupling
R21 Pull
R22 Series
C25 Integrator
C26 PeakDetector
R23 Series
R24 Hysteresis
R25 Pull
R26 BusTermination
C27 EmiFilter
C28 BarrierY
R28 GroundLink
R29 Discharge
TH1 TemperatureSense
R30 TemperatureSense
C29 BatteryDirect
C31 MainsX
R31 Damping
C32 Damping
R32 InrushLimiter
R35 RefDivider
R36 RefDivider
C33 RefDecoupling
R37 LoopFilter
C34 LoopFilter
C35 LoopFilter
C36 FlyingCap
C38 Timing
L3 BiasTee
C37 Coupling
R38 ConnectorSeries
R27 RailFilter
R40 ConnectorSeries
C39
R39
L2 CommonModeChoke";

fn board() -> Board {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/analyses");
    let file = "net-23_passive_roles.kicad_sch";
    let imported =
        erc_kicad::project::read(&DirFiles(dir), file, &ImportOptions::default()).unwrap();
    imported.design.boards.into_iter().next().unwrap()
}

fn roles(b: &Board, data: &BTreeMap<PartId, PartEntry>) -> PassiveRoles {
    let view = b.view(None);
    let classes = PartClasses::of(b);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let feeds = Feeds::of(view, &classes, &values, &power);
    let mcu = McuPins::default();
    let pins = Pins::of(view, &classes, &power, data, &mcu);
    let tree = PowerTree::of(view, &classes, &values, &power, &feeds, &pins, data);
    let conduction = Conduction::of(view, &classes, &values, &power, &pins);
    PassiveRoles::of(Circuit {
        view,
        classes: &classes,
        values: &values,
        power: &power,
        feeds: &feeds,
        pins: &pins,
        tree: &tree,
        conduction: &conduction,
        data,
        mcu: &mcu,
    })
}

fn part(b: &Board, designator: &str) -> PartId {
    b.part_by_designator(designator).unwrap()
}

/// The pins a part serves in a role, as `U1.FB`
fn serves(b: &Board, found: &PassiveRoles, designator: &str, role: PassiveRole) -> Vec<String> {
    let fact = found.find(part(b, designator), role).unwrap();
    fact.value
        .serves
        .iter()
        .map(|p| {
            let pin = b.pin(*p);
            format!("{}.{}", b.part(pin.part).designator, pin.name)
        })
        .collect()
}

#[test]
fn every_role_beside_its_lookalikes() {
    let b = board();
    let found = roles(&b, &BTreeMap::new());
    let mut wrong = Vec::new();
    for row in EXPECTED.lines() {
        let mut words = row.split(' ');
        let designator = words.next().unwrap();
        let expected: BTreeSet<String> = words.map(str::to_owned).collect();
        let got: BTreeSet<String> = found
            .get(part(&b, designator))
            .iter()
            .map(|f| format!("{:?}", f.value.role))
            .collect();
        if got != expected {
            wrong.push(format!("{designator}: {got:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let rows = EXPECTED.lines().count();
    let without = EXPECTED.lines().filter(|r| !r.contains(' ')).count();
    assert_eq!(found.coverage(), (rows - without, rows));
}

#[test]
fn a_role_names_the_pins_it_serves() {
    let b = board();
    let found = roles(&b, &BTreeMap::new());
    let served = |designator, role| serves(&b, &found, designator, role);
    assert_eq!(served("C3", PassiveRole::OutputCap), ["U1.SW"]);
    assert_eq!(served("C3", PassiveRole::InputCap), ["U2.IN"]);
    assert_eq!(served("R1", PassiveRole::FeedbackDivider), ["U1.FB"]);
    assert_eq!(served("R15", PassiveRole::Shunt), ["U5.IN+"]);
    assert_eq!(
        served("R26", PassiveRole::BusTermination),
        ["U10.CANH", "U10.CANL"]
    );
    // One gate resistor for two transistors serves no single part
    let gates = found
        .find(part(&b, "R13"), PassiveRole::GateResistor)
        .unwrap();
    assert_eq!(gates.value.part, None);
    assert_eq!(gates.value.serves.len(), 2);
    // The other way round
    let compensation: Vec<&str> = found
        .serving(part(&b, "U1"))
        .filter(|(_, f)| f.value.role == PassiveRole::Compensation)
        .map(|(p, _)| b.part(p).designator.as_str())
        .collect();
    assert_eq!(compensation, ["C7", "C8", "R4"]);
}

#[test]
fn how_sure_a_role_is() {
    let b = board();
    let mcu = part(&b, "U3");
    let required = Required {
        pins: vec!["VCAP".into()],
        kind: RequiredKind::Capacitor,
        to: RequiredTo::Ground,
        value: None,
        optional: false,
        select: Vec::new(),
        doc: "Data sheet, table 1".into(),
    };
    let entry = PartEntry {
        file: "parts.toml".into(),
        entry: "mcu".into(),
        data: PartData {
            required: vec![required],
            ..PartData::default()
        },
    };
    let found = roles(&b, &BTreeMap::from([(mcu, entry)]));
    let source = |designator, role| &found.find(part(&b, designator), role).unwrap().source;
    assert!(matches!(
        source("C13", PassiveRole::InternalSupply),
        Provenance::PartDb { .. }
    ));
    assert!(matches!(
        source("C6", PassiveRole::SoftStart),
        Provenance::Derived { .. }
    ));
    assert!(source("C24", PassiveRole::Coupling).is_estimate());
}
