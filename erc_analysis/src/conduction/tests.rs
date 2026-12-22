use super::*;
use erc_model::class::{Channel as Polarity, DiodeKind, SwitchKind, TranslatorClass};
use erc_model::{
    Board, DirFiles, EcadPinType, Fact, Facts, Field, ImportOptions, Join, Net, NetKind, Part,
    PartFlags, PinInst, Provenance, SheetId, Value,
};

/// A pin of a test part: its name, unit and net; its number is its place in the list
type PinRow<'a> = (&'a str, u32, &'a str);

const N: PartClass = PartClass::Mosfet {
    channel: Some(Polarity::N),
};
const P: PartClass = PartClass::Mosfet {
    channel: Some(Polarity::P),
};
const SWITCH: PartClass = PartClass::Switch { kind: None };

fn sch() -> Provenance {
    Provenance::Schematic {
        file: "a.kicad_sch".into(),
    }
}

/// A board drawn part by part, with the class of each
#[derive(Default)]
struct Sketch {
    board: Board,
    classes: PartClasses,
}

impl Sketch {
    fn net(&mut self, name: &str) -> NetId {
        self.board.net_by_name(name).unwrap_or_else(|| {
            self.board.nets.push(Net {
                name: name.to_owned(),
                kind: NetKind::Named,
                class: Facts::default(),
                pins: Vec::new(),
                labels: Vec::new(),
            });
            NetId::from_index(self.board.nets.len() - 1)
        })
    }

    fn part(&mut self, class: PartClass, lib: &str, value: &str, pins: &[PinRow]) -> PartId {
        let part = PartId::from_index(self.board.parts.len());
        let mut ids = Vec::new();
        for (i, (name, unit, net)) in pins.iter().enumerate() {
            let id = PinId::from_index(self.board.pins.len());
            let net = self.net(net);
            self.board.nets[net.index()].pins.push(id);
            self.board.pins.push(PinInst {
                part,
                number: (i + 1).to_string(),
                name: (*name).to_owned(),
                unit: *unit,
                etype: Facts::one(Fact::new(EcadPinType::Passive, sch())),
                hidden: false,
                net: Some(net),
                no_connect: false,
                alt: None,
            });
            ids.push(id);
        }
        self.board.parts.push(Part {
            designator: format!("P{}", self.board.parts.len() + 1),
            blank_fields: Vec::new(),
            symbol: None,
            lib_id: lib.into(),
            sheet: SheetId(0),
            units: Vec::new(),
            fields: vec![Field::new("Value", Fact::new(value.into(), sch()))],
            value: Facts::one(Fact::new(Value::parse(value).0, sch())),
            flags: PartFlags::default(),
            variants: Vec::new(),
            pins: ids,
            ties: Vec::new(),
        });
        self.classes.0.push(Fact::new(class, sch()));
        part
    }

    fn graph(&self) -> (Conduction, Power) {
        graph(&self.board, &self.classes)
    }
}

fn graph(board: &Board, classes: &PartClasses) -> (Conduction, Power) {
    let view = board.view(None);
    let values = Values::of(view, classes);
    let power = Power::of(view, classes, &values);
    let conduction = Conduction::of(view, classes, &values, &power, &Pins::default());
    (conduction, power)
}

/// The edges as `Diode 1>3`: the element and the pins at `a` and `b`
fn edges(board: &Board, graph: &Conduction) -> Vec<String> {
    let number = |pin: PinId| board.pin(pin).number.as_str();
    graph
        .edges
        .iter()
        .map(|e| {
            let element = format!("{:?}", e.element);
            let element = element.split(['(', ' ']).next().unwrap_or_default();
            format!("{element} {}>{}", number(e.pins.0), number(e.pins.1))
        })
        .collect()
}

/// The edges of one part with pins of these names, each pin on a net of its own
fn of(class: PartClass, lib: &str, names: &[&str]) -> Vec<String> {
    let units: Vec<(&str, u32)> = names.iter().map(|n| (*n, 1)).collect();
    of_units(class, lib, &units)
}

fn of_units(class: PartClass, lib: &str, names: &[(&str, u32)]) -> Vec<String> {
    let nets: Vec<String> = (0..names.len()).map(|i| format!("/N{i}")).collect();
    let pins: Vec<PinRow> = names
        .iter()
        .zip(&nets)
        .map(|((name, unit), net)| (*name, *unit, net.as_str()))
        .collect();
    let mut sketch = Sketch::default();
    sketch.part(class, lib, "X", &pins);
    let (graph, _) = sketch.graph();
    edges(&sketch.board, &graph)
}

