//! What the view asks: the controllers on the selected boards, each with its pins and what a firmware programmer
//! needs of them.
//!
//! The snapshot keeps the classes and the power structure of a circuit. The pin model, the pulls, the paths and the
//! part data are worked out here from those.

use super::circuit::Wiring;
use crate::session::Query;
use better_erc::checks::Status;
use better_erc::model::{PartId, natural_cmp};
use better_erc::workspace::query::{FindingFilter, FindingRow, GroupBy, I2cBusRow, Named};
use better_erc::workspace::{ItemRef, Selection, Snapshot};
use better_erc::{NotRun, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The checks whose findings stop a pin from doing its job: what the boot pins and the ROM bootloader need, and pins
/// that have two functions or one they lack
const CONFLICT_CATEGORIES: [&str; 2] = ["BOOT", "MUX"];
/// The one of the `IO` category: a pin the bootloader drives against a pull
const CONFLICT_CHECK: &str = "IO-9";
/// How the need of a check that waits for a project setting starts ([`better_erc::Need::name`])
const SETTING_NEED: &str = "project file: ";

/// The controllers with their pins
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct McuQuery;

/// The answer to [`McuQuery`]
#[derive(Clone, Debug, Default)]
pub struct Mcus {
    /// By designator in natural order, each project's after the other
    pub controllers: Vec<Controller>,
    /// What was not read or not run, each with the project
    pub notes: Vec<String>,
}

/// A fitted MCU, SoC or FPGA
#[derive(Clone, Debug)]
pub struct Controller {
    pub part: Named,
    pub value: Option<String>,
    /// Those that conflict first, then those with a role at reset, those in use, the free ones and the supply pins
    pub pins: Vec<PinRow>,
    /// The findings that stop a pin from doing its job, worst first
    pub conflicts: Vec<Conflict>,
    /// Why there can be conflicts that no check looked for; `None` when no conflict means none
    pub not_known: Option<String>,
    /// The interfaces its pins are used for (`USART1`), in natural order
    pub interfaces: Vec<String>,
    /// The parts on its I2C buses with their addresses
    pub i2c: Vec<I2cDevice>,
}

/// A finding about how the pins of a controller are used
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub finding: PinFinding,
    pub pins: Vec<Named>,
}

/// A finding with what a list of them shows
#[derive(Clone, Debug, PartialEq)]
pub struct PinFinding {
    pub check: String,
    pub severity: Severity,
    pub message: String,
    pub fix: Option<String>,
}

/// A part on an I2C bus of a controller
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct I2cDevice {
    pub bus: String,
    pub part: String,
    /// `0x48`, or the addresses its straps leave possible
    pub address: Told<String>,
}

/// Where a pin stands in the table
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Group {
    Conflict,
    /// Read or driven by the hardware before the firmware runs
    Reset,
    Used,
    Free,
    /// Supplies, grounds and what else carries no signal
    Supply,
}

/// A fact with what says it, or why it is missing
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told<T> {
    pub value: Option<T>,
    pub why: String,
    /// Read from a name, not stated by the design or the part data
    pub is_guess: bool,
}

impl<T> Told<T> {
    pub(super) fn known(value: T, why: impl Into<String>) -> Told<T> {
        Told {
            value: Some(value),
            why: why.into(),
            is_guess: false,
        }
    }

    pub(super) fn guess(value: T, why: impl Into<String>) -> Told<T> {
        Told {
            is_guess: true,
            ..Told::known(value, why)
        }
    }

    pub(super) fn missing(why: impl Into<String>) -> Told<T> {
        Told {
            value: None,
            why: why.into(),
            is_guess: false,
        }
    }
}

/// Which pins show
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinFilter {
    /// In the name, number, net, function or far ends, whatever the case
    pub text: String,
    pub free_only: bool,
    /// Only the pins of this interface (`USART1`)
    pub interface: Option<String>,
}

impl PinFilter {
    /// The places of the pins that pass
    pub fn rows(&self, pins: &[PinRow]) -> Vec<usize> {
        let text = self.text.trim().to_lowercase();
        let passes = |p: &PinRow| {
            let interface = p.function.value.as_ref().and_then(|f| f.interface.as_ref());
            (!self.free_only || p.is_free)
                && (self.interface.is_none() || self.interface.as_ref() == interface)
                && (text.is_empty() || p.texts().any(|t| t.to_lowercase().contains(&text)))
        };
        (0..pins.len()).filter(|i| passes(&pins[*i])).collect()
    }
}

/// What a pin is used for
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// `USART1_TX`
    pub name: String,
    /// `USART1`; `None` for a function of no peripheral (`NRST`)
    pub interface: Option<String>,
    pub af: Option<u8>,
}

