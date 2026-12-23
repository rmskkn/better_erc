//! Which output drives which input at what voltage, for the checks on signal levels (`LVL-1`, `LVL-2`, `LVL-10`,
//! `SER-17`).
//!
//! An output pin and an input pin are linked when only resistors, ferrites, fuses, inductors and shorts lie between
//! them. The voltage at the input is that of the resistor network with the output at its rail: a series resistor
//! alone changes nothing, a divider or a pull to another rail does. A line only open-drain outputs drive stands at
//! what its pull-ups give. A translator, a transistor, a switch or a diode ends the network.

use crate::Ctx;
use crate::conn::protect::stays_off;
use crate::finding::FindingBuilder;
use crate::pin::pin_8_standoff::rating;
use crate::text::{designators, pin_list};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::can_line;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::part_data::Level;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// Ohms a part without a DC drop counts as
const SHORT_OHMS: f64 = 1e-3;

/// The most nets a signal's network has; a larger one is not judged
const NETS_MAX: usize = 24;

/// How far the supplies a pin could refer to may differ and still count as one voltage
const SAME_SUPPLY: f64 = 0.02;

/// The supply a pin's levels refer to
#[derive(Clone, Debug)]
pub(crate) struct Rail {
    pub net: NetId,
    pub volts: f64,
    /// What says that the pin refers to it
    pub source: Provenance,
}

/// What sets the high level of a line
#[derive(Clone, Debug)]
pub(crate) enum Driver {
    Pin {
        pin: PinId,
        rail: Rail,
    },
    /// Pull-up resistors alone, to these rails
    PullUp {
        rails: BTreeSet<NetId>,
    },
}

/// An input with the high level it sees
#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub driver: Driver,
    pub receiver: PinId,
    pub receiver_rail: Option<Rail>,
    /// The unloaded high level at the receiver
    pub volts: f64,
    /// The resistance the receiver sees that level through
    pub ohms: f64,
    /// The level with the driver let go, when it may drive as an open drain and a pull-up is there
    pub released: Option<f64>,
}

impl Link {
    fn driver_part(&self, cx: &Ctx) -> Option<PartId> {
        match self.driver {
            Driver::Pin { pin, .. } => Some(cx.board().pin(pin).part),
            Driver::PullUp { .. } => None,
        }
    }

    fn driver_supply(&self) -> Option<(PinId, &Rail)> {
        match &self.driver {
            Driver::Pin { pin, rail } => Some((*pin, rail)),
            Driver::PullUp { .. } => None,
        }
    }

    fn receiver_supply(&self) -> Option<(PinId, &Rail)> {
        let rail = self.receiver_rail.as_ref()?;
        Some((self.receiver, rail))
    }

    /// The transceiver and the MCU, SoC or FPGA this link joins, either way round: `SER-17` judges those
    pub fn transceiver_side(&self, cx: &Ctx) -> Option<(PartId, PartId)> {
        let driver = self.driver_part(cx)?;
        let receiver = cx.board().pin(self.receiver).part;
        let programmable = |p: PartId| cx.classes().get(p).is_programmable();
        if is_transceiver(cx, driver) && programmable(receiver) {
            Some((driver, receiver))
        } else if is_transceiver(cx, receiver) && programmable(driver) {
            Some((receiver, driver))
        } else {
            None
        }
    }
}

/// A bus transceiver: by its class, or an IC with CAN bus pins (an isolated transceiver)
fn is_transceiver(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    let b = cx.board();
    matches!(class, PartClass::Transceiver { .. })
        || class.is_ic()
            && !class.is_programmable()
            && b.part(part)
                .pins
                .iter()
                .any(|p| can_line(&b.pin(*p).name).is_some())
}