/// The names of the nets reached, in order
fn reached(
    board: &Board,
    (graph, power): &(Conduction, Power),
    from: &str,
    mode: Mode,
) -> Vec<String> {
    let from = board.net_by_name(from).unwrap();
    graph
        .reach(power, from, mode, Limits::default())
        .iter()
        .map(|p| board.net(p.end).name.clone())
        .collect()
}

fn load(file: &str) -> Board {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let imported =
        erc_kicad::project::read(&DirFiles(dir), file, &ImportOptions::default()).unwrap();
    imported.design.boards.into_iter().next().unwrap()
}

/// The edges of one part of a board
fn edges_of(board: &Board, graph: &Conduction, designator: &str) -> Vec<String> {
    let part = board.part_by_designator(designator).unwrap();
    let own = Conduction {
        edges: graph
            .edges
            .iter()
            .filter(|e| e.part == part)
            .copied()
            .collect(),
        at: BTreeMap::new(),
    };
    edges(board, &own)
}

#[test]
fn resistor_arrays() {
    let class = PartClass::Resistor;
    assert_eq!(of(class, "Device:R", &["~", "~"]), ["Resistor 1>2"]);
    assert_eq!(
        of(class, "Device:R_Pack02", &["R1.1", "R2.1", "R2.2", "R1.2"]),
        ["Resistor 1>4", "Resistor 2>3"]
    );
    assert_eq!(
        of(class, "Device:R_Network03", &["common", "R1", "R2", "R3"]),
        ["Resistor 1>2", "Resistor 1>3", "Resistor 1>4"]
    );
    assert_eq!(
        of(class, "Device:R_Network02_Split", &["R1", "R1.2", "R2.2"]),
        ["Resistor 1>2", "Resistor 1>3"]
    );
    let none: [&str; 0] = [];
    assert_eq!(of(class, "Device:R_Shunt", &["1", "2", "3", "4"]), none);
    assert_eq!(
        of(
            class,
            "Device:R_Network_Dividers_x02_SIP",
            &["COM1", "R1", "R2", "COM2"]
        ),
        none,
        "a divider network's elements are not told by its pin names"
    );
}

#[test]
fn windings() {
    let names = ["1", "2", "3", "4"];
    let class = PartClass::Inductor;
    assert_eq!(
        of(class, "Device:L_Coupled", &names),
        ["Inductor 1>2", "Inductor 3>4"]
    );
    assert_eq!(
        of(class, "Device:L_Coupled_1423", &names),
        ["Inductor 1>4", "Inductor 2>3"]
    );
    assert_eq!(
        of(
            PartClass::Transformer,
            "Device:Transformer_1P_SS",
            &["AA", "AB", "SA", "SC", "SB"]
        ),
        [
            "Inductor 1>2",
            "Inductor 3>4",
            "Inductor 4>5",
            "Coupled 1>3",
            "Coupled 2>5"
        ]
    );
}

#[test]
fn drawn_windings() {
    let mut b = load("hs-9_choke_on_lanes.kicad_sch");
    let classes = PartClasses::of(&b);
    let (before, _) = graph(&b, &classes);
    let none: [&str; 0] = [];
    assert_eq!(edges_of(&b, &before, "L1"), none, "all pins on one side");

    // Pins 3 and 4 moved to the other side, level with 1 and 2
    let symbol = b
        .geometry
        .iter_mut()
        .flat_map(|g| &mut g.sheets)
        .flat_map(|s| &mut s.symbols)
        .find(|s| s.reference == "L1")
        .unwrap();
    for (moved, level) in [("3", "1"), ("4", "2")] {
        let level = symbol.pins.iter().find(|p| p.number == level).unwrap();
        let (at, outward) = (level.at, level.outward.opposite());
        let pin = symbol.pins.iter_mut().find(|p| p.number == moved).unwrap();
        pin.at.x = at.x + 20_000_000;
        pin.at.y = at.y;
        pin.outward = outward;
    }
    let (after, _) = graph(&b, &classes);
    assert_eq!(
        edges_of(&b, &after, "L1"),
        ["Inductor 1>3", "Inductor 2>4"],
        "one winding per line, and no path from one line to the other"
    );
}

