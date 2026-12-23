//! The pins of a controller as the circuit wires them: function, direction, levels, pulls and the far ends.

use super::query::{Direction, FarEnd, Function, Group, OutsidePull, PinNet, PinRow, Told};
use super::rom::{NOT_USED, RomUse, rom_uses};
use better_erc::Config;
use better_erc::analysis::conduction::{Conduction, Limits, Mode};
use better_erc::analysis::graph::net_pins;
use better_erc::analysis::names::{base, interface_signals, normalised, uart_pin, uart_words};
use better_erc::analysis::pins::{Drive, Pin, PinUse, Pins};
use better_erc::analysis::power::is_auto_name;
use better_erc::analysis::pull::{Pull, pulls};
use better_erc::analysis::value::format_si;
use better_erc::analysis::{Feeds, PartClass, Values};
use better_erc::model::part_data::{
    Figure, InnerPull, McuPins, PeripheralSignal, PullSide, ResetRole, ResetState,
};
use better_erc::model::{
    Board, BoardId, EcadPinType, NetId, PartId, PinId, PinInst, Provenance, Subject, Unit, View,
    natural_cmp,
};
use better_erc::parts::db::{BoardParts, mcu_pins};
use better_erc::workspace::query::Named;
use better_erc::workspace::{Circuit, ItemRef, Snapshot};
use std::collections::BTreeSet;

/// A circuit with the analyses the snapshot does not keep
pub(super) struct Wiring<'s> {
    snapshot: &'s Snapshot,
    circuit: &'s Circuit,
    values: Values,
    feeds: Feeds,
    pins: Pins,
    mcu: McuPins,
    parts: BoardParts,
    conduction: Conduction,
}

impl<'s> Wiring<'s> {
    /// Works out the analyses, and says which part files of the project could not be used
    pub(super) fn of(snapshot: &'s Snapshot, circuit: &'s Circuit) -> (Wiring<'s>, Vec<String>) {
        let view = circuit.view();
        let (classes, power) = (&circuit.analyses.classes, &circuit.analyses.power);
        let mut config = Config::default();
        let read = config.read_part_files(&snapshot.dir);
        let mut unread: Vec<String> = read.err().into_iter().collect();
        let parts = BoardParts::of(view, &config.part_files);
        unread.extend(
            parts
                .errors
                .iter()
                .map(|e| format!("{}: {}", e.file, e.message)),
        );
        let mcu = mcu_pins(view);
        let values = Values::of(view, classes);
        let pins = Pins::of(view, classes, power, &parts.entries, &mcu);
        let wiring = Wiring {
            feeds: Feeds::of(view, classes, &values, power),
            conduction: Conduction::of(view, classes, &values, power, &pins),
            snapshot,
            circuit,
            values,
            pins,
            mcu,
            parts,
        };
        let notes = unread
            .into_iter()
            .map(|e| format!("{}: part data was left out: {e}", snapshot.project));
        (wiring, notes.collect())
    }