/// Which way a signal goes, as the controller sees it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    In,
    Out,
    Both,
    AnalogIn,
    AnalogOut,
}

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Direction::In => "in",
            Direction::Out => "out",
            Direction::Both => "in/out",
            Direction::AnalogIn => "analog in",
            Direction::AnalogOut => "analog out",
        }
    }
}

/// A resistor that holds a pin's net
#[derive(Clone, Debug, PartialEq)]
pub struct OutsidePull {
    /// `up`, `down`, `switched up`
    pub side: &'static str,
    /// `10 kΩ`; `None` when a value does not read
    pub ohms: Option<String>,
    pub part: Named,
    /// The net it pulls to
    pub to: String,
}

/// A pin at the other end of a signal
#[derive(Clone, Debug, PartialEq)]
pub struct FarEnd {
    pub pin: Named,
    /// The pin's name there (`SDA`)
    pub signal: Option<String>,
    /// The value or class of the part it is of
    pub part: Option<String>,
    /// The parts on the way (`R5 33 Ω`)
    pub through: Vec<String>,
}

/// A net with the items it stands for on each board
#[derive(Clone, Debug, PartialEq)]
pub struct PinNet {
    pub net: Named,
    pub members: Vec<ItemRef>,
}

/// A pin of a controller
#[derive(Clone, Debug)]
pub struct PinRow {
    pub pin: Named,
    pub number: String,
    /// The name in the symbol (`PA9`)
    pub port: String,
    pub group: Group,
    /// Nothing else is on its net
    pub is_free: bool,
    pub net: Option<PinNet>,
    pub function: Told<Function>,
    /// What else the pin can do (`USART1_TX (AF1)`); `None` when the vendor data does not cover it
    pub alternates: Option<Vec<String>>,
    pub direction: Told<Direction>,
    /// What the hardware does with the pin before the firmware runs (`BOOT0`)
    pub roles: Vec<&'static str>,
    /// The level at reset
    pub reset: Told<String>,
    /// What the ROM bootloader does with it
    pub rom: Told<String>,
    pub pull_inside: Told<String>,
    pub pulls_outside: Vec<OutsidePull>,
    pub supply_net: Option<String>,
    pub volts: Told<f64>,
    /// What the part data limits: the highest voltage and the currents
    pub limits: Told<String>,
    pub far: Vec<FarEnd>,
    pub findings: Vec<PinFinding>,
}

impl Query for McuQuery {
    type Answer = Mcus;

    fn run(&self, on: &Selection) -> Mcus {
        let findings: Vec<FindingRow> = on
            .findings(&FindingFilter::default(), GroupBy::Check)
            .into_iter()
            .flat_map(|g| g.findings)
            .filter(|f| f.confidence != better_erc::Confidence::Candidate)
            .collect();
        let buses = on.i2c();
        let mut out = Mcus::default();
        for (project, error) in on.not_checked() {
            out.notes.push(format!(
                "{project}: the checks did not run, so conflicts are not known: {error}"
            ));
        }
        for selected in &on.projects {
            let snapshot = &selected.snapshot;
            let mut found: Vec<Controller> = Vec::new();
            for circuit in &snapshot.circuits {
                if !selected.boards.iter().any(|b| circuit.has(*b)) {
                    continue;
                }
                let (wiring, unread) = Wiring::of(snapshot, circuit);
                out.notes.extend(unread);
                let own = |part: &PartId| {
                    circuit.analyses.classes.get(*part).is_programmable()
                        && selected.boards.contains(&wiring.board_of(*part))
                };
                let parts: Vec<PartId> = circuit.view().fitted_components().filter(own).collect();
                for part in parts {
                    let not_known = not_known(snapshot, &wiring, part);
                    found.push(controller(&wiring, part, &findings, &buses, not_known));
                }
            }
            found.sort_by(|a, b| natural_cmp(&a.part.name, &b.part.name));
            out.controllers.append(&mut found);
        }
        out
    }
}

fn controller(
    wiring: &Wiring<'_>,
    part: PartId,
    findings: &[FindingRow],
    buses: &[I2cBusRow],
    not_known: Option<String>,
) -> Controller {
    let named = wiring.part(part);
    let mut pins = wiring.pins(part);
    let mut conflicts = Vec::new();
    for f in findings {
        let about: BTreeSet<&ItemRef> = f
            .subjects
            .iter()
            .chain(&f.related)
            .map(|s| &s.item)
            .collect();
        let is_conflict = is_conflict(&f.check);
        let mut hit = Vec::new();
        for pin in pins.iter_mut().filter(|p| p.is_named_by(&about)) {
            pin.findings.push(PinFinding::of(f));
            hit.push(pin.pin.clone());
            if is_conflict {
                pin.group = Group::Conflict;
            }
        }
        if is_conflict && (!hit.is_empty() || about.contains(&named.item)) {
            conflicts.push(Conflict {
                finding: PinFinding::of(f),
                pins: hit,
            });
        }
    }
    conflicts.sort_by_key(|c| c.finding.severity);
    pins.sort_by(|a, b| {
        a.group
            .cmp(&b.group)
            .then_with(|| natural_cmp(&a.port, &b.port))
            .then_with(|| natural_cmp(&a.number, &b.number))
    });
    let mut interfaces: Vec<String> = pins
        .iter()
        .filter_map(|p| p.function.value.as_ref()?.interface.clone())
        .collect();
    interfaces.sort_by(|a, b| natural_cmp(a, b));
    interfaces.dedup();
    Controller {
        value: wiring.value(part),
        i2c: i2c_devices(&named, buses),
        part: named,
        pins,
        conflicts,
        not_known,
        interfaces,
    }
}