#[test]
fn leds_in_a_jack() {
    let class = PartClass::Connector { kind: None };
    assert_eq!(
        of(
            class,
            "Connector:RJ45_LED",
            &["TD+", "TD-", "GA", "GK", "LED2+", "LED2-", "Y_K", "Y_A"]
        ),
        ["Diode 3>4", "Diode 5>6", "Diode 8>7"]
    );
    let none: [&str; 0] = [];
    assert_eq!(of(class, "Connector:Rows", &["1A", "1K", "A", "K"]), none);
}

#[test]
fn diodes() {
    let class = PartClass::Diode { kind: None };
    assert_eq!(of(class, "Device:D", &["K", "A"]), ["Diode 2>1"]);
    assert_eq!(
        of(class, "Device:LED_GBAR", &["GK", "BK", "A", "RK"]),
        ["Diode 3>1", "Diode 3>2", "Diode 3>4"]
    );
    assert_eq!(
        of(class, "Device:D_Dual_Series_ACK", &["A", "common", "K"]),
        ["Diode 1>2", "Diode 2>3"]
    );
    assert_eq!(
        of_units(
            class,
            "Diode:Triple",
            &[("A", 1), ("A", 2), ("A", 3), ("K", 3), ("K", 2), ("K", 1)]
        ),
        ["Diode 1>6", "Diode 2>5", "Diode 3>4"]
    );
    assert_eq!(
        of(class, "Device:D_Bridge_+A-A", &["+", "~", "-", "~"]),
        ["Diode 2>1", "Diode 4>1", "Diode 3>2", "Diode 3>4"]
    );
    assert_eq!(
        of(class, "Diode:BAT54C", &["~", "~", "~"]),
        ["Diode 1>3", "Diode 2>3"]
    );
    assert_eq!(
        of(class, "Diode:BAW56", &["~", "~", "~"]),
        ["Diode 3>1", "Diode 3>2"]
    );
    let none: [&str; 0] = [];
    assert_eq!(of(class, "Diode:Unknown", &["~", "~", "~"]), none);
    assert_eq!(
        of(class, "Diode:D_Dual_CommonCathode_KAA", &["A", "K", "K"]),
        none,
        "the symbol's name and its pins contradict each other"
    );
    assert_eq!(
        of(class, "Device:Q_SCR_AGK", &["A", "G", "K"]),
        none,
        "a thyristor is no diode"
    );
}

#[test]
fn clamps() {
    let tvs = |bidirectional| PartClass::Diode {
        kind: Some(DiodeKind::Tvs { bidirectional }),
    };
    assert_eq!(of(tvs(None), "Device:D_TVS", &["A1", "A2"]), ["Clamp 1>2"]);
    assert_eq!(
        of(tvs(None), "Device:D_TVS_Dual_AAC", &["A1", "A2", "common"]),
        ["Clamp 1>3", "Clamp 2>3"]
    );
    assert_eq!(of(tvs(None), "Device:U_TVS", &["K", "A"]), ["Zener 2>1"]);
    let array = ["IO1", "GND", "IO2", "VCC"];
    assert_eq!(
        of(tvs(None), "Protection:Array", &array),
        ["Clamp 1>2", "Clamp 3>2"]
    );
    assert_eq!(
        of(tvs(Some(false)), "Protection:Array", &array),
        ["Zener 2>1", "Zener 2>3"]
    );
    let zener = PartClass::Diode {
        kind: Some(DiodeKind::Zener),
    };
    assert_eq!(of(zener, "Device:D_Zener", &["K", "A"]), ["Zener 2>1"]);
    let shunt = PartClass::Diode { kind: None };
    assert_eq!(
        of(shunt, "Reference_Voltage:TL431DBZ", &["K", "REF", "A"]),
        ["Zener 3>1"]
    );
}