    fn view(&self) -> View<'_> {
        self.circuit.view()
    }

    fn board(&self) -> &Board {
        self.circuit.on()
    }

    fn item(&self, subject: Subject) -> ItemRef {
        self.snapshot
            .item(self.circuit.origin(subject))
            .expect("a circuit's items are those of the snapshot's design")
    }

    /// The board of the snapshot that a part is on
    pub(super) fn board_of(&self, part: PartId) -> BoardId {
        self.circuit
            .origin(Subject::Part(self.circuit.board, part))
            .board()
    }

    pub(super) fn part(&self, part: PartId) -> Named {
        Named {
            item: self.item(Subject::Part(self.circuit.board, part)),
            name: self.board().part(part).designator.clone(),
        }
    }

    pub(super) fn value(&self, part: PartId) -> Option<String> {
        let text = self.view().value_text(part)?.trim();
        (!matches!(text, "" | "~")).then(|| text.to_owned())
    }

    fn class(&self, part: PartId) -> PartClass {
        self.circuit.analyses.classes.get(part)
    }

    fn pin(&self, pin: PinId) -> Named {
        let p = self.board().pin(pin);
        Named {
            item: self.item(Subject::Pin(self.circuit.board, pin)),
            name: format!("{}.{}", self.board().part(p.part).designator, p.number),
        }
    }

    fn net(&self, net: NetId) -> PinNet {
        let member = |(board, net): &(BoardId, NetId)| {
            self.snapshot
                .item(Subject::Net(*board, *net))
                .expect("a member of a circuit's net is a net of the snapshot's design")
        };
        PinNet {
            net: Named {
                item: self.item(Subject::Net(self.circuit.board, net)),
                name: self.net_name(net).to_owned(),
            },
            members: self.circuit.members(net).iter().map(member).collect(),
        }
    }

    fn net_name(&self, net: NetId) -> &str {
        &self.board().net(net).name
    }

    fn volts(&self, net: NetId) -> Option<f64> {
        self.circuit.analyses.power.volts(net)
    }

    /// Whether the vendor's pin data has the controller, so that the checks of its pins look at it
    pub(super) fn has_vendor_pins(&self, part: PartId) -> bool {
        let mut pins = self.board().part(part).pins.iter();
        pins.any(|pin| self.mcu.pins.contains_key(pin) || self.mcu.reset_roles.contains_key(pin))
    }

    /// The pins of a controller, in no order
    pub(super) fn pins(&self, part: PartId) -> Vec<PinRow> {
        let rom = self
            .parts
            .get(part)
            .and_then(|entry| rom_uses(self.board(), part, entry));
        let pins = self.board().part(part).pins.iter();
        pins.map(|pin| self.row(*pin, rom.as_ref())).collect()
    }

    fn row(&self, id: PinId, rom: Option<&RomUse>) -> PinRow {
        let p = self.board().pin(id);
        let blank = Pin::default();
        let model = self.pins.get(id).unwrap_or(&blank);
        let what = model.what.as_ref().map(|f| f.value);
        let roles = self.mcu.at_reset(id);
        let net = p.net.filter(|net| self.others_on(id, *net));
        let (ends, pulls) = match net {
            Some(net) if !self.circuit.analyses.power.is_power_net(net) => {
                (self.far_ends(id, net), self.pulls_on(net))
            }
            _ => (Vec::new(), Vec::new()),
        };
        let is_supply = what.is_some_and(carries_no_signal) || has_supply_type(p);
        let group = match (is_supply, roles.is_empty(), net) {
            (true, ..) => Group::Supply,
            (_, false, _) => Group::Reset,
            (_, _, None) => Group::Free,
            _ => Group::Used,
        };
        let function = match is_supply {
            true => Told::missing("The pin carries no signal"),
            false => self.function(id, net, &ends),
        };
        let direction = match is_supply {
            true => Told::missing("The pin carries no signal"),
            false => self.direction(&function, roles, &ends),
        };
        let supply = match is_supply {
            true => p.net,
            false => model.supply.as_ref().map(|f| f.value),
        };
        PinRow {
            pin: self.pin(id),
            number: p.number.clone(),
            port: p.name.clone(),
            group,
            is_free: net.is_none() && !is_supply,
            function,
            alternates: self
                .mcu
                .pins
                .get(&id)
                .map(|m| m.signals.iter().map(with_af).collect()),
            direction,
            roles: roles.iter().map(|r| role_name(*r)).collect(),
            reset: match is_supply {
                true => Told::missing("The pin carries no signal"),
                false => self
                    .tied_level(net)
                    .unwrap_or_else(|| reset_level(model, net, &pulls, &ends)),
            },
            rom: rom_cell(id, rom),
            pull_inside: self.pull_inside(id, model),
            supply_net: supply.map(|net| self.net_name(net).to_owned()),
            volts: supply_volts(supply.map(|net| (self.net_name(net), self.volts(net)))),
            limits: limits(model, supply.and_then(|net| self.volts(net))),
            net: net.map(|net| self.net(net)),
            pulls_outside: pulls,
            far: ends.into_iter().map(|e| e.shown).collect(),
            findings: Vec::new(),
        }
    }

    /// Whether anything but `pin` is on `net`
    fn others_on(&self, pin: PinId, net: NetId) -> bool {
        net_pins(self.board(), net).any(|p| p != pin)
            || self.circuit.analyses.power.is_power_net(net)
    }

    /// The level of a pin that is wired to a supply or to ground
    fn tied_level(&self, net: Option<NetId>) -> Option<Told<String>> {
        let net = net?;
        let power = &self.circuit.analyses.power;
        let level = match (power.is_ground(net), power.is_power_net(net)) {
            (true, _) => "low",
            (_, true) => "high",
            _ => return None,
        };
        let why = format!("Wired to {}", self.net_name(net));
        Some(Told::known(level.to_owned(), why))
    }

    fn pulls_on(&self, net: NetId) -> Vec<OutsidePull> {
        let (classes, power) = (&self.circuit.analyses.classes, &self.circuit.analyses.power);
        let found = pulls(self.view(), classes, &self.values, power, &self.feeds, net);
        let shown = |side: &'static str, pull: &Pull| OutsidePull {
            side,
            ohms: pull
                .ohms(classes, &self.values)
                .map(|o| format_si(o, Unit::Ohm)),
            part: self.part(pull.part),
            to: self.net_name(pull.to).to_owned(),
        };
        let up = found.up.iter().map(|p| shown("up", p));
        let down = found.down.iter().map(|p| shown("down", p));
        let switched = found.switched.iter().map(|p| shown("switched up", p));
        up.chain(down).chain(switched).collect()
    }

    /// What the signal of `pin` ends at: ICs, connectors, LEDs, transistors, switches, over the parts that pass it
    fn far_ends(&self, pin: PinId, net: NetId) -> Vec<End> {
        let power = &self.circuit.analyses.power;
        let paths = self
            .conduction
            .reach(power, net, Mode::Logic, Limits::default());
        let mut ways: Vec<(NetId, Vec<PartId>)> = vec![(net, Vec::new())];
        for path in &paths {
            if !power.is_power_net(path.end) {
                ways.push((path.end, self.conduction.parts(path).collect()));
            }
        }
        let mut found: Vec<(PinId, &[PartId])> = Vec::new();
        for (net, over) in &ways {
            for far in net_pins(self.board(), *net) {
                let part = self.board().pin(far).part;
                let is_end = far != pin
                    && self.view().fitted(part)
                    && ends_a_signal(self.class(part))
                    && !over.contains(&part);
                if is_end && !found.iter().any(|(p, _)| *p == far) {
                    found.push((far, over));
                }
            }
        }
        // A buffer on the way is what the signal goes through, not where it ends
        let passed: BTreeSet<PartId> = found.iter().flat_map(|(_, o)| o.iter().copied()).collect();
        found.retain(|(far, _)| !passed.contains(&self.board().pin(*far).part));
        let mut ends: Vec<End> = found
            .into_iter()
            .map(|(far, over)| self.end(far, over))
            .collect();
        ends.sort_by(|a, b| {
            let hops = a.shown.through.len().cmp(&b.shown.through.len());
            hops.then_with(|| natural_cmp(&a.shown.pin.name, &b.shown.pin.name))
        });
        ends
    }

    fn end(&self, far: PinId, over: &[PartId]) -> End {
        let p = self.board().pin(far);
        let class = self.class(p.part);
        let name = |part: PartId| {
            let designator = &self.board().part(part).designator;
            match self.values.get(part).value {
                Some(ohms) if self.class(part) == PartClass::Resistor => {
                    format!("{designator} {}", format_si(ohms, Unit::Ohm))
                }
                _ => designator.clone(),
            }
        };
        End {
            class,
            what: self.pins.what(far),
            drive: self.pins.drive(far),
            shown: FarEnd {
                pin: self.pin(far),
                signal: (!matches!(p.name.as_str(), "" | "~") && p.name != p.number)
                    .then(|| p.name.clone()),
                part: self
                    .value(p.part)
                    .or_else(|| (class != PartClass::Unknown).then(|| class.describe())),
                through: over.iter().map(|part| name(*part)).collect(),
            },
        }
    }

    fn function(&self, id: PinId, net: Option<NetId>, ends: &[End]) -> Told<Function> {
        let p = self.board().pin(id);
        let roles = self.mcu.at_reset(id);
        let signals = self.mcu.pins.get(&id).map(|m| m.signals.as_slice());
        if let Some(alt) = &p.alt {
            return Told::known(
                chosen(alt, signals.unwrap_or_default()),
                "Chosen on the symbol in the schematic",
            );
        }
        // A pin with a role and nothing else to be: NRST, a BOOT0 of its own
        if let (Some(role), None) = (roles.first(), signals) {
            let why = "The pin has no other function";
            return Told::known(plain(role_name(*role)), why);
        }
        let Some(net) = net else {
            return Told::missing("Nothing is connected to the pin");
        };
        let net_name = Some(self.net_name(net)).filter(|n| !is_auto_name(n));
        let far: Vec<&str> = ends
            .iter()
            .filter_map(|e| e.shown.signal.as_deref())
            .collect();
        let named = guessed(signals.unwrap_or_default(), net_name, &far);
        if named.value.is_some() {
            return named;
        }
        let names: Vec<&str> = net_name.into_iter().chain(far).collect();
        let debug = roles
            .iter()
            .filter(|r| r.is_debug())
            .find(|r| names.iter().any(|n| names_role(n, **r)));
        if let Some(role) = debug {
            return Told::guess(plain(role_name(*role)), "By the name of the net or far pin");
        }
        match ends.iter().find(|e| e.takes_a_level()) {
            Some(end) if named.why == NO_NAME => Told::guess(
                plain("GPIO"),
                format!("{} takes or gives a plain level", end.shown.pin.name),
            ),
            _ => named,
        }
    }

    fn direction(
        &self,
        function: &Told<Function>,
        roles: &[ResetRole],
        ends: &[End],
    ) -> Told<Direction> {
        if let Some(f) = &function.value {
            let role = roles.iter().find(|r| role_name(**r) == f.name);
            if let Some(direction) = role.map(|r| role_direction(*r)).or_else(|| signal_way(f)) {
                return Told {
                    value: Some(direction),
                    why: format!("The direction of {}", f.name),
                    is_guess: function.is_guess,
                };
            }
        }
        let ways: BTreeSet<bool> = ends.iter().filter_map(End::takes_a_drive).collect();
        let far = ends.first().map(|e| e.shown.pin.name.as_str());
        match (ways.first(), ways.len(), far) {
            (Some(true), 1, _) => Told::guess(Direction::Out, "Every far end is an input"),
            (Some(false), 1, _) => Told::guess(Direction::In, "The far end drives the net"),
            (Some(_), _, _) => Told::missing("The net has both inputs and drivers at its far ends"),
            (None, _, Some(far)) => Told::missing(format!(
                "Neither a function nor {far} says which way the signal goes"
            )),
            (None, _, None) => Told::missing("Nothing at a far end says which way it goes"),
        }
    }

    fn pull_inside(&self, id: PinId, model: &Pin) -> Told<String> {
        if let Some(pull) = &model.pull {
            return Told {
                value: Some(pull_text(&pull.value)),
                why: format!("Always on. {}", source(&pull.source)),
                is_guess: pull.source.is_estimate(),
            };
        }
        let at_reset = model.reset.as_ref().and_then(|f| match f.value {
            ResetState::PullUp => Some(("up", &f.source)),
            ResetState::PullDown => Some(("down", &f.source)),
            _ => None,
        });
        if let Some((text, from)) = at_reset {
            return Told::known(
                text.to_owned(),
                format!(
                    "On at reset, until the firmware sets the pin. {}",
                    source(from)
                ),
            );
        }
        match self.parts.get(self.board().pin(id).part) {
            Some(entry) => Told::missing(format!(
                "{} in {} states no pull for this pin",
                entry.entry, entry.file
            )),
            None => Told::missing("There is no part data for this controller"),
        }
    }
}