/// A use with logic levels. What the pin model has no use for counts when its electrical type says how it drives.
fn is_logic(what: Option<PinUse>) -> bool {
    match what {
        None => true,
        Some(what) => matches!(
            what,
            PinUse::Data
                | PinUse::Gpio
                | PinUse::Enable { .. }
                | PinUse::OutputEnable { .. }
                | PinUse::Reset { .. }
                | PinUse::ChipSelect { .. }
                | PinUse::WriteProtect { .. }
                | PinUse::Hold { .. }
                | PinUse::Standby { .. }
                | PinUse::PowerGood
                | PinUse::Interrupt
                | PinUse::Strap
                | PinUse::Address
                | PinUse::Mode
                | PinUse::Direction
                | PinUse::ClockIn
                | PinUse::ClockOut
        ),
    }
}

/// How a pin takes part in a digital line; `None` for a pin that is no logic pin of an IC
pub(super) fn logic_drive(cx: &Ctx, pin: PinId) -> Option<Drive> {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    let bus_line = can_line(&cx.board().pin(pin).name).is_some();
    if !class.is_ic() || class == PartClass::Opamp || bus_line || !is_logic(cx.pins().what(pin)) {
        return None;
    }
    cx.pins().drive(pin)
}

/// A pin name in capitals, letters and digits only
fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// The supply of the I/O by its name (`VIO`, `IOVDD`, an FPGA's `VCCIO1`)
fn is_io_supply(name: &str) -> bool {
    matches!(
        name,
        "VIO" | "VL" | "VLOGIC" | "VIF" | "VDDIO" | "IOVDD" | "DVDDIO"
    ) || name.starts_with("VCCIO")
}

/// A supply of an MCU's or FPGA's core, analog part, backup domain or USB, which no digital port refers to
fn is_side_supply(name: &str) -> bool {
    [
        "VBAT", "VDDA", "AVDD", "VCCA", "AVCC", "VREF", "VDDLDO", "VDDSMPS", "VDD33USB",
        "VDD50USB", "VDDUSB", "USB", "ADC", "VREG", "VPLL", "VCCPLL", "VCORE", "VCCINT", "VDDCORE",
    ]
    .iter()
    .any(|side| name.starts_with(side))
}

/// The supply a pin's levels refer to, with its voltage: what the pin model says, else the supply pin the names
/// point to. A part with several supplies of different voltages and no such name has none.
pub(crate) fn rail(cx: &Ctx, pin: PinId) -> Option<Rail> {
    if let Some(rail) = stated_rail(cx, pin) {
        return Some(rail);
    }
    let b = cx.board();
    let part = b.pin(pin).part;
    let supplies: Vec<(String, NetId)> = cx
        .pins()
        .of_part(cx.view(), part, |what| what == PinUse::Supply)
        .filter_map(|p| {
            let p = b.pin(p);
            let net = p.net.filter(|n| !cx.power().is_ground(*n))?;
            Some((plain(&p.name), net))
        })
        .collect();
    let named = |wanted: &dyn Fn(&str) -> bool| -> Vec<NetId> {
        supplies
            .iter()
            .filter(|(name, _)| wanted(name))
            .map(|(_, net)| *net)
            .collect()
    };
    if ["VCCA", "VCCB"]
        .iter()
        .all(|side| supplies.iter().any(|(name, _)| name == side))
        && !cx.classes().get(part).is_programmable()
    {
        let side = match plain(&b.pin(pin).name).chars().next() {
            Some('A') => "VCCA",
            Some('B') => "VCCB",
            _ => return None,
        };
        return agreed_rail(cx, &named(&|name| name == side), "supply of the pin's side");
    }
    let io = named(&is_io_supply);
    if !io.is_empty() {
        return agreed_rail(cx, &io, "I/O supply by its pin name");
    }
    if cx.classes().get(part).is_programmable() {
        let main = named(&|name| !is_side_supply(name));
        return agreed_rail(cx, &main, "digital supply by its pin name");
    }
    if is_transceiver(cx, part) {
        return b
            .part(part)
            .pins
            .iter()
            .filter(|p| logic_drive(cx, **p) == Some(Drive::Input))
            .find_map(|p| stated_rail(cx, *p));
    }
    None
}

/// The supply the pin model gives the pin
fn stated_rail(cx: &Ctx, pin: PinId) -> Option<Rail> {
    let supply = cx.pins().get(pin)?.supply.as_ref()?;
    Some(Rail {
        net: supply.value,
        volts: cx.power_tree().volts(supply.value)?,
        source: supply.source.clone(),
    })
}