/// Why conflicts of a controller can be missed: the checks did not run, the vendor data does not have the part, or a
/// check lacks data of the design
///
/// A check that only waits for a project setting is left out: what it looks for matters only to a design that sets it.
fn not_known(snapshot: &Snapshot, wiring: &Wiring<'_>, part: PartId) -> Option<String> {
    let run = match &snapshot.run {
        Ok(run) => run,
        Err(error) => return Some(error.to_string()),
    };
    if !wiring.has_vendor_pins(part) {
        return Some(format!(
            "the vendor pin data does not have {}: give the full part number in its value or MPN field",
            wiring.part(part).name
        ));
    }
    let lacks_data = |why: &&NotRun| is_conflict(&why.check) && !why.need.starts_with(SETTING_NEED);
    let mut not_run = run.report.checks.iter().filter_map(|c| match &c.status {
        Status::NotRun(why) => Some(why),
        _ => None,
    });
    let why = not_run.find(lacks_data)?;
    // The rest of the hint is the check page's text on what it looks at
    let hint = why.hint.split(" (the check looks at: ").next();
    let hint = hint.unwrap_or(&why.hint).replace('`', "");
    Some(format!("{} did not run: {hint}", why.check))
}

fn is_conflict(check: &str) -> bool {
    let category = check.split('-').next().unwrap_or(check);
    check == CONFLICT_CHECK || CONFLICT_CATEGORIES.contains(&category)
}

/// The parts with addresses on the buses that `mcu` is on
fn i2c_devices(mcu: &Named, buses: &[I2cBusRow]) -> Vec<I2cDevice> {
    let has_mcu = |bus: &&I2cBusRow| {
        let mut parts = bus.nodes.iter().flat_map(|n| &n.parts);
        parts.any(|p| p.item == mcu.item)
    };
    let mut out = Vec::new();
    for bus in buses.iter().filter(has_mcu) {
        for node in &bus.nodes {
            let (Some(part), Some(device)) = (node.parts.first(), &node.device) else {
                continue;
            };
            let hex = |a: &u8| format!("0x{a:02X}");
            let address = match device.address {
                Some(address) => Told::known(hex(&address), device.doc.clone()),
                None if device.possible.is_empty() => {
                    Told::missing("The part data does not give its address")
                }
                None => {
                    let possible: Vec<String> = device.possible.iter().map(hex).collect();
                    Told::known(
                        possible.join(" or "),
                        "The address straps do not settle which one",
                    )
                }
            };
            out.push(I2cDevice {
                bus: bus.name.clone(),
                part: part.name.clone(),
                address,
            });
        }
    }
    out
}

impl PinFinding {
    fn of(f: &FindingRow) -> PinFinding {
        PinFinding {
            check: f.check.clone(),
            severity: f.severity,
            message: f.message.clone(),
            fix: f.fix.clone(),
        }
    }
}

impl PinRow {
    /// Whether a finding about `items` is about this pin: by itself, or by a signal it is on
    fn is_named_by(&self, items: &BTreeSet<&ItemRef>) -> bool {
        let by_net = self.group != Group::Supply
            && self
                .net
                .as_ref()
                .is_some_and(|n| n.members.iter().any(|m| items.contains(m)));
        items.contains(&self.pin.item) || by_net
    }

    /// What the text filter looks in
    fn texts(&self) -> impl Iterator<Item = &str> {
        let far = self.far.iter().flat_map(|f| {
            let names = [Some(&f.pin.name), f.signal.as_ref(), f.part.as_ref()];
            names.into_iter().flatten()
        });
        [&self.pin.name, &self.port]
            .into_iter()
            .chain(self.net.as_ref().map(|n| &n.net.name))
            .chain(self.function.value.as_ref().map(|f| &f.name))
            .chain(far)
            .map(String::as_str)
            .chain(self.roles.iter().copied())
    }

    /// Every item the row stands for: the pin and its net
    pub fn items(&self) -> Vec<ItemRef> {
        let net = self.net.iter().flat_map(|n| n.members.iter().cloned());
        std::iter::once(self.pin.item.clone()).chain(net).collect()
    }
}