/// A far end with what tells its direction
struct End {
    shown: FarEnd,
    class: PartClass,
    what: Option<PinUse>,
    drive: Option<Drive>,
}

impl End {
    /// Whether the part there works with a level and not with a protocol
    fn takes_a_level(&self) -> bool {
        self.class.is_led()
            || self.class.is_switch()
            || self.class.is_transistor()
            || matches!(
                self.what,
                Some(
                    PinUse::Enable { .. }
                        | PinUse::OutputEnable { .. }
                        | PinUse::Reset { .. }
                        | PinUse::WriteProtect { .. }
                        | PinUse::Hold { .. }
                        | PinUse::Standby { .. }
                        | PinUse::PowerGood
                        | PinUse::Interrupt
                        | PinUse::Mode
                        | PinUse::Direction
                )
            )
    }

    /// `true` for an input, `false` for a driver, `None` when it may be either
    fn takes_a_drive(&self) -> Option<bool> {
        if self.class.is_led() || self.what == Some(PinUse::Gate) || self.what == Some(PinUse::Base)
        {
            return Some(true);
        }
        if self.class.is_switch() {
            return Some(false);
        }
        match (self.what, self.drive?) {
            (Some(PinUse::Interrupt | PinUse::PowerGood), _) => Some(false),
            (_, Drive::Input) => Some(true),
            (_, Drive::PushPull | Drive::OpenDrain | Drive::OpenSource) => Some(false),
            (_, Drive::Tristate | Drive::Bidirectional) => None,
        }
    }
}