/// The first of `nets` when all have a known voltage, the same one
fn agreed_rail(cx: &Ctx, nets: &[NetId], rule: &str) -> Option<Rail> {
    let first = *nets.first()?;
    let volts = cx.power_tree().volts(first)?;
    nets.iter()
        .all(|net| {
            cx.power_tree()
                .volts(*net)
                .is_some_and(|v| (v - volts).abs() <= SAME_SUPPLY * volts.abs())
        })
        .then(|| Rail {
            net: first,
            volts,
            source: Provenance::Derived {
                rule: rule.to_owned(),
            },
        })
}

/// A resistor or a short between two nets
struct Branch {
    a: NetId,
    b: NetId,
    ohms: f64,
}

/// The nets a signal is on, with everything resistive between them and to rails and grounds
pub(crate) struct Network {
    pub nets: Vec<NetId>,
    branches: Vec<Branch>,
}

impl Network {
    /// The network around a net; `None` when it is too large or a resistor's value does not read
    pub fn around(cx: &Ctx, start: NetId) -> Option<Network> {
        let mut nets = vec![start];
        let mut branches = Vec::new();
        let mut seen: BTreeSet<(PinId, PinId)> = BTreeSet::new();
        let mut next = 0;
        while let Some(&net) = nets.get(next) {
            next += 1;
            for edge in cx.conduction().edges_at(net) {
                let ohms = match edge.element {
                    Element::Resistor(ohms) => ohms.map(|r| r.max(SHORT_OHMS)),
                    Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => {
                        Some(SHORT_OHMS)
                    }
                    _ => continue,
                };
                if !seen.insert(edge.pins) {
                    continue;
                }
                branches.push(Branch {
                    a: edge.a,
                    b: edge.b,
                    ohms: ohms?,
                });
                let far = edge.far(net);
                if !cx.power().is_power_net(far) && !nets.contains(&far) {
                    nets.push(far);
                }
            }
            if nets.len() > NETS_MAX {
                return None;
            }
        }
        Some(Network { nets, branches })
    }

    /// The rails that pull the network up
    pub fn pull_up_rails(&self, cx: &Ctx) -> BTreeSet<NetId> {
        self.branches
            .iter()
            .flat_map(|branch| [branch.a, branch.b])
            .filter(|net| !self.nets.contains(net) && !cx.power().is_ground(*net))
            .collect()
    }

    /// The voltage of `at` and the resistance it is seen through, with `driven` held at its voltage and the rails at
    /// theirs. `None` when nothing holds the network, or a rail's voltage is not known.
    fn level(&self, cx: &Ctx, driven: Option<(NetId, f64)>, at: NetId) -> Option<(f64, f64)> {
        self.level_with(cx, driven, at, &|net| cx.power_tree().volts(net))
    }

    /// Whether a resistor of the network goes to a ground
    pub fn grounded(&self, cx: &Ctx) -> bool {
        self.branches
            .iter()
            .any(|branch| cx.power().is_ground(branch.a) || cx.power().is_ground(branch.b))
    }

    /// [`Network::level`] with each rail at the voltage `volts` gives it
    pub fn level_with(
        &self,
        cx: &Ctx,
        driven: Option<(NetId, f64)>,
        at: NetId,
        volts: &dyn Fn(NetId) -> Option<f64>,
    ) -> Option<(f64, f64)> {
        if let Some((net, volts)) = driven
            && net == at
        {
            return Some((volts, 0.0));
        }
        let free: Vec<NetId> = self
            .nets
            .iter()
            .copied()
            .filter(|net| driven.is_none_or(|(held, _)| held != *net))
            .collect();
        let row_of: BTreeMap<NetId, usize> =
            free.iter().enumerate().map(|(i, net)| (*net, i)).collect();
        let held = |net: NetId| match driven {
            Some((driver, volts)) if driver == net => Some(volts),
            _ if cx.power().is_ground(net) => Some(0.0),
            _ => volts(net),
        };
        let n = free.len();
        // Conductances, then the current each net takes from held nets, then a unit current into `at`
        let mut rows = vec![vec![0.0; n + 2]; n];
        for branch in &self.branches {
            let siemens = 1.0 / branch.ohms;
            for (own, far) in [(branch.a, branch.b), (branch.b, branch.a)] {
                let Some(&row) = row_of.get(&own) else {
                    continue;
                };
                rows[row][row] += siemens;
                match row_of.get(&far) {
                    Some(&column) => rows[row][column] -= siemens,
                    None => rows[row][n] += siemens * held(far)?,
                }
            }
        }
        let at = *row_of.get(&at)?;
        rows[at][n + 1] = 1.0;
        let solved = eliminate(rows)?;
        Some((solved[at][n], solved[at][n + 1]))
    }
}

