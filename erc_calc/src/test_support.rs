//! A board for a test, with every analysis a calculation reads: built in Rust code with [`Bench`], or read from a
//! schematic of `test_schematics/sources` with [`Bench::schematic`].
//!
//! ```
//! use erc_calc::test_support::{Bench, Pin};
//!
//! let bench = Bench::new()
//!     .resistor("R1", "30k", ["+12V", "/ADC"])
//!     .resistor("R2", "10k", ["/ADC", "GND"])
//!     .field("R1", "Tolerance", "1%")
//!     .part("U1", "MCU_ST_STM32G0:STM32G071KBTx", "STM32G071KBT6", &[Pin::io("1", "PA0", "/ADC")])
//!     .build();
//! let answer = bench.run("divider", &[]);
//! assert_eq!(answer.entries[0].title, "/ADC from +12V");
//! ```
//!
//! Nets need no declaration. A net is a rail or a ground by its name (`+3V3`, `GND`) or by [`Bench::volts`]. The
//! class of a part comes from its symbol: `Device:R`, `Device:C`, `Device:L`, `Device:D_Zener`,
//! `Transistor_FET:2N7002`.

use crate::circuit::{Circuit, ProjectFacts};
use crate::entry::{Entry, Figure, Value};
use crate::registry::{Answer, calculation};
use erc_analysis::class::PartClasses;
use erc_analysis::conduction::Conduction;
use erc_analysis::feed::Feeds;
use erc_analysis::passive_role::{self, PassiveRoles};
use erc_analysis::passive_tech::{PassiveTech, Sources};
use erc_analysis::pins::Pins;
use erc_analysis::power::{DeclaredRole, NetDecl, NetSource, Power, PowerOptions, RailKind};
use erc_analysis::power_states::PowerStates;
use erc_analysis::power_tree::PowerTree;
use erc_analysis::value::Values;
use erc_model::part_data::McuPins;
use erc_model::{
    Board, DirFiles, EcadPinType, Fact, Facts, Field, ImportOptions, Net, NetId, NetKind, Part,
    PartFlags, PartId, PinId, PinInst, Provenance, SheetId,
};
use erc_parts::PartsLock;
use erc_parts::db::{BoardParts, ProjectParts};
use std::collections::BTreeMap;
use std::path::Path;

/// The name of the schematic and the project file that a built board claims to come from
const SCHEMATIC: &str = "bench.kicad_sch";
const PROJECT_FILE: &str = "bench.berc.toml";

/// A pin of a part of [`Bench::part`]
#[derive(Clone, Copy, Debug)]
pub struct Pin<'a> {
    pub number: &'a str,
    pub name: &'a str,
    pub etype: EcadPinType,
    /// The net it is on; an empty one leaves the pin open
    pub net: &'a str,
}