/// Parts a signal ends at. Resistors, capacitors and what else only shapes it are on its way.
fn ends_a_signal(class: PartClass) -> bool {
    class.is_ic()
        || class.is_connector()
        || class.is_led()
        || class.is_switch()
        || class.is_transistor()
        || matches!(
            class,
            PartClass::Crystal
                | PartClass::Relay
                | PartClass::SolidStateRelay
                | PartClass::Motor
                | PartClass::Solenoid
                | PartClass::TestPoint
                | PartClass::Unknown
        )
}

/// Supplies, grounds and pins the maker tells to leave alone
fn carries_no_signal(what: PinUse) -> bool {
    matches!(
        what,
        PinUse::Supply
            | PinUse::Ground
            | PinUse::PowerOutput
            | PinUse::SwitchNode
            | PinUse::Bootstrap
            | PinUse::InternalSupply
            | PinUse::Reference
            | PinUse::ExposedPad
            | PinUse::NoConnect
    )
}

fn has_supply_type(pin: &PinInst) -> bool {
    let etype = pin.etype.get();
    matches!(etype, Some(EcadPinType::PowerIn | EcadPinType::PowerOut))
}

fn plain(name: &str) -> Function {
    Function {
        name: name.to_owned(),
        interface: None,
        af: None,
    }
}