/// Gauss-Jordan elimination of rows with their right-hand sides at the end; `None` for a network nothing holds
pub(crate) fn eliminate(mut rows: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    /// Siemens below which a net counts as held by nothing (a leak of 1 TΩ)
    const HELD_MIN: f64 = 1e-12;
    for column in 0..rows.len() {
        let best = (column..rows.len())
            .max_by(|x, y| rows[*x][column].abs().total_cmp(&rows[*y][column].abs()))?;
        rows.swap(column, best);
        let scale = rows[column][column];
        if scale.abs() < HELD_MIN {
            return None;
        }
        let pivot: Vec<f64> = rows[column].iter().map(|v| v / scale).collect();
        for (i, row) in rows.iter_mut().enumerate() {
            if i == column {
                continue;
            }
            let share = row[column];
            for (value, p) in row.iter_mut().zip(&pivot) {
                *value -= share * p;
            }
        }
        rows[column] = pivot;
    }
    Some(rows)
}

/// The logic pins on a network by how they drive
#[derive(Default)]
pub(super) struct Line {
    /// Outputs that drive both ways
    pub outputs: Vec<PinId>,
    /// Pins that may be outputs or inputs
    pub either: Vec<PinId>,
    open_drain: Vec<PinId>,
    pub inputs: Vec<PinId>,
    /// SDA or SCL: only ever pulled down, whatever the symbols say
    i2c: bool,
}

impl Line {
    pub fn on(cx: &Ctx, network: &Network) -> Line {
        let b = cx.board();
        let mut line = Line {
            i2c: cx
                .i2c()
                .buses
                .iter()
                .any(|bus| network.nets.contains(&bus.scl) || network.nets.contains(&bus.sda)),
            ..Line::default()
        };
        for pin in network.nets.iter().flat_map(|net| net_pins(b, *net)) {
            let Some(drive) = logic_drive(cx, pin) else {
                continue;
            };
            line.i2c |= b.pin(pin).name.split('/').any(|function| {
                let function = plain(function);
                matches!(
                    function.trim_end_matches(|c: char| c.is_ascii_digit()),
                    "SDA" | "SCL"
                )
            });
            match drive {
                Drive::PushPull | Drive::Tristate => line.outputs.push(pin),
                Drive::Bidirectional => line.either.push(pin),
                Drive::OpenDrain => line.open_drain.push(pin),
                Drive::Input => line.inputs.push(pin),
                Drive::OpenSource => {}
            }
        }
        line
    }

    /// Whether resistors alone make the high level
    pub fn pulled(&self) -> bool {
        self.i2c || self.outputs.is_empty() && !self.open_drain.is_empty()
    }