#[test]
fn transistors() {
    assert_eq!(
        of(N, "Device:Q_NMOS_GSD", &["G", "S", "D"]),
        ["Transistor 3>2", "BodyDiode 2>3"]
    );
    assert_eq!(
        of(P, "Device:Q_PMOS_GSD", &["G", "S", "D"]),
        ["Transistor 3>2", "BodyDiode 3>2"]
    );
    let two_units = [("S", 1), ("G", 1), ("D", 2), ("S", 2), ("G", 2), ("D", 1)];
    let by_unit = [
        "Transistor 6>1",
        "BodyDiode 1>6",
        "Transistor 3>4",
        "BodyDiode 4>3",
    ];
    assert_eq!(of_units(N, "Device:Q_Dual_NMOS", &two_units), by_unit);
    assert_eq!(
        of(N, "Device:Dual", &["S1", "G1", "D2", "S2", "G2", "D1"]),
        by_unit
    );
    assert_eq!(
        of(N, "Device:Half_Bridge", &["D1", "G1", "S1/D2", "G2", "S2"]),
        [
            "Transistor 1>3",
            "BodyDiode 3>1",
            "Transistor 3>5",
            "BodyDiode 5>3"
        ]
    );
    assert_eq!(
        of(N, "Device:Dual", &["G1", "D1", "S", "D2", "G2"]),
        [
            "Transistor 2>3",
            "BodyDiode 3>2",
            "Transistor 4>3",
            "BodyDiode 3>4"
        ],
        "one source for both"
    );
    let none: [&str; 0] = [];
    assert_eq!(
        of(N, "Device:Dual", &["S", "G", "D", "S", "G", "D"]),
        none,
        "nothing tells which gate goes with which drain"
    );
    assert_eq!(
        of(
            N,
            "Device:Q_Dual_NMOS_PMOS",
            &["S1", "G1", "D2", "S2", "G2", "D1"]
        ),
        ["Transistor 6>1", "Transistor 3>4"],
        "which of the two is the P-channel one is not said"
    );
    let bjt = PartClass::Bjt { polarity: None };
    assert_eq!(
        of(bjt, "Device:Q_NPN_BEC", &["B", "E", "C"]),
        ["Transistor 3>2"]
    );
}

#[test]
fn mechanical_switches() {
    assert_eq!(of(SWITCH, "Switch:SW_Push", &["1", "2"]), ["Switch 1>2"]);
    assert_eq!(
        of(SWITCH, "Switch:SW_SPDT", &["A", "B", "C"]),
        ["Switch 2>1", "Switch 2>3"]
    );
    assert_eq!(
        of(SWITCH, "Switch:SW_DIP_x02", &["~", "~", "~", "~"]),
        ["Switch 1>4", "Switch 2>3"]
    );
    assert_eq!(
        of(
            SWITCH,
            "Device:RotaryEncoder_Switch",
            &["A", "C", "B", "S1", "S2"]
        ),
        ["Switch 1>2", "Switch 3>2", "Switch 4>5"]
    );
    assert_eq!(
        of(SWITCH, "Switch:Push_LED", &["1", "2", "K", "A"]),
        ["Switch 1>2", "Diode 4>3"]
    );

    // A four-pin button of which the symbol does not say which pins it joins
    let button = PartClass::Switch {
        kind: Some(SwitchKind::Momentary),
    };
    let mut s = Sketch::default();
    let pins = [
        ("1", 1, "/KEY"),
        ("2", 1, "/KEY"),
        ("3", 1, "GND"),
        ("4", 1, "GND"),
    ];
    s.part(button, "Switch:SW_Push_4p", "X", &pins);
    assert_eq!(edges(&s.board, &s.graph().0), ["Switch 1>3"]);
    let none: [&str; 0] = [];
    assert_eq!(of(button, "Switch:SW_Push_4p", &["1", "2", "3", "4"]), none);
}

#[test]
fn analog_switches() {
    let class = PartClass::AnalogSwitch;
    assert_eq!(
        of(class, "Analog_Switch:SPDT", &["NO", "GND", "NC", "COM"]),
        ["PassGate 4>1", "PassGate 4>3"]
    );
    let dual = ["COM1", "NO1", "NC1", "COM2", "NO2", "NC2"];
    let pairs = [
        "PassGate 1>2",
        "PassGate 1>3",
        "PassGate 4>5",
        "PassGate 4>6",
    ];
    assert_eq!(of(class, "Analog_Switch:Dual", &dual), pairs);
    assert_eq!(
        of(PartClass::Ic, "Vendor:Dual", &dual),
        pairs,
        "the pin names tell a switch where the symbol does not"
    );
    assert_eq!(
        of(class, "74xx:CD74HC4067", &["COM", "I1", "I0"]),
        ["PassGate 1>2", "PassGate 1>3"]
    );
    assert_eq!(
        of(class, "4xxx:4053", &["X", "X0", "X1", "Y", "Y0", "Y1"]),
        [
            "PassGate 1>2",
            "PassGate 1>3",
            "PassGate 4>5",
            "PassGate 4>6"
        ]
    );
    assert_eq!(
        of(
            class,
            "Vendor:Mux",
            &["S1A", "S1B", "D1", "S2A", "S2B", "D2"]
        ),
        [
            "PassGate 3>1",
            "PassGate 3>2",
            "PassGate 6>4",
            "PassGate 6>5"
        ]
    );
    let none: [&str; 0] = [];
    assert_eq!(of(PartClass::Ic, "Vendor:Chip", &["COM", "NC"]), none);
}