fn full_name(s: &PeripheralSignal) -> String {
    format!("{}_{}", s.peripheral, s.signal)
}

fn with_af(s: &PeripheralSignal) -> String {
    match s.af {
        Some(af) => format!("{} (AF{af})", full_name(s)),
        None => full_name(s),
    }
}

fn of_signal(s: &PeripheralSignal) -> Function {
    Function {
        name: full_name(s),
        interface: Some(s.peripheral.clone()),
        af: s.af,
    }
}

/// The function an alternate of the symbol names: `PB6/USART1_TX`
fn chosen(alt: &str, signals: &[PeripheralSignal]) -> Function {
    let parts: Vec<&str> = alt.split('/').map(str::trim).collect();
    let known = parts
        .iter()
        .find_map(|name| signals.iter().find(|s| full_name(s) == *name));
    match known {
        Some(signal) => of_signal(signal),
        None => plain(parts.last().unwrap_or(&alt)),
    }
}

const NO_NAME: &str =
    "The schematic chooses no function, and no name at the net or its far ends tells one";

/// The one signal of a pin that the names of its net and far pins fit
fn guessed(signals: &[PeripheralSignal], net: Option<&str>, far: &[&str]) -> Told<Function> {
    let net_text = net.map(normalised).unwrap_or_default();
    let is_named = |text: String| !text.is_empty() && net_text.contains(&text);
    let mut fits: Vec<&PeripheralSignal> = signals
        .iter()
        .filter(|s| is_named(normalised(&full_name(s))))
        .collect();
    if fits.is_empty() {
        let names = || net.map(base).into_iter().chain(far.iter().copied());
        fits = signals
            .iter()
            .filter(|s| names().any(|n| fits_name(s, n)))
            .collect();
    }
    let of_named: Vec<&PeripheralSignal> = fits
        .iter()
        .copied()
        .filter(|s| is_named(normalised(&s.peripheral)))
        .collect();
    if !of_named.is_empty() {
        fits = of_named;
    }
    match fits[..] {
        [] => Told::missing(NO_NAME),
        [one] => {
            let why = "By the names of the net and its far pins; the schematic does not choose it";
            Told::guess(of_signal(one), why)
        }
        _ => {
            let names: Vec<String> = fits.iter().map(|s| full_name(s)).collect();
            Told::missing(format!(
                "The names fit {}; the schematic does not choose one",
                names.join(" and ")
            ))
        }
    }
}