    /// The driver and receiver pins that make sense together, the parts of a pair different
    fn pairs(&self, cx: &Ctx) -> Vec<(PinId, PinId)> {
        let b = cx.board();
        let programmable = |pin: PinId| cx.classes().get(b.pin(pin).part).is_programmable();
        let data = |pin: PinId| cx.pins().what(pin) == Some(PinUse::Data);
        let mut out = Vec::new();
        if self.outputs.is_empty() {
            for driver in &self.either {
                out.extend(self.inputs.iter().map(|input| (*driver, *input)));
                // Which of two ports drives is the firmware's choice; a data bus is driven from both ends
                out.extend(
                    self.either
                        .iter()
                        .filter(|other| !(programmable(*driver) && programmable(**other)))
                        .filter(|other| data(*driver) || data(**other))
                        .map(|other| (*driver, *other)),
                );
            }
        } else {
            for driver in &self.outputs {
                let receivers = self.inputs.iter().chain(&self.either);
                out.extend(receivers.map(|receiver| (*driver, *receiver)));
            }
        }
        out.retain(|(driver, receiver)| b.pin(*driver).part != b.pin(*receiver).part);
        out
    }
}

/// Every input of the board with the high level each of its drivers gives it, where the driver's rail is known
pub(crate) fn links(cx: &Ctx) -> Vec<Link> {
    let b = cx.board();
    let mut out = Vec::new();
    let mut done: BTreeSet<NetId> = BTreeSet::new();
    let nets: BTreeSet<NetId> = cx
        .view()
        .fitted_components()
        .flat_map(|part| b.part(part).pins.iter().copied())
        .filter(|pin| logic_drive(cx, *pin).is_some())
        .filter_map(|pin| b.pin(pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .collect();
    for net in nets {
        if done.contains(&net) {
            continue;
        }
        let Some(network) = Network::around(cx, net) else {
            continue;
        };
        done.extend(&network.nets);
        let line = Line::on(cx, &network);
        if line.pulled() {
            pulled_links(cx, &network, &line, &mut out);
        } else {
            driven_links(cx, &network, &line, &mut out);
        }
    }
    out
}

fn pulled_links(cx: &Ctx, network: &Network, line: &Line, out: &mut Vec<Link>) {
    let rails = network.pull_up_rails(cx);
    if rails.is_empty() {
        return;
    }
    let open_drain = line.open_drain.iter().filter(|_| line.i2c);
    for &receiver in line.inputs.iter().chain(&line.either).chain(open_drain) {
        let Some(net) = cx.board().pin(receiver).net else {
            continue;
        };
        let Some((volts, ohms)) = network.level(cx, None, net) else {
            continue;
        };
        out.push(Link {
            driver: Driver::PullUp {
                rails: rails.clone(),
            },
            receiver,
            receiver_rail: rail(cx, receiver),
            volts,
            ohms,
            released: None,
        });
    }
}

fn driven_links(cx: &Ctx, network: &Network, line: &Line, out: &mut Vec<Link>) {
    let b = cx.board();
    let pulled_up = !network.pull_up_rails(cx).is_empty();
    for (driver, receiver) in line.pairs(cx) {
        let (Some(from), Some(to), Some(supply)) =
            (b.pin(driver).net, b.pin(receiver).net, rail(cx, driver))
        else {
            continue;
        };
        let Some((volts, ohms)) = network.level(cx, Some((from, supply.volts)), to) else {
            continue;
        };
        let released = (pulled_up && line.either.contains(&driver))
            .then(|| network.level(cx, None, to))
            .flatten()
            .map(|(volts, _)| volts);
        out.push(Link {
            driver: Driver::Pin {
                pin: driver,
                rail: supply,
            },
            receiver,
            receiver_rail: rail(cx, receiver),
            volts,
            ohms,
            released,
        });
    }
}

/// A limit of an input in volts, with its source
pub(crate) struct Limit {
    pub volts: f64,
    pub source: Provenance,
}

/// The high threshold of the link's input when the level stays below it. An assumed CMOS threshold counts in full
/// only for a logic family known to have one; any other part without data may have TTL levels, so `ttl_high` caps it.
pub(crate) fn too_low(cx: &Ctx, link: &Link, ttl_high: f64) -> Option<Limit> {
    let vih = cx.pins().get(link.receiver)?.vih.as_ref()?;
    let mut volts = vih
        .value
        .volts(link.receiver_rail.as_ref().map(|r| r.volts))?;
    let class = cx.classes().get(cx.board().pin(link.receiver).part);
    let cmos = matches!(class, PartClass::Logic { family: Some(_) });
    if vih.source.is_estimate() && !cmos {
        volts = volts.min(ttl_high);
    }
    let highest = link.released.map_or(link.volts, |r| r.max(link.volts));
    (highest < volts).then(|| Limit {
        volts,
        source: vih.source.clone(),
    })
}

/// How a resistor in the line excuses a level above an input's absolute maximum
#[derive(Clone, Copy)]
pub(crate) struct Relief {
    /// Amperes the input's own clamp diode may take
    pub own_clamp: f64,
    /// Ohms that a clamp diode on the board needs in front of it
    pub clamp_ohms: f64,
}

/// The absolute maximum of the link's input when the level goes over it and no resistor limits what flows. `None`
/// without the figure.
pub(crate) fn too_high(cx: &Ctx, link: &Link, relief: Relief) -> Option<Limit> {
    let abs_max = cx.pins().get(link.receiver)?.abs_max.as_ref()?;
    let volts = abs_max
        .value
        .volts(link.receiver_rail.as_ref().map(|r| r.volts))?;
    if link.volts <= volts || relieved(cx, link, abs_max, volts, relief) {
        return None;
    }
    Some(Limit {
        volts,
        source: abs_max.source.clone(),
    })
}

fn relieved(cx: &Ctx, link: &Link, abs_max: &Fact<Level>, limit: f64, relief: Relief) -> bool {
    let series = matches!(link.driver, Driver::Pin { .. });
    let own_clamp = matches!(abs_max.value, Level::AboveSupply(_));
    if series && own_clamp && link.volts - limit <= relief.own_clamp * link.ohms {
        return true;
    }
    let driven = match &link.driver {
        Driver::Pin { pin, rail } => cx.board().pin(*pin).net.map(|net| (net, rail.volts)),
        Driver::PullUp { .. } => None,
    };
    clamped(cx, link.receiver, driven, limit, relief.clamp_ohms)
}

/// Whether a diode on the board holds the line of an input at `limit` or below, with at least `ohms_min` between it
/// and what drives the line: the net `driven`, or the rails alone. The clamp may sit before a further series resistor.
pub(crate) fn clamped(
    cx: &Ctx,
    pin: PinId,
    driven: Option<(NetId, f64)>,
    limit: f64,
    ohms_min: f64,
) -> bool {
    let network = cx.board().pin(pin).net.and_then(|n| Network::around(cx, n));
    network.is_some_and(|network| {
        network.nets.iter().any(|net| {
            has_clamp(cx, *net, limit)
                && network
                    .level(cx, driven, *net)
                    .is_some_and(|(_, ohms)| ohms >= ohms_min)
        })
    })
}

/// Whether a diode holds the net at a rail no higher than `limit`, or a Zener diode not known to be above it does
fn has_clamp(cx: &Ctx, net: NetId, limit: f64) -> bool {
    cx.conduction()
        .edges_at(net)
        .any(|edge| match edge.element {
            Element::Diode => {
                edge.a == net && cx.power_tree().volts(edge.b).is_some_and(|v| v <= limit)
            }
            Element::Zener => {
                edge.b == net
                    && cx.power().is_ground(edge.a)
                    && breaks_down_by(cx, edge.part, limit)
            }
            _ => false,
        })
}

/// Whether a Zener diode or TVS to ground conducts at `limit`. One without a known voltage is taken to do so if it is
/// a Zener diode; a TVS is not, as it stands off more than a logic input takes.
fn breaks_down_by(cx: &Ctx, part: PartId, limit: f64) -> bool {
    let known = stays_off(cx, part).map(|stated| stated.volts).or_else(|| {
        let rating = rating(cx, part)?;
        Some(rating.breakdown_min.unwrap_or(rating.volts))
    });
    let tvs = matches!(
        cx.classes().get(part),
        PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. })
        }
    );
    known.map_or(!tvs, |volts| volts <= limit)
}