impl<'a> Pin<'a> {
    pub fn new(number: &'a str, name: &'a str, etype: EcadPinType, net: &'a str) -> Pin<'a> {
        Pin {
            number,
            name,
            etype,
            net,
        }
    }

    pub fn input(number: &'a str, name: &'a str, net: &'a str) -> Pin<'a> {
        Pin::new(number, name, EcadPinType::Input, net)
    }

    pub fn output(number: &'a str, name: &'a str, net: &'a str) -> Pin<'a> {
        Pin::new(number, name, EcadPinType::Output, net)
    }

    pub fn io(number: &'a str, name: &'a str, net: &'a str) -> Pin<'a> {
        Pin::new(number, name, EcadPinType::Bidirectional, net)
    }

    pub fn passive(number: &'a str, name: &'a str, net: &'a str) -> Pin<'a> {
        Pin::new(number, name, EcadPinType::Passive, net)
    }

    /// A supply or ground pin that takes power
    pub fn power(number: &'a str, name: &'a str, net: &'a str) -> Pin<'a> {
        Pin::new(number, name, EcadPinType::PowerIn, net)
    }

    /// A pin that makes a rail: the output of a regulator
    pub fn power_out(number: &'a str, name: &'a str, net: &'a str) -> Pin<'a> {
        Pin::new(number, name, EcadPinType::PowerOut, net)
    }
}

/// A board in the making. Every method takes and gives the bench, so that a board is one expression.
#[derive(Debug, Default)]
pub struct Bench {
    board: Board,
    volts: BTreeMap<NetId, f64>,
    part_files: ProjectParts,
    lock: Option<PartsLock>,
    project: ProjectFacts,
}

fn drawn<T>(value: T) -> Fact<T> {
    let file = SCHEMATIC.to_owned();
    Fact::new(value, Provenance::Schematic { file })
}

fn stated<T>(value: T, key: String) -> Fact<T> {
    let file = PROJECT_FILE.to_owned();
    Fact::new(value, Provenance::ProjectFile { file, key })
}

impl Bench {
    pub fn new() -> Bench {
        Bench::default()
    }

    /// The board of `test_schematics/sources/NAME.kicad_sch`. Its project file is not read: give voltages with
    /// [`Bench::volts`].
    ///
    /// # Panics
    ///
    /// The schematic does not read.
    pub fn schematic(name: &str) -> Bench {
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        let file = format!("{name}.kicad_sch");
        let read = erc_kicad::project::read(&DirFiles(sources), &file, &ImportOptions::default());
        let imported = read.unwrap_or_else(|e| panic!("{file} does not read: {e}"));
        let board = imported.design.boards.into_iter().next();
        Bench {
            board: board.expect("a schematic has a board"),
            ..Bench::default()
        }
    }

    /// The net called `name`, made when there is none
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

    /// Adds a part: its designator, its symbol (`Device:Q_NMOS_GSD`), its Value field and its pins
    pub fn part(mut self, designator: &str, symbol: &str, value: &str, pins: &[Pin]) -> Bench {
        let part = PartId::from_index(self.board.parts.len());
        let mut ids = Vec::new();
        for pin in pins {
            let id = PinId::from_index(self.board.pins.len());
            let net = (!pin.net.is_empty()).then(|| self.net(pin.net));
            if let Some(net) = net {
                self.board.nets[net.index()].pins.push(id);
            }
            self.board.pins.push(PinInst {
                part,
                number: pin.number.to_owned(),
                name: pin.name.to_owned(),
                unit: 1,
                etype: Facts::one(drawn(pin.etype)),
                hidden: false,
                net,
                no_connect: false,
                alt: None,
            });
            ids.push(id);
        }
        self.board.parts.push(Part {
            designator: designator.to_owned(),
            blank_fields: Vec::new(),
            symbol: None,
            lib_id: symbol.to_owned(),
            sheet: SheetId(0),
            units: Vec::new(),
            fields: vec![Field::new("Value", drawn(value.into()))],
            value: Facts::one(drawn(erc_model::Value::parse(value).0)),
            flags: PartFlags::default(),
            variants: Vec::new(),
            pins: ids,
            ties: Vec::new(),
        });
        self
    }

    fn two_pins(self, designator: &str, symbol: &str, value: &str, nets: [&str; 2]) -> Bench {
        let pins = [
            Pin::passive("1", "~", nets[0]),
            Pin::passive("2", "~", nets[1]),
        ];
        self.part(designator, symbol, value, &pins)
    }

    pub fn resistor(self, designator: &str, value: &str, nets: [&str; 2]) -> Bench {
        self.two_pins(designator, "Device:R", value, nets)
    }

    pub fn capacitor(self, designator: &str, value: &str, nets: [&str; 2]) -> Bench {
        self.two_pins(designator, "Device:C", value, nets)
    }

    pub fn inductor(self, designator: &str, value: &str, nets: [&str; 2]) -> Bench {
        self.two_pins(designator, "Device:L", value, nets)
    }

    /// Adds a field to a part added before: `MPN`, `Tolerance` (`1%`), `Voltage`, `Power`, `Dielectric`
    ///
    /// # Panics
    ///
    /// There is no such part.
    pub fn field(mut self, designator: &str, name: &str, value: &str) -> Bench {
        let id = self.board.part_by_designator(designator);
        let id = id.unwrap_or_else(|| panic!("no part {designator} on the bench"));
        let field = Field::new(name, drawn(value.into()));
        self.board.parts[id.index()].fields.push(field);
        self
    }

    /// States a net's voltage as the project file does, which makes the net a rail
    pub fn volts(mut self, net: &str, volts: f64) -> Bench {
        let net = self.net(net);
        self.volts.insert(net, volts);
        self
    }

    /// States the largest current of a net as the project file does, A
    pub fn current(mut self, net: &str, amps: f64) -> Bench {
        let fact = stated(amps, format!("nets.{net}.current"));
        let net = self.net(net);
        self.project.currents.insert(net, fact);
        self
    }

    /// States the ambient temperature range as the project file does, °C
    pub fn ambient(mut self, low: f64, high: f64) -> Bench {
        self.project.ambient = Some(stated((low, high), "intent.ambient".to_owned()));
        self
    }

    /// States how long the product must work as the project file does
    pub fn life_years(mut self, years: f64) -> Bench {
        self.project.life_years = Some(stated(years, "intent.life_years".to_owned()));
        self
    }

    /// Adds a part file of the project (`parts/NAME.toml`) with its TOML text: the data of parts by their MPN, as
    /// `docs/part-database.md` describes it. Every document a value names needs a line in `[docs]`:
    ///
    /// ```
    /// use erc_calc::test_support::Bench;
    ///
    /// let data = r#"
    /// [docs]
    /// TEST = "Made up for this test"
    ///
    /// [[part]]
    /// name = "BENCH-HV"
    /// match = ["BENCH-HV"]
    ///
    /// [part.passive]
    /// working_voltage = { is = 200.0, doc = "TEST p. 1" }
    /// "#;
    /// Bench::new()
    ///     .resistor("R1", "1M", ["/HV", "GND"])
    ///     .field("R1", "MPN", "BENCH-HV")
    ///     .part_file("bench.toml", data)
    ///     .build();
    /// ```
    ///
    /// # Panics
    ///
    /// [`Bench::build`] panics with the reason when the file does not read.
    pub fn part_file(mut self, name: &str, text: &str) -> Bench {
        self.part_files.insert(name.to_owned(), text.to_owned());
        self
    }

    /// Gives the board a parts snapshot
    pub fn lock(mut self, lock: PartsLock) -> Bench {
        self.lock = Some(lock);
        self
    }

    /// Runs the analyses
    pub fn build(self) -> Built {
        let Bench {
            board,
            volts,
            part_files,
            lock,
            project,
        } = self;
        let view = board.view(None);
        let data = BoardParts::of(view, &part_files);
        assert!(data.errors.is_empty(), "{:?}", data.errors);
        let mcu = erc_parts::db::mcu_pins(view);
        let classes = PartClasses::with(&board, &[&data]);
        let values = Values::of(view, &classes);
        let stated = StatedVolts(volts);
        let options = PowerOptions::default();
        let power = Power::with(view, &classes, &values, options, &[&stated]);
        let feeds = Feeds::of(view, &classes, &values, &power);
        let pins = Pins::of(view, &classes, &power, &data.entries, &mcu);
        let tree = PowerTree::of(
            view,
            &classes,
            &values,
            &power,
            &feeds,
            &pins,
            &data.entries,
        );
        let conduction = Conduction::of(view, &classes, &values, &power, &pins);
        let states = PowerStates::of(view, &classes, &power, &feeds, &pins, &tree, &conduction);
        let roles = PassiveRoles::of(passive_role::Circuit {
            view,
            classes: &classes,
            values: &values,
            power: &power,
            feeds: &feeds,
            pins: &pins,
            tree: &tree,
            conduction: &conduction,
            data: &data.entries,
            mcu: &mcu,
        });
        let tech = PassiveTech::of(Sources {
            view,
            classes: &classes,
            values: &values,
            part_files: &part_files,
            lock: lock.as_ref(),
        });
        Built {
            classes,
            values,
            power,
            feeds,
            data,
            mcu,
            pins,
            tree,
            conduction,
            states,
            roles,
            tech,
            part_files,
            lock,
            project,
            board,
        }
    }
}

/// The voltages of [`Bench::volts`]
struct StatedVolts(BTreeMap<NetId, f64>);

impl NetSource for StatedVolts {
    fn net(&self, board: &Board, net: NetId) -> Option<NetDecl> {
        let volts = *self.0.get(&net)?;
        let key = format!("nets.{}.voltage", board.net(net).name);
        Some(NetDecl {
            role: stated(DeclaredRole::Rail(RailKind::Supply), key.clone()),
            voltage: Some(stated(volts, key)),
            range: None,
        })
    }
}

/// A board with its analyses
#[derive(Debug)]
pub struct Built {
    pub board: Board,
    classes: PartClasses,
    values: Values,
    power: Power,
    feeds: Feeds,
    data: BoardParts,
    part_files: ProjectParts,
    mcu: McuPins,
    pins: Pins,
    tree: PowerTree,
    conduction: Conduction,
    states: PowerStates,
    roles: PassiveRoles,
    tech: PassiveTech,
    lock: Option<PartsLock>,
    project: ProjectFacts,
}

impl Built {
    /// What a calculation reads, with every supply on
    pub fn circuit(&self) -> Circuit<'_> {
        Circuit {
            view: self.board.view(None),
            classes: &self.classes,
            values: &self.values,
            power: &self.power,
            feeds: &self.feeds,
            data: &self.data,
            part_files: &self.part_files,
            mcu: &self.mcu,
            pins: &self.pins,
            tree: &self.tree,
            conduction: &self.conduction,
            states: &self.states,
            state: None,
            roles: &self.roles,
            tech: &self.tech,
            lock: self.lock.as_ref(),
            project: &self.project,
        }
    }

    /// The names of the board's power states, everything on first
    pub fn states(&self) -> Vec<&str> {
        self.states.states.iter().map(|s| s.name.as_str()).collect()
    }

    /// The same in one power state
    ///
    /// # Panics
    ///
    /// The board has no such state.
    pub fn circuit_in(&self, state: &str) -> Circuit<'_> {
        let found = self.states.states.iter().find(|s| s.name == state);
        let known = self.states();
        Circuit {
            state: Some(found.unwrap_or_else(|| panic!("no state {state}, only {known:?}"))),
            ..self.circuit()
        }
    }

    /// Runs a calculation by its name with inputs as a person writes them
    ///
    /// # Panics
    ///
    /// There is no such calculation, or an input does not read.
    pub fn run(&self, name: &str, inputs: &[(&str, &str)]) -> Answer {
        run(&self.circuit(), name, inputs)
    }

    /// The one entry of a calculation
    ///
    /// # Panics
    ///
    /// The calculation gives none or several, or see [`Built::run`].
    pub fn entry(&self, name: &str, inputs: &[(&str, &str)]) -> Entry {
        let mut answer = self.run(name, inputs);
        assert_eq!(answer.entries.len(), 1, "{answer:#?}");
        answer.entries.remove(0)
    }
}

/// Runs a calculation by its name on a circuit, such as one of [`Built::circuit_in`]
///
/// # Panics
///
/// There is no such calculation, or an input does not read.
pub fn run(cx: &Circuit, name: &str, inputs: &[(&str, &str)]) -> Answer {
    let given = inputs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()));
    let found = calculation(name).unwrap_or_else(|| panic!("no calculation {name}"));
    let answer = found.run(cx, &given.collect());
    answer.unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A figure of an entry by its name
///
/// # Panics
///
/// The entry has no such figure.
pub fn figure<'e>(entry: &'e Entry, name: &str) -> &'e Figure {
    let names: Vec<&str> = entry.figures.iter().map(|f| f.name.as_str()).collect();
    let found = entry.figure(name);
    found.unwrap_or_else(|| panic!("no figure {name}, only {names:?}"))
}

/// The lowest, nominal and highest number of a value
///
/// # Panics
///
/// The value is no number.
pub fn numbers(value: &Value) -> [f64; 3] {
    match value {
        Value::Number {
            low, nominal, high, ..
        } => [*low, *nominal, *high],
        other => panic!("{other:?} is no number"),
    }
}

/// Why a value is unknown
///
/// # Panics
///
/// The value is known.
pub fn reason(value: &Value) -> &str {
    value
        .reason()
        .unwrap_or_else(|| panic!("{value:?} is known"))
}

/// Compares numbers to one part in a million
///
/// # Panics
///
/// They differ.
#[track_caller]
pub fn close<const N: usize>(found: [f64; N], want: [f64; N]) {
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-6 * b.abs().max(1e-12);
    let all = found.iter().zip(&want).all(|(a, b)| same(*a, *b));
    assert!(all, "{found:?} is not {want:?}");
}