/// Whether a net or far pin called `name` can carry the signal. A UART's lines may be named from either end.
fn fits_name(signal: &PeripheralSignal, name: &str) -> bool {
    let full = full_name(signal);
    if uart_pin(&full).is_some() {
        return !uart_words(name).is_empty();
    }
    let own = interface_signals([full.as_str()]);
    interface_signals([name])
        .iter()
        .any(|n| own.iter().any(|o| n.fits(*o)))
}

/// `NRST` for the reset input: what a role is called in the table
fn role_name(role: ResetRole) -> &'static str {
    match role {
        ResetRole::Reset => "NRST",
        ResetRole::Boot0 => "BOOT0",
        ResetRole::Boot0Ignored => "BOOT0 (ignored)",
        ResetRole::BootLow => "BOOT (low)",
        ResetRole::Swdio => "SWDIO",
        ResetRole::Swclk => "SWCLK",
        ResetRole::Jtdi => "JTDI",
        ResetRole::Jtdo => "JTDO",
        ResetRole::Jtrst => "NJTRST",
    }
}

fn role_direction(role: ResetRole) -> Direction {
    match role {
        ResetRole::Swdio => Direction::Both,
        ResetRole::Jtdo => Direction::Out,
        _ => Direction::In,
    }
}

/// Whether a net or pin name has the word of a debug role (`TMS` for SWDIO)
fn names_role(name: &str, role: ResetRole) -> bool {
    let words: &[&str] = match role {
        ResetRole::Swdio => &["SWDIO", "TMS", "JTMS"],
        ResetRole::Swclk => &["SWCLK", "SWDCLK", "SWCK", "TCK", "JTCK"],
        ResetRole::Jtdi => &["TDI", "JTDI"],
        ResetRole::Jtdo => &["TDO", "JTDO", "SWO"],
        ResetRole::Jtrst => &["TRST", "NTRST", "NJTRST"],
        _ => &[],
    };
    base(name)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| words.iter().any(|r| w.eq_ignore_ascii_case(r)))
}