#[test]
fn translators_and_isolators() {
    let class = |class| PartClass::Translator { class };
    assert_eq!(
        of(class(None), "Vendor:Two_Bit", &["A1", "A2", "B2", "B1"]),
        ["Buffered 1>4", "Buffered 2>3"]
    );
    assert_eq!(
        of(
            class(Some(TranslatorClass::PassFet)),
            "Vendor:I2C",
            &["SCL1", "SDA1", "SDA2", "SCL2"]
        ),
        ["PassGate 1>4", "PassGate 2>3"]
    );
    assert_eq!(
        of(
            class(None),
            "Vendor:Gate",
            &["Vref_A", "A1", "B1", "Vref_B"]
        ),
        ["PassGate 2>3"],
        "reference pins bias pass gates"
    );
    assert_eq!(
        of(
            PartClass::Isolator,
            "Vendor:Iso",
            &["INA", "INB", "OUTB", "OUTA"]
        ),
        ["Isolated 1>4", "Isolated 2>3"]
    );
    assert_eq!(
        of(PartClass::Isolator, "Vendor:Opto", &["A", "K", "E", "C"]),
        ["Diode 1>2", "Transistor 4>3"]
    );
}

#[test]
fn jumpers_and_ties() {
    let class = PartClass::Jumper;
    let two = ["A", "B"];
    assert_eq!(
        of(class, "Jumper:SolderJumper_2_Open", &two),
        ["Switch 1>2"]
    );
    assert_eq!(
        of(class, "Jumper:SolderJumper_2_Bridged", &two),
        ["Short 1>2"]
    );
    assert_eq!(
        of(class, "Jumper:SolderJumper_3_Bridged12", &["A", "C", "B"]),
        ["Short 1>2", "Switch 2>3"]
    );
    assert_eq!(
        of(PartClass::NetTie, "Device:NetTie_3", &["1", "2", "3"]),
        ["Short 1>2", "Short 1>3"]
    );

    let mut s = Sketch::default();
    let pads = [("A", 1, "/A"), ("C", 1, "/C"), ("B", 1, "/B")];
    let part = s.part(class, "Jumper:SolderJumper_3_Bridged12", "X", &pads);
    s.board.parts[part.index()].ties = vec![vec!["1".to_owned(), "2".to_owned()]];
    assert_eq!(
        edges(&s.board, &s.graph().0),
        ["Short 1>2", "Switch 2>3"],
        "the footprint's pad group and the symbol say the same short"
    );
}

#[test]
fn joined_in_a_module() {
    let mut s = Sketch::default();
    let connector = PartClass::Connector { kind: None };
    let one = [("1", 1, "/A"), ("2", 1, "/B")];
    let other = [("1", 1, "/C"), ("2", 1, "/B")];
    s.part(connector, "Connector:Conn", "X", &one);
    s.part(connector, "Connector:Conn", "X", &other);
    s.board.internals.joins.push(Join {
        name: "module 3V3".into(),
        pins: (0..4).map(PinId::from_index).collect(),
        source: sch(),
    });
    let graph = s.graph();
    assert_eq!(edges(&s.board, &graph.0), ["Short 1>2", "Short 1>1"]);
    assert_eq!(reached(&s.board, &graph, "/C", Mode::Dc), ["/A", "/B"]);
}

#[test]
fn reach_by_mode() {
    let mut s = Sketch::default();
    let resistor = PartClass::Resistor;
    let diode = PartClass::Diode { kind: None };
    let capacitor = PartClass::Capacitor { polarized: false };
    s.part(
        resistor,
        "Device:R",
        "10k",
        &[("~", 1, "/A"), ("~", 1, "/B")],
    );
    s.part(
        resistor,
        "Device:R",
        "1k",
        &[("~", 1, "/B"), ("~", 1, "/C")],
    );
    s.part(diode, "Device:D", "X", &[("K", 1, "/D"), ("A", 1, "/B")]);
    s.part(
        capacitor,
        "Device:C",
        "1u",
        &[("~", 1, "/A"), ("~", 1, "/E")],
    );
    s.part(
        SWITCH,
        "Switch:SW_Push",
        "X",
        &[("1", 1, "/A"), ("2", 1, "/F")],
    );
    let graph = s.graph();
    let b = &s.board;
    assert_eq!(reached(b, &graph, "/A", Mode::Dc), ["/B", "/C", "/D"]);
    assert_eq!(
        reached(b, &graph, "/A", Mode::Logic),
        ["/B", "/F", "/C", "/D"]
    );
    assert_eq!(reached(b, &graph, "/A", Mode::Ac), ["/B", "/E", "/C", "/D"]);
    assert!(
        reached(b, &graph, "/D", Mode::Logic).is_empty(),
        "a diode does not conduct backwards"
    );
    let from = b.net_by_name("/A").unwrap();
    let paths = graph.0.reach(&graph.1, from, Mode::Dc, Limits::default());
    assert_eq!(paths[1].ohms, Some(11_000.0));
    assert_eq!(graph.0.parts(&paths[1]).count(), 2);
    let near = Limits {
        parts_max: 1,
        stop_at_power: true,
    };
    assert_eq!(graph.0.reach(&graph.1, from, Mode::Dc, near).len(), 1);
}