/// The links of one fault, the worst first: one driving part (or its pull-ups' rails) on one rail into one part
pub(crate) struct Fault {
    pub links: Vec<(Link, Limit)>,
}

/// Puts judged links together by the parts and rails they join
pub(crate) fn faults(cx: &Ctx, judged: Vec<(Link, Limit)>) -> Vec<Fault> {
    type Key = (Option<PartId>, BTreeSet<NetId>, PartId);
    let mut groups: BTreeMap<Key, Vec<(Link, Limit)>> = BTreeMap::new();
    for (link, limit) in judged {
        let rails = match &link.driver {
            Driver::Pin { rail, .. } => BTreeSet::from([rail.net]),
            Driver::PullUp { rails } => rails.clone(),
        };
        let key = (
            link.driver_part(cx),
            rails,
            cx.board().pin(link.receiver).part,
        );
        groups.entry(key).or_default().push((link, limit));
    }
    groups.into_values().map(Fault::of).collect()
}

impl Fault {
    /// Links judged as one fault, put in order
    pub fn of(mut links: Vec<(Link, Limit)>) -> Fault {
        let off = |(link, limit): &(Link, Limit)| (link.volts - limit.volts).abs();
        links.sort_by(|a, b| off(b).total_cmp(&off(a)));
        Fault { links }
    }