/// The direction a function has by itself; a timer channel may be either
fn signal_way(f: &Function) -> Option<Direction> {
    let interface = f.interface.as_deref()?;
    let signal = f.name.strip_prefix(interface)?.trim_start_matches('_');
    if interface.starts_with("ADC") {
        return Some(Direction::AnalogIn);
    }
    if interface.starts_with("DAC") {
        return Some(Direction::AnalogOut);
    }
    Some(match signal {
        "TX" | "SCK" | "MOSI" | "NSS" | "RTS" | "DE" | "MCO" => Direction::Out,
        "RX" | "MISO" | "CTS" => Direction::In,
        "SDA" | "SCL" | "DP" | "DM" | "IO" => Direction::Both,
        _ => return None,
    })
}

/// The level from power-up until the firmware sets the pin
fn reset_level(
    model: &Pin,
    net: Option<NetId>,
    pulls: &[OutsidePull],
    ends: &[End],
) -> Told<String> {
    let state = model.reset.as_ref();
    let driven = state.and_then(|f| match f.value {
        ResetState::High => Some(("high", f)),
        ResetState::Low => Some(("low", f)),
        _ => None,
    });
    if let Some((level, fact)) = driven {
        let why = format!("The controller drives it. {}", source(&fact.source));
        return Told::known(level.to_owned(), why);
    }
    if let Some(end) = ends.iter().find(|e| e.drive == Some(Drive::PushPull)) {
        return Told::missing(format!("{} drives the net", end.shown.pin.name));
    }
    let inner = model.pull.as_ref().map(|f| f.value.side).or_else(|| {
        state.and_then(|f| match f.value {
            ResetState::PullUp => Some(PullSide::Up),
            ResetState::PullDown => Some(PullSide::Down),
            _ => None,
        })
    });
    let outer: BTreeSet<&str> = pulls.iter().map(|p| p.side).collect();
    let up = inner == Some(PullSide::Up) || outer.contains("up");
    let down = inner == Some(PullSide::Down) || outer.contains("down");
    let by = match (pulls.first(), inner) {
        (Some(pull), _) => format!("{} pulls it to {}", pull.part.name, pull.to),
        (None, Some(_)) => "The pull inside the controller holds it".to_owned(),
        (None, None) => String::new(),
    };
    let level = match (up, down) {
        (true, true) => return Told::missing("One pull holds it high and another one low"),
        (true, false) => "high",
        (false, true) => "low",
        (false, false) => {
            return match state.map(|f| f.value) {
                Some(ResetState::HighZ | ResetState::Analog)
                    if net.is_none() || ends.is_empty() =>
                {
                    Told::known("floats".to_owned(), "High impedance, and nothing pulls it")
                }
                Some(_) => {
                    Told::missing("High impedance, and the far end is not known to drive it")
                }
                None => Told::missing(
                    "The part data does not say what the pin does at reset, and nothing pulls it",
                ),
            };
        }
    };
    match state {
        Some(_) => Told::known(level.to_owned(), by),
        None if inner.is_some() => Told::known(level.to_owned(), by),
        None => Told::guess(
            level.to_owned(),
            format!("{by}. The part data does not say whether the pin drives at reset"),
        ),
    }
}

fn rom_cell(pin: PinId, rom: Option<&RomUse>) -> Told<String> {
    let Some(rom) = rom else {
        return Told::missing("The part data does not say which pins the ROM bootloader uses");
    };
    match (rom.pins.get(&pin), rom.unsure.get(&pin)) {
        (Some((text, doc)), _) => Told::known(text.clone(), doc.clone()),
        (None, Some(why)) => Told::missing(why.clone()),
        (None, None) => Told::known(NOT_USED.to_owned(), rom.rest.clone()),
    }
}

fn pull_text(pull: &InnerPull) -> String {
    let side = match pull.side {
        PullSide::Up => "up",
        PullSide::Down => "down",
    };
    match pull.ohms.as_ref().and_then(figure) {
        Some(ohms) => format!("{side} {}", format_si(ohms, Unit::Ohm)),
        None => side.to_owned(),
    }
}