#[test]
fn reach_stops_at_power() {
    let mut s = Sketch::default();
    let resistor = PartClass::Resistor;
    s.part(
        resistor,
        "Device:R",
        "10k",
        &[("~", 1, "/A"), ("~", 1, "+3V3")],
    );
    s.part(
        resistor,
        "Device:R",
        "10k",
        &[("~", 1, "/B"), ("~", 1, "+3V3")],
    );
    let graph = s.graph();
    let b = &s.board;
    assert_eq!(reached(b, &graph, "/A", Mode::Dc), ["+3V3"]);
    assert_eq!(
        reached(b, &graph, "+3V3", Mode::Dc),
        ["/A", "/B"],
        "a rail as the start is left"
    );
    let through = Limits {
        stop_at_power: false,
        ..Limits::default()
    };
    let from = b.net_by_name("/A").unwrap();
    assert_eq!(graph.0.reach(&graph.1, from, Mode::Dc, through).len(), 2);
}

#[test]
fn one_throw_at_a_time() {
    let mut s = Sketch::default();
    let pins = [("COM", 1, "/OUT"), ("NO", 1, "/A"), ("NC", 1, "/B")];
    s.part(PartClass::AnalogSwitch, "Analog_Switch:SPDT", "X", &pins);
    let graph = s.graph();
    assert_eq!(reached(&s.board, &graph, "/OUT", Mode::Logic), ["/A", "/B"]);
    assert_eq!(
        reached(&s.board, &graph, "/A", Mode::Logic),
        ["/OUT"],
        "the two throws are never closed together"
    );
}

#[test]
fn split_termination() {
    let b = load("ser-14_can_split_termination.kicad_sch");
    let (graph, power) = graph(&b, &PartClasses::of(&b));
    let [high, low] = ["/CAN1_H", "/CAN1_L"].map(|n| b.net_by_name(n).unwrap());
    let paths = graph.reach(&power, high, Mode::Dc, Limits::default());
    let path = paths.iter().find(|p| p.end == low).unwrap();
    let parts: Vec<&str> = graph
        .parts(path)
        .map(|p| b.part(p).designator.as_str())
        .collect();
    assert_eq!((parts, path.ohms), (vec!["R1", "R2"], Some(120.0)));
}

#[test]
fn back_to_back_body_diodes() {
    let b = load("drv-6_back_to_back.kicad_sch");
    let (graph, _) = graph(&b, &PartClasses::of(&b));
    let expected = ["Transistor 3>2", "BodyDiode 3>2"];
    assert_eq!(edges_of(&b, &graph, "Q1"), expected);
    assert_eq!(edges_of(&b, &graph, "Q2"), expected);
    let out = b.net_by_name("/VREF_OUT").unwrap();
    let second = b.part_by_designator("Q2").unwrap();
    let diode = graph
        .edges_at(out)
        .find(|e| e.part == second && e.element == Element::BodyDiode)
        .unwrap();
    assert!(diode.passes(out, Mode::Dc));
    assert!(
        !diode.passes(diode.far(out), Mode::Dc),
        "the second diode points against the first"
    );
}

#[test]
fn isolated_segment() {
    let b = load("i2c-18_isolated_segment.kicad_sch");
    let graph = graph(&b, &PartClasses::of(&b));
    let far = "/SCL_ISO".to_owned();
    assert!(reached(&b, &graph, "/SCL_MCU", Mode::Logic).contains(&far));
    assert!(!reached(&b, &graph, "/SCL_MCU", Mode::Dc).contains(&far));
}