    /// `U1`, or `the pull-up to +5V`
    pub fn driver_text(&self, cx: &Ctx) -> String {
        match self.links.first().map(|(link, _)| &link.driver) {
            Some(Driver::Pin { pin, rail }) => format!(
                "{} on {}",
                designators(cx, [cx.board().pin(*pin).part]),
                cx.board().net(rail.net).name
            ),
            Some(Driver::PullUp { rails }) => {
                let names: Vec<&str> = rails
                    .iter()
                    .map(|net| cx.board().net(*net).name.as_str())
                    .collect();
                format!("the pull-up to {}", crate::text::and_list(&names))
            }
            None => String::new(),
        }
    }

    /// The pins that see the wrong level, with their names
    pub fn receivers_text(&self, cx: &Ctx) -> String {
        let pins: BTreeSet<PinId> = self.links.iter().map(|(link, _)| link.receiver).collect();
        pin_list(cx, &pins.into_iter().collect::<Vec<_>>())
    }

    /// The subjects of a finding on the fault, and the facts of its worst link; `limit` names the judged limit
    pub fn describe<'c, 'a>(
        &self,
        cx: &Ctx,
        mut f: FindingBuilder<'c, 'a>,
        limit: &str,
    ) -> FindingBuilder<'c, 'a> {
        let b = cx.board();
        for (link, _) in &self.links {
            f = f
                .parts(link.driver_part(cx))
                .part(b.pin(link.receiver).part)
                .nets(b.pin(link.receiver).net)
                .related_pins([link.receiver]);
        }
        let Some((link, worst)) = self.links.first() else {
            return f;
        };
        let mut rails: BTreeSet<NetId> = match &link.driver {
            Driver::Pin { rail, .. } => BTreeSet::from([rail.net]),
            Driver::PullUp { rails } => rails.clone(),
        };
        rails.extend(link.receiver_rail.iter().map(|rail| rail.net));
        for net in rails {
            f = rail_fact(cx, f.related_nets([net]), net);
        }
        let supplies = [link.driver_supply(), link.receiver_supply()];
        for (pin, rail) in supplies.into_iter().flatten() {
            f = f.fact(
                format!("{} supply", b.pin_name(pin)),
                &b.net(rail.net).name,
                rail.source.clone(),
            );
        }
        f.fact(
            format!("{} {limit}", b.pin_name(link.receiver)),
            format_si(worst.volts, Unit::Volt),
            worst.source.clone(),
        )
        .input("level", link.volts)
        .input(limit, worst.volts)
    }
}

/// The voltage of a rail with what states it
fn rail_fact<'c, 'a>(cx: &Ctx, f: FindingBuilder<'c, 'a>, net: NetId) -> FindingBuilder<'c, 'a> {
    match cx.power_tree().voltage(net) {
        Some(fact) => f.fact(
            format!("{} voltage", cx.board().net(net).name),
            format_si(fact.value.0.nominal, Unit::Volt),
            fact.source.clone(),
        ),
        None => f,
    }
}