fn figure(figure: &Figure) -> Option<f64> {
    figure.typ.or(figure.min).or(figure.max)
}

fn supply_volts(supply: Option<(&str, Option<f64>)>) -> Told<f64> {
    match supply {
        Some((net, Some(volts))) => Told::known(volts, format!("The supply of the pin is {net}")),
        Some((net, None)) => Told::missing(format!(
            "The supply of the pin is {net}, whose voltage nothing states"
        )),
        None => Told::missing("Nothing says which supply the pin's levels refer to"),
    }
}

/// The highest voltage and the currents, as the part data states them
fn limits(model: &Pin, supply: Option<f64>) -> Told<String> {
    let mut said = Vec::new();
    let mut from = BTreeSet::new();
    if let Some(volts) = model.highest_volts(supply) {
        said.push(format!("at most {}", format_si(volts.value, Unit::Volt)));
        from.insert(source(&volts.source));
    }
    let currents = [
        ("sinks", &model.sink_current),
        ("current at most", &model.current_max),
    ];
    for (what, fact) in currents {
        if let Some(fact) = fact {
            said.push(format!("{what} {}", format_si(fact.value, Unit::Ampere)));
            from.insert(source(&fact.source));
        }
    }
    if said.is_empty() {
        return Told::missing("The part data states no limits of the pin");
    }
    let from: Vec<String> = from.into_iter().collect();
    Told::known(said.join(", "), from.join("; "))
}

/// Where a fact is from, in words
fn source(source: &Provenance) -> String {
    match source {
        Provenance::PartDb { file, entry } => format!("Part data: {entry} in {file}"),
        Provenance::Datasheet { doc } => doc.clone(),
        Provenance::Vendor { name } => format!("From the {name}"),
        Provenance::Derived { rule } => format!("Worked out: {rule}"),
        Provenance::Assumed { rule } => format!("Assumed: {rule}"),
        other => format!("From {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(peripheral: &str, signal: &str) -> PeripheralSignal {
        PeripheralSignal {
            peripheral: peripheral.to_owned(),
            signal: signal.to_owned(),
            af: Some(1),
        }
    }

    fn name(told: &Told<Function>) -> Option<&str> {
        Some(told.value.as_ref()?.name.as_str())
    }

    #[test]
    fn a_name_that_fits_one_signal_is_a_guess() {
        let signals = [signal("I2C1", "SDA"), signal("USART1", "RX")];
        let told = guessed(&signals, Some("/SENSOR_SDA"), &[]);
        assert_eq!(name(&told), Some("I2C1_SDA"));
        assert!(told.is_guess);
        let told = guessed(&signals, None, &["TXD"]);
        assert_eq!(name(&told), Some("USART1_RX"));
    }

    #[test]
    fn a_name_that_fits_two_signals_tells_both_and_picks_none() {
        let signals = [signal("USART2", "TX"), signal("LPUART1", "TX")];
        let told = guessed(&signals, Some("GPS_TX"), &[]);
        assert_eq!(told.value, None);
        assert!(
            told.why.contains("USART2_TX and LPUART1_TX"),
            "{}",
            told.why
        );
        let told = guessed(&signals, Some("LPUART1_TXD"), &[]);
        assert_eq!(name(&told), Some("LPUART1_TX"));
    }

    #[test]
    fn a_name_of_no_interface_tells_nothing() {
        let told = guessed(&[signal("TIM1", "CH1")], Some("LED"), &["A"]);
        assert_eq!(told, Told::missing(NO_NAME));
    }

    #[test]
    fn an_alternate_the_vendor_lists_has_its_interface() {
        let signals = [signal("USART1", "TX")];
        let f = chosen("PB6/USART1_TX", &signals);
        assert_eq!(f.interface.as_deref(), Some("USART1"));
        assert_eq!(signal_way(&f), Some(Direction::Out));
        assert_eq!(chosen("PA1/PP", &signals), plain("PP"));
    }
}
