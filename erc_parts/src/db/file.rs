//! The part files: their text read into entries. Each entry is read and checked on its own, so that one mistake
//! costs one entry and is reported with its key.

use super::pattern::Pattern;
use super::pin_merge;
use super::{Bound, FIGURES, PartFileError};
use erc_model::PartClass;
use erc_model::part_data::{
    Behaviour, BiasCurve, CardDetect, ClockOutputs, CoilData, ConfigPins, CurrentLimit, Erratum,
    ErratumWhen, EthernetPhy, Exclusive, Figure, FuelGauge, GateDriver, I2cData, Magnetics,
    OneWire, OptoChannel, PartData, PinData, PoweredDevice, PulsePower, RadioData, Required,
    RequiredKind, RequiredTo, RgmiiSkew, RomInterface, Selection, StrapWindow, SupplyOrder, UsbHub,
};
use erc_model::passive::PassiveParam;
use serde::Deserialize;
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;
use toml::Value;

/// One `[[part]]` table
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartTable {
    name: String,
    #[serde(default, rename = "match")]
    patterns: Vec<String>,
    #[serde(default)]
    class: Option<String>,
    #[serde(default)]
    figures: BTreeMap<String, Figure>,
    #[serde(default, rename = "pin")]
    pins: Vec<PinData>,
    #[serde(default)]
    required: Vec<Required>,
    #[serde(default)]
    output_select: Vec<Selection>,
    #[serde(default)]
    reverse_blocked: Option<Behaviour>,
    #[serde(default)]
    load_disconnect: Option<Behaviour>,
    #[serde(default)]
    light_load_skips: Option<Behaviour>,
    #[serde(default)]
    i2c_stretch_unsupported: Option<Behaviour>,
    #[serde(default)]
    supply_order: Vec<SupplyOrder>,
    #[serde(default)]
    i2c: Option<I2cData>,
    #[serde(default)]
    gate_driver: Option<GateDriver>,
    #[serde(default)]
    fuel_gauge: Option<FuelGauge>,
    #[serde(default)]
    current_limit: Option<CurrentLimit>,
    #[serde(default)]
    pulse_power: Option<PulsePower>,
    #[serde(default)]
    card_detect: Option<CardDetect>,
    #[serde(default)]
    radio: Option<RadioData>,
    #[serde(default)]
    ethernet_phy: Option<EthernetPhy>,
    #[serde(default)]
    magnetics: Option<Magnetics>,
    #[serde(default)]
    clock_outputs: Option<ClockOutputs>,
    #[serde(default)]
    powered_device: Option<PoweredDevice>,
    #[serde(default)]
    one_wire: Option<OneWire>,
    #[serde(default, rename = "coil")]
    coils: Vec<CoilData>,
    #[serde(default, rename = "optocoupler")]
    optocouplers: Vec<OptoChannel>,
    #[serde(default)]
    exclusive: Vec<Exclusive>,
    #[serde(default)]
    passive: BTreeMap<String, erc_model::part_data::StatedParam>,
    #[serde(default)]
    bias: Option<BiasCurve>,
    #[serde(default, rename = "erratum")]
    errata: Vec<Erratum>,
    #[serde(default)]
    config_pins: Vec<ConfigPins>,
    #[serde(default)]
    usb_hub: Option<UsbHub>,
    #[serde(default, rename = "rom_interface")]
    rom_interfaces: Vec<RomInterface>,
    #[serde(default, rename = "variant")]
    variants: Vec<VariantTable>,
}

/// One `[[part.variant]]` table
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantTable {
    #[serde(rename = "match")]
    patterns: Vec<String>,
    figures: BTreeMap<String, Figure>,
}

/// Part numbers of an entry with figures of their own
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub patterns: Vec<Pattern>,
    pub figures: BTreeMap<String, Figure>,
}

/// An entry as its file gives it
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub file: String,
    pub name: String,
    /// The texts of the file's `[docs]`, which name the maker
    pub docs: Vec<String>,
    /// Its own patterns, without those of its variants
    pub patterns: Vec<Pattern>,
    pub data: PartData,
    pub variants: Vec<Variant>,
}

/// The longest literal prefix among the patterns that fit
fn longest<'a>(patterns: impl IntoIterator<Item = &'a Pattern>, number: &str) -> Option<usize> {
    patterns
        .into_iter()
        .filter(|p| p.matches(number))
        .map(|p| p.literal)
        .max()
}

impl Entry {
    /// Every pattern that brings a part to this entry: its own and those of its variants
    pub fn all_patterns(&self) -> impl Iterator<Item = &Pattern> {
        self.patterns
            .iter()
            .chain(self.variants.iter().flat_map(|v| &v.patterns))
    }

    /// The longest literal prefix the entry matches a part number with
    pub fn matches(&self, number: &str) -> Option<usize> {
        longest(self.all_patterns(), number)
    }

    /// The data of a part number: the entry's, with the figures of the variant that matches it best laid over;
    /// two variants that match equally well give none of theirs
    pub fn data_of(&self, number: &str) -> PartData {
        let mut data = self.data.clone();
        let fits: Vec<(usize, &Variant)> = self
            .variants
            .iter()
            .filter_map(|v| Some((longest(&v.patterns, number)?, v)))
            .collect();
        let best = fits.iter().map(|(literal, _)| *literal).max();
        let mut best = fits.iter().filter(|(literal, _)| Some(*literal) == best);
        if let (Some((_, variant)), None) = (best.next(), best.next()) {
            data.figures.extend(variant.figures.clone());
        }
        data.errata.retain(|e| {
            let fits = |text: &String| Pattern::parse(text).is_ok_and(|p| p.matches(number));
            e.patterns.is_empty() || e.patterns.iter().any(fits)
        });
        data
    }
}

/// Reads one file: its good entries, and an error for each entry or key that is not
pub fn read(file: &str, text: &str, errors: &mut Vec<PartFileError>) -> Vec<Entry> {
    let mut error = |key: &str, message: String| {
        errors.push(PartFileError {
            file: file.to_owned(),
            key: key.to_owned(),
            message,
        });
    };
    let mut table = match text.parse::<toml::Table>() {
        Ok(table) => table,
        Err(e) => {
            let place = e.to_string().lines().next().unwrap_or_default().to_owned();
            error("", format!("{place}: {}", e.message()));
            return Vec::new();
        }
    };
    let docs: BTreeMap<String, String> = match table.remove("docs").map(Value::try_into) {
        Some(Ok(docs)) => docs,
        Some(Err(e)) => {
            error("docs", one_line(&e));
            return Vec::new();
        }
        None => BTreeMap::new(),
    };
    let parts = match table.remove("part") {
        Some(Value::Array(parts)) => parts,
        Some(_) => {
            error("part", "expected `[[part]]` tables".to_owned());
            Vec::new()
        }
        None => {
            error("part", "the file has no `[[part]]`".to_owned());
            Vec::new()
        }
    };
    for key in table.keys() {
        error(
            key,
            "unknown key: a part file has `docs` and `part`".to_owned(),
        );
    }
    let mut out: Vec<Entry> = Vec::new();
    for (i, value) in parts.into_iter().enumerate() {
        let name = value.get("name").and_then(Value::as_str);
        let key = name.map_or_else(|| format!("part[{i}]"), |n| format!("part.{n}"));
        let pin_tables = pin_merge::tables(&value);
        let part: PartTable = match value.try_into() {
            Ok(part) => part,
            Err(e) => {
                error(&key, one_line(&e));
                continue;
            }
        };
        if out.iter().any(|e| e.name == part.name) {
            error(&key, "a second entry of this name".to_owned());
            continue;
        }
        let mut problems = Problems {
            docs: &docs,
            found: Vec::new(),
        };
        let entry = problems.entry(file, part, &pin_tables);
        if problems.found.is_empty() {
            out.push(entry);
        }
        for (at, message) in problems.found {
            error(&format!("{key}.{at}"), message);
        }
    }
    out
}

/// An error of a value on one line, with the key TOML names on a line of its own
fn one_line(e: &toml::de::Error) -> String {
    e.to_string().lines().collect::<Vec<_>>().join(" ")
}

/// What is wrong with an entry, by key
struct Problems<'a> {
    docs: &'a BTreeMap<String, String>,
    found: Vec<(String, String)>,
}

impl Problems<'_> {
    fn add(&mut self, key: impl Into<String>, message: impl Into<String>) {
        self.found.push((key.into(), message.into()));
    }

    fn entry(&mut self, file: &str, part: PartTable, pin_tables: &[toml::Table]) -> Entry {
        if part.name.trim().is_empty() {
            self.add("name", "empty");
        }
        if part.patterns.is_empty() && part.variants.is_empty() {
            self.add("match", "no pattern: the entry matches no part");
        }
        let patterns = self.patterns("match", &part.patterns);
        let class = part.class.as_deref().and_then(|text| self.class(text));
        self.figures("figures", &part.figures);
        for (i, pin) in part.pins.iter().enumerate() {
            self.pin(&format!("pin[{i}]"), pin);
        }
        let pins = pin_merge::merge(pin_tables).unwrap_or_else(|mistakes| {
            self.found.extend(mistakes);
            Vec::new()
        });
        for (i, required) in part.required.iter().enumerate() {
            self.required(&format!("required[{i}]"), required);
        }
        for (i, selection) in part.output_select.iter().enumerate() {
            self.selection(&format!("output_select[{i}]"), selection);
        }
        for (i, exclusive) in part.exclusive.iter().enumerate() {
            let key = format!("exclusive[{i}]");
            if exclusive.peripherals.len() < 2
                || exclusive.peripherals.iter().any(|p| p.trim().is_empty())
            {
                self.add(format!("{key}.peripherals"), "fewer than two names");
            }
            if exclusive.share.trim().is_empty() {
                self.add(format!("{key}.share"), "empty");
            }
            self.doc(&key, &exclusive.doc);
        }
        for (name, stated) in &part.passive {
            let key = format!("passive.{name}");
            match PassiveParam::from_name(name) {
                None => self.add(key.as_str(), "unknown parameter"),
                Some(param) => {
                    if let Err(e) = param.check(stated.is.clone()) {
                        self.add(key.as_str(), e);
                    }
                }
            }
            self.doc(&key, &stated.doc);
        }
        if let Some(curve) = &part.bias {
            self.bias(curve);
        }
        if let Some(i2c) = &part.i2c {
            self.i2c("i2c", i2c);
        }
        if let Some(driver) = &part.gate_driver {
            self.gate_driver("gate_driver", driver);
        }
        if let Some(gauge) = &part.fuel_gauge {
            self.fuel_gauge("fuel_gauge", gauge);
        }
        if let Some(limit) = &part.current_limit {
            self.current_limit("current_limit", limit);
        }
        if let Some(curve) = &part.pulse_power {
            self.pulse_power(curve);
        }
        if let Some(detect) = &part.card_detect {
            if detect.pads == 0 {
                self.add("card_detect.pads", "the contact has no pad");
            }
            self.doc("card_detect", &detect.doc);
        }
        if let Some(radio) = &part.radio {
            self.names("radio.ports", &radio.ports);
            self.doc("radio", &radio.doc);
        }
        self.supplies(&part);
        self.ethernet(&part);
        self.errata(&part.errata);
        self.config_pins(&part.config_pins);
        if let Some(hub) = &part.usb_hub {
            self.usb_hub(hub);
        }
        self.rom_interfaces(&part.rom_interfaces);
        if let Some(device) = &part.one_wire {
            self.one_wire("one_wire", device);
        }
        for (i, coil) in part.coils.iter().enumerate() {
            let key = format!("coil[{i}]");
            self.pads(&format!("{key}.pads"), &coil.pads);
            self.figure(&format!("{key}.ohms"), &coil.ohms);
        }
        for (i, channel) in part.optocouplers.iter().enumerate() {
            let key = format!("optocoupler[{i}]");
            self.pads(&format!("{key}.led"), &channel.led);
            if let Some(transistor) = &channel.transistor {
                self.pads(&format!("{key}.transistor"), transistor);
            }
            self.doc(&key, &channel.doc);
        }
        let variants = part
            .variants
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let key = format!("variant[{i}]");
                if v.patterns.is_empty() {
                    self.add(format!("{key}.match"), "no pattern");
                }
                self.figures(&format!("{key}.figures"), &v.figures);
                Variant {
                    patterns: self.patterns(&format!("{key}.match"), &v.patterns),
                    figures: v.figures,
                }
            })
            .collect();
        Entry {
            file: file.to_owned(),
            name: part.name,
            docs: self.docs.values().cloned().collect(),
            patterns,
            data: PartData {
                class,
                figures: part.figures,
                pins,
                required: part.required,
                output_select: part.output_select,
                reverse_blocked: part.reverse_blocked,
                load_disconnect: part.load_disconnect,
                light_load_skips: part.light_load_skips,
                i2c_stretch_unsupported: part.i2c_stretch_unsupported,
                supply_order: part.supply_order,
                exclusive: part.exclusive,
                passive: part.passive,
                bias: part.bias,
                errata: part.errata,
                config_pins: part.config_pins,
                usb_hub: part.usb_hub,
                rom_interfaces: part.rom_interfaces,
                i2c: part.i2c,
                gate_driver: part.gate_driver,
                fuel_gauge: part.fuel_gauge,
                current_limit: part.current_limit,
                pulse_power: part.pulse_power,
                card_detect: part.card_detect,
                radio: part.radio,
                ethernet_phy: part.ethernet_phy,
                magnetics: part.magnetics,
                clock_outputs: part.clock_outputs,
                powered_device: part.powered_device,
                one_wire: part.one_wire,
                coils: part.coils,
                optocouplers: part.optocouplers,
            },
            variants,
        }
    }

    /// A curve from 0 V up that does not rise by more than a little above the nominal value
    fn bias(&mut self, curve: &BiasCurve) {
        let volts = curve.left.iter().map(|p| p[0]);
        if curve.left.len() < 2
            || curve.left[0][0] != 0.0
            || !volts.clone().zip(volts.skip(1)).all(|(a, b)| a < b)
        {
            self.add("bias.left", "points from 0 V up, two at least");
        }
        if !curve.left.iter().all(|p| p[1] > 0.0 && p[1] <= 1.2) {
            self.add("bias.left", "each fraction left is above 0 and at most 1.2");
        }
        self.doc("bias", &curve.doc);
    }

    fn class(&mut self, text: &str) -> Option<PartClass> {
        let class = PartClass::stated(text);
        if class.is_none() {
            let known: Vec<String> = PartClass::stated_classes().map(|c| c.describe()).collect();
            self.add(
                "class",
                format!("unknown class `{text}`, known are {}", known.join(", ")),
            );
        }
        class
    }

    fn patterns(&mut self, key: &str, texts: &[String]) -> Vec<Pattern> {
        let mut out = Vec::new();
        for text in texts {
            match Pattern::parse(text) {
                Ok(p) => out.push(p),
                Err(e) => self.add(key, format!("`{text}`: {e}")),
            }
        }
        out
    }

    fn figures(&mut self, key: &str, figures: &BTreeMap<String, Figure>) {
        for (name, figure) in figures {
            let key = format!("{key}.{name}");
            self.figure(&key, figure);
            let Some(known) = FIGURES.iter().find(|f| f.key == name) else {
                self.add(key, "unknown figure");
                continue;
            };
            let missing = match known.bound {
                Bound::Any => None,
                Bound::Min => figure.min.is_none().then_some("min"),
                Bound::Max => figure.max.is_none().then_some("max"),
            };
            if let Some(missing) = missing {
                self.add(key, format!("this figure is given as `{missing}`"));
            }
        }
    }

    /// A value given, finite, in order, with its document
    fn figure(&mut self, key: &str, figure: &Figure) {
        let given: Vec<f64> = [figure.min, figure.typ, figure.max]
            .into_iter()
            .flatten()
            .collect();
        if given.is_empty() {
            self.add(key, "none of `min`, `typ` and `max`");
        }
        if given.iter().any(|v| !v.is_finite()) {
            self.add(key, "not a finite number");
        }
        if given.windows(2).any(|w| w[0] > w[1]) {
            self.add(key, "`min`, `typ` and `max` out of order");
        }
        self.doc(key, &figure.doc);
    }

    fn names(&mut self, key: &str, names: &[String]) {
        if names.is_empty() || names.iter().any(|n| n.trim().is_empty()) {
            self.add(key, "a pin name is missing or empty");
        }
    }

    /// Two different pad numbers
    fn pads(&mut self, key: &str, pads: &[String; 2]) {
        if pads.iter().any(|p| p.trim().is_empty()) {
            self.add(key, "a pad number is empty");
        } else if pads[0] == pads[1] {
            self.add(key, "one pad for both ends");
        }
    }

    fn pin(&mut self, key: &str, pin: &PinData) {
        self.names(&format!("{key}.names"), &pin.names);
        if pin.supply.as_ref().is_some_and(|s| s.trim().is_empty()) {
            self.add(format!("{key}.supply"), "empty");
        }
        // Levels of different kinds are compared at a supply every logic part takes
        let at = |level: Option<erc_model::part_data::Level>| level?.volts(Some(3.3));
        if let (Some(vil), Some(vih)) = (at(pin.vil), at(pin.vih))
            && vil > vih
        {
            self.add(format!("{key}.vil"), "above `vih`");
        }
        for (name, amps) in [
            ("leakage", pin.leakage),
            ("sink_current", pin.sink_current),
            ("current_max", pin.current_max),
        ] {
            if amps.is_some_and(|a| !a.is_finite() || a <= 0.0) {
                self.add(format!("{key}.{name}"), "not a current above zero");
            }
        }
        for (name, amps) in [
            ("source_current", &pin.source_current),
            ("backup_current", &pin.backup_current),
        ] {
            let Some(amps) = amps else {
                continue;
            };
            let key = format!("{key}.{name}");
            self.figure(&key, amps);
            let given = [amps.min, amps.typ, amps.max];
            if given.into_iter().flatten().any(|a| a <= 0.0) {
                self.add(key, "not a current above zero");
            }
        }
        if pin.ramp_end.is_some_and(|v| !v.is_finite() || v <= 0.0) {
            self.add(format!("{key}.ramp_end"), "not a voltage above zero");
        }
        if let Some(pull) = &pin.pull {
            self.doc(&format!("{key}.pull"), &pull.doc);
            if let Some(ohms) = &pull.ohms {
                self.figure(&format!("{key}.pull.ohms"), ohms);
            }
        }
        if let Some(strap) = &pin.strap {
            self.windows(&format!("{key}.strap.windows"), &strap.windows);
        }
        if let Some(input) = &pin.lvds_input {
            if input.pair.trim().is_empty() {
                self.add(
                    format!("{key}.lvds_input.pair"),
                    "a pin name is missing or empty",
                );
            }
            if let Some(ohms) = &input.termination {
                self.figure(&format!("{key}.lvds_input.termination"), ohms);
            }
        }
        self.doc(key, &pin.doc);
    }

    /// Named pins, and a current and a voltage above zero
    fn one_wire(&mut self, key: &str, device: &OneWire) {
        for (name, pin) in [
            ("data", Some(&device.data)),
            ("supply", device.supply.as_ref()),
        ] {
            if pin.is_some_and(|p| p.trim().is_empty()) {
                self.add(format!("{key}.{name}"), "a pin name is missing or empty");
            }
        }
        for (name, value) in [("current", device.current), ("volts_min", device.volts_min)] {
            if !value.is_finite() || value <= 0.0 {
                self.add(format!("{key}.{name}"), "not above zero");
            }
        }
        self.doc(key, &device.doc);
    }

    /// Shares of the supply, lowest first and apart
    fn windows(&mut self, key: &str, windows: &[StrapWindow]) {
        if !windows
            .iter()
            .all(|w| w.min >= 0.0 && w.max <= 1.0 && w.min < w.max)
        {
            self.add(key, "a window is not a range of shares of the supply");
        }
        if windows.windows(2).any(|w| w[0].max >= w[1].min) {
            self.add(key, "the windows overlap or are not lowest first");
        }
    }

    /// Named pins with a rule each, and resistances above zero
    fn config_pins(&mut self, config: &[ConfigPins]) {
        for (i, group) in config.iter().enumerate() {
            let key = format!("config_pins[{i}]");
            self.names(&format!("{key}.pins"), &group.pins);
            if group.pull.is_none() && group.pull_down_max.is_none() {
                self.add(&*key, "neither `pull` nor `pull_down_max`");
            }
            if group
                .pull_down_max
                .is_some_and(|m| !m.is_finite() || m <= 0.0)
            {
                self.add(
                    format!("{key}.pull_down_max"),
                    "not a resistance above zero",
                );
            }
            self.doc(&key, &group.doc);
        }
    }

    /// Named pins, and a strap pin that is one of the mode pins
    fn usb_hub(&mut self, hub: &UsbHub) {
        for (name, pins) in [
            ("upstream", &hub.upstream),
            ("mode", &hub.mode),
            ("non_removable", &hub.non_removable),
        ] {
            self.names(&format!("usb_hub.{name}"), pins);
        }
        for port in &hub.ports {
            self.names("usb_hub.ports", port);
        }
        self.names(
            "usb_hub.vbus_detect",
            std::slice::from_ref(&hub.vbus_detect),
        );
        if !hub.mode.contains(&hub.straps_when_low) {
            self.add("usb_hub.straps_when_low", "not a pin of `mode`");
        }
        self.doc("usb_hub", &hub.doc);
    }

    /// Named interfaces, and driven pins that are pins of theirs
    fn rom_interfaces(&mut self, interfaces: &[RomInterface]) {
        for (i, interface) in interfaces.iter().enumerate() {
            let key = format!("rom_interface[{i}]");
            if interface.name.trim().is_empty() {
                self.add(format!("{key}.name"), "empty");
            }
            self.names(&format!("{key}.pins"), &interface.pins);
            if !interface
                .drives_high
                .iter()
                .all(|p| interface.pins.contains(p))
            {
                self.add(format!("{key}.drives_high"), "not a pin of `pins`");
            }
            self.doc(&key, &interface.doc);
        }
    }

    /// Named pins, patterns that read, and texts for the finding
    fn errata(&mut self, errata: &[Erratum]) {
        for (i, erratum) in errata.iter().enumerate() {
            let key = format!("erratum[{i}]");
            for (name, text) in [
                ("id", &erratum.id),
                ("effect", &erratum.effect),
                ("fix", &erratum.fix),
            ] {
                if text.trim().is_empty() {
                    self.add(format!("{key}.{name}"), "empty");
                }
            }
            self.patterns(&format!("{key}.match"), &erratum.patterns);
            let when = format!("{key}.when");
            match &erratum.when {
                ErratumWhen::SwitchedHigh {
                    pins,
                    pull_down_max,
                } => {
                    self.names(&when, pins);
                    if !pull_down_max.is_finite() || *pull_down_max <= 0.0 {
                        self.add(when, "`pull_down_max` is not a resistance above zero");
                    }
                }
                ErratumWhen::BesideCrystal { crystal, signal } => {
                    self.names(&when, crystal);
                    self.names(&when, signal);
                }
                ErratumWhen::BusWithoutHeldReset { bus, reset } => {
                    self.names(&when, bus);
                    self.names(&when, std::slice::from_ref(reset));
                }
                ErratumWhen::I2cController => {}
            }
            self.doc(&key, &erratum.doc);
        }
    }

    /// The documents of what a converter does while it is off or idle, and the named pins of each supply order
    fn supplies(&mut self, part: &PartTable) {
        for (key, behaviour) in [
            ("reverse_blocked", &part.reverse_blocked),
            ("load_disconnect", &part.load_disconnect),
            ("light_load_skips", &part.light_load_skips),
            ("i2c_stretch_unsupported", &part.i2c_stretch_unsupported),
        ] {
            if let Some(behaviour) = behaviour {
                self.doc(key, &behaviour.doc);
            }
        }
        for (i, order) in part.supply_order.iter().enumerate() {
            let key = format!("supply_order[{i}]");
            self.names(&format!("{key}.first"), &order.first);
            self.names(&format!("{key}.then"), &order.then);
            self.doc(&key, &order.doc);
        }
    }

    /// Named pins and documents of an Ethernet PHY, its magnetics, a differential clock and a PoE powered device
    fn ethernet(&mut self, part: &PartTable) {
        if let Some(phy) = &part.ethernet_phy {
            self.names("ethernet_phy.lines", &phy.lines);
            if phy.series_outputs.is_empty() == phy.series_resistor.is_some() {
                self.add(
                    "ethernet_phy.series_resistor",
                    "given without `series_outputs`, or missing beside it",
                );
            }
            if let Some(ohms) = &phy.series_resistor {
                self.figure("ethernet_phy.series_resistor", ohms);
            }
            for (name, skew) in [
                ("rgmii_tx_delay", &phy.rgmii_tx_delay),
                ("rgmii_rx_delay", &phy.rgmii_rx_delay),
            ] {
                if let Some(skew) = skew {
                    self.skew(&format!("ethernet_phy.{name}"), skew);
                }
            }
            self.doc("ethernet_phy", &phy.doc);
        }
        if let Some(magnetics) = &part.magnetics {
            self.names("magnetics.phy_taps", &magnetics.phy_taps);
            for (i, winding) in magnetics.windings.iter().enumerate() {
                let key = format!("magnetics.windings[{i}]");
                self.pads(&format!("{key}.phy"), &winding.phy);
                self.pads(&format!("{key}.cable"), &winding.cable);
            }
            self.doc("magnetics", &magnetics.doc);
        }
        if let Some(clock) = &part.clock_outputs {
            self.names("clock_outputs.pins", &clock.pins);
            self.doc("clock_outputs", &clock.doc);
        }
        let Some(device) = &part.powered_device else {
            return;
        };
        self.names("powered_device.inputs", &device.inputs);
        self.names(
            "powered_device.output",
            std::slice::from_ref(&device.output),
        );
        for (name, resistor) in [
            ("detection", &device.detection),
            ("classification", &device.classification),
        ] {
            let Some(resistor) = resistor else {
                continue;
            };
            let key = format!("powered_device.{name}");
            self.names(&key, &[resistor.pin.clone(), resistor.to.clone()]);
            self.figure(&format!("{key}.ohms"), &resistor.ohms);
        }
        self.doc("powered_device", &device.doc);
    }

    /// Delays from 0 up, each with one list of modes per strap pin
    fn skew(&mut self, key: &str, skew: &RgmiiSkew) {
        if !skew.straps.is_empty() {
            self.names(&format!("{key}.straps"), &skew.straps);
            self.windows(&format!("{key}.windows"), &skew.windows);
        }
        for (i, row) in skew.delays.iter().enumerate() {
            let key = format!("{key}.delays[{i}]");
            if !row.ns.is_finite() || row.ns < 0.0 {
                self.add(format!("{key}.ns"), "not a number from 0");
            }
            if row.modes.len() != skew.straps.len()
                || row
                    .modes
                    .iter()
                    .flatten()
                    .any(|m| *m == 0 || *m > skew.windows.len())
            {
                self.add(
                    format!("{key}.modes"),
                    "one list of modes, counted from 1 up to the number of `windows`, for each pin of `straps`",
                );
            }
        }
        if skew.delays.is_empty() {
            self.add(format!("{key}.delays"), "no delay given");
        }
        self.doc(key, &skew.doc);
    }

    fn required(&mut self, key: &str, required: &Required) {
        self.names(&format!("{key}.pins"), &required.pins);
        if let RequiredTo::Pin(name) = &required.to
            && name.trim().is_empty()
        {
            self.add(format!("{key}.to"), "a pin name is missing or empty");
        }
        if let Some(value) = &required.value {
            if required.kind == RequiredKind::Tie {
                self.add(format!("{key}.value"), "a tie has no value");
            }
            self.figure(&format!("{key}.value"), value);
        }
        let judged = matches!(
            required.kind,
            RequiredKind::Capacitor | RequiredKind::Resistor
        );
        if !judged && !required.select.is_empty() {
            self.add(
                format!("{key}.select"),
                "only a capacitor or a resistor is selected by its kind",
            );
        }
        for (i, selection) in required.select.iter().enumerate() {
            self.selection(&format!("{key}.select[{i}]"), selection);
        }
        self.doc(key, &required.doc);
    }

    fn selection(&mut self, key: &str, selection: &Selection) {
        if let Some(mistake) = selection.mistake() {
            self.add(key, mistake);
        }
        self.doc(key, &selection.doc);
    }

    /// Named outputs, and a named pin at each end of a bootstrap capacitor
    fn gate_driver(&mut self, key: &str, driver: &GateDriver) {
        self.names(&format!("{key}.outputs"), &driver.outputs);
        for (i, bootstrap) in driver.bootstraps.iter().enumerate() {
            let key = format!("{key}.bootstrap[{i}]");
            for (end, name) in [("pin", &bootstrap.pin), ("switch", &bootstrap.switch)] {
                if name.trim().is_empty() {
                    self.add(format!("{key}.{end}"), "a pin name is missing or empty");
                }
            }
            self.doc(&key, &bootstrap.doc);
        }
        self.doc(key, &driver.doc);
    }

    /// A named pin at each end of the sense resistor
    fn fuel_gauge(&mut self, key: &str, gauge: &FuelGauge) {
        for (end, name) in [
            ("battery_pin", &gauge.battery_pin),
            ("load_pin", &gauge.load_pin),
        ] {
            if name.trim().is_empty() {
                self.add(format!("{key}.{end}"), "a pin name is missing or empty");
            }
        }
        self.doc(key, &gauge.doc);
    }

    /// A curve with longer and longer pulses that never stands more power
    fn pulse_power(&mut self, curve: &PulsePower) {
        let points = &curve.watts;
        let falls = points
            .iter()
            .zip(points.iter().skip(1))
            .all(|(a, b)| a[0] < b[0] && a[1] >= b[1]);
        if points.len() < 2 || !falls {
            self.add(
                "pulse_power.watts",
                "two points or more, longer pulses with less power",
            );
        }
        if !points.iter().flatten().all(|v| v.is_finite() && *v > 0.0) {
            self.add("pulse_power.watts", "not a number above zero");
        }
        self.doc("pulse_power", &curve.doc);
    }

    /// Named pins, formulas and resistances above zero
    fn current_limit(&mut self, key: &str, limit: &CurrentLimit) {
        let mut pins = vec![("pin", &limit.pin), ("output", &limit.output)];
        if let Some(sense) = &limit.sense {
            pins.extend(sense.pins.iter().map(|name| ("sense.pins", name)));
        }
        for (end, name) in pins {
            if name.trim().is_empty() {
                self.add(format!("{key}.{end}"), "a pin name is missing or empty");
            }
        }
        let formulas = [
            ("min", limit.min.as_ref()),
            ("typ", Some(&limit.typ)),
            ("max", limit.max.as_ref()),
        ];
        let mut numbers: Vec<(&str, f64)> = formulas
            .into_iter()
            .filter_map(|(name, formula)| Some((name, formula?)))
            .flat_map(|(name, f)| [(name, f.amps_at_1k), (name, f.power)])
            .collect();
        numbers.extend(limit.sense.as_ref().map(|s| ("sense.ohms", s.ohms)));
        for (name, number) in numbers {
            if !number.is_finite() || number <= 0.0 {
                self.add(format!("{key}.{name}"), "not a number above zero");
            }
        }
        for (name, figure) in [("range", &limit.range), ("resistor", &limit.resistor)] {
            if let Some(figure) = figure {
                self.figure(&format!("{key}.{name}"), figure);
            }
        }
        self.doc(key, &limit.doc);
    }

    /// Addresses within 7 bits, strap pins with something to add, named channels
    fn i2c(&mut self, key: &str, i2c: &I2cData) {
        for (i, strap) in i2c.straps.iter().enumerate() {
            let key = format!("{key}.strap[{i}]");
            if strap.pin.trim().is_empty() {
                self.add(format!("{key}.pin"), "a pin name is missing or empty");
            }
            if strap.shares().next().is_none() {
                self.add(&*key, "no connection of the pin adds anything");
            }
            if strap
                .resistors
                .iter()
                .any(|r| !r.ohms.is_finite() || r.ohms <= 0.0)
            {
                self.add(format!("{key}.resistors"), "not a resistance above zero");
            }
        }
        let added: u32 = i2c
            .straps
            .iter()
            .filter_map(|s| s.shares().max())
            .map(u32::from)
            .sum();
        if i2c.count == 0 {
            self.add(format!("{key}.count"), "the part answers to no address");
        }
        let last = u32::from(i2c.address) + added + u32::from(i2c.count.saturating_sub(1));
        if last > 0x7F || i2c.shared.iter().any(|a| *a > 0x7F) {
            self.add(
                format!("{key}.address"),
                "above 0x7F: give the 7-bit address",
            );
        }
        if let Some(channels) = &i2c.channels {
            let names: Vec<String> = channels.pins.iter().flatten().cloned().collect();
            self.names(&format!("{key}.channels.pins"), &names);
            self.doc(&format!("{key}.channels"), &channels.doc);
        }
        if let Some(stretches) = &i2c.stretches {
            self.doc(&format!("{key}.stretches"), &stretches.doc);
        }
        self.doc(key, &i2c.doc);
    }

    /// `SLVSAG6D table 6.5 p. 6`: a document of the file's `[docs]`, then the place in it
    fn doc(&mut self, key: &str, doc: &str) {
        let mut words = doc.split_whitespace();
        let key = format!("{key}.doc");
        match words.next() {
            None => self.add(key, "no document named"),
            Some(id) if !self.docs.contains_key(id) => {
                self.add(key, format!("document `{id}` is not in `[docs]`"));
            }
            Some(_) if words.next().is_none() => {
                self.add(key, "no table or page after the document");
            }
            Some(_) => {}
        }
    }
}

/// Pairs of patterns, one from each of two entries, that could match one part number equally well
#[cfg(test)]
pub fn ties(entries: &[Entry]) -> BTreeSet<(&str, &str)> {
    let mut out = BTreeSet::new();
    for (i, a) in entries.iter().enumerate() {
        for b in &entries[i + 1..] {
            for p in a.all_patterns() {
                for q in b.all_patterns() {
                    if p.literal == q.literal && p.overlaps(q) {
                        out.insert((p.text.as_str(), q.text.as_str()));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::part_data::{DetectSwitch, SenseLeg};

    const FILE: &str = r#"
[docs]
DS1 = "Example regulator, rev. A"

[[part]]
name = "EX100"
match = ["EX100*"]

[part.figures]
vin = { min = 2.0, max = 5.5, doc = "DS1 table 1 p. 3" }

[[part.pin]]
names = ["EN"]
vih = { volts = 0.9 }
vil = { volts = 0.4 }
when_open = "forbidden"
doc = "DS1 table 2 p. 4"

[[part.required]]
pins = ["BST"]
kind = "capacitor"
to = { pin = "SW" }
value = { typ = 100e-9, doc = "DS1 table 1 p. 3" }
doc = "DS1 section 7 p. 9"

[[part.variant]]
match = ["EX10033*"]
figures.vout = { typ = 3.3, doc = "DS1 ordering p. 12" }
"#;

    fn errors_of(text: &str) -> (usize, Vec<String>) {
        let mut errors = Vec::new();
        let entries = read("ex.toml", text, &mut errors);
        (
            entries.len(),
            errors.iter().map(ToString::to_string).collect(),
        )
    }

    #[test]
    fn an_entry_and_its_variant() {
        let mut errors = Vec::new();
        let entries = read("ex.toml", FILE, &mut errors);
        assert_eq!(errors, []);
        let e = &entries[0];
        assert_eq!((e.name.as_str(), e.file.as_str()), ("EX100", "ex.toml"));
        assert_eq!(e.matches("EX100ADJ"), Some(5));
        assert_eq!(e.matches("EX10033DBVR"), Some(7));
        assert_eq!(e.matches("EX200"), None);
        assert!(!e.data_of("EX100ADJ").figures.contains_key("vout"));
        let data = e.data_of("EX10033DBVR");
        assert_eq!(data.figures["vout"].typ, Some(3.3));
        assert_eq!(data.figures["vin"].max, Some(5.5));
        assert_eq!(data.required[0].to, RequiredTo::Pin("SW".to_owned()));
    }

    #[test]
    fn mistakes_name_file_and_key() {
        for (from, to, key) in [
            ("vin = ", "vim = ", "part.EX100.figures.vim"),
            ("min = 2.0", "min = 9.0", "part.EX100.figures.vin"),
            (
                "DS1 table 1 p. 3\" }\n\n",
                "DS2 p. 3\" }\n\n",
                "part.EX100.figures.vin.doc",
            ),
            ("DS1 table 2 p. 4", "DS1", "part.EX100.pin[0].doc"),
            ("[\"EN\"]", "[\"\"]", "part.EX100.pin[0].names"),
            ("volts = 0.4", "volts = 1.4", "part.EX100.pin[0].vil"),
            ("[\"EX100*\"]", "[\"*\"]", "part.EX100.match"),
            ("when_open", "if_open", "part.EX100"),
        ] {
            let text = FILE.replacen(from, to, 1);
            assert_ne!(text, FILE, "{from}");
            let (entries, errors) = errors_of(&text);
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors
                    .iter()
                    .any(|e| e.starts_with(&format!("ex.toml: {key}: "))),
                "{key}: {errors:?}"
            );
        }
    }

    #[test]
    fn a_stated_class() {
        let with = |class: &str| {
            let line = format!("name = \"EX100\"\nclass = \"{class}\"\n");
            FILE.replacen("name = \"EX100\"\n", &line, 1)
        };
        let mut errors = Vec::new();
        let entries = read("ex.toml", &with("load switch"), &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.class, Some(PartClass::LoadSwitch));
        let (entries, errors) = errors_of(&with("switch for loads"));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.class: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_pin_in_two_tables() {
        let second = |key: &str| {
            let table = format!("[[part.pin]]\nnames = [\"EN\"]\n{key}\ndoc = \"DS1 p. 5\"\n\n");
            FILE.replacen("[[part.required]]", &format!("{table}[[part.required]]"), 1)
        };
        let mut errors = Vec::new();
        let entries = read("ex.toml", &second("fail_safe = true"), &mut errors);
        assert_eq!(errors, []);
        let [pin] = &entries[0].data.pins[..] else {
            panic!("{:?}", entries[0].data.pins);
        };
        assert!(pin.vih.is_some() && pin.fail_safe == Some(true));
        let (entries, errors) = errors_of(&second("vih = { volts = 1.2 }"));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.pin[1].vih: "),
            "{errors:?}"
        );
    }

    #[test]
    fn an_i2c_address() {
        let i2c = r#"
[part.i2c]
address = 0x70
count = 2
channels = { pins = [["SC0", "SD0"], ["SC1", "SD1"]], together = true, doc = "DS1 p. 5" }
doc = "DS1 table 4 p. 6"

[[part.i2c.strap]]
pin = "A1"
low = 0
high = 2
resistors = [{ ohms = 4700.0, adds = 4 }]

[[part.required]]
"#;
        let text = FILE.replacen("\n[[part.required]]\n", i2c, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let data = entries[0].data.i2c.as_ref().unwrap();
        assert_eq!((data.address, data.count), (0x70, 2));
        assert_eq!(data.straps[0].shares().collect::<Vec<_>>(), [0, 2, 4]);
        for (from, to, key) in [
            ("0x70", "0xE0", "i2c.address"),
            ("adds = 4", "adds = 15", "i2c.address"),
            ("count = 2", "count = 0", "i2c.count"),
            ("ohms = 4700.0", "ohms = 0.0", "i2c.strap[0].resistors"),
            ("\"SD1\"", "\"\"", "i2c.channels.pins"),
            ("\"A1\"", "\" \"", "i2c.strap[0].pin"),
            ("DS1 table 4 p. 6", "DS1", "i2c.doc"),
        ] {
            let text = text.replacen(from, to, 1);
            let (entries, errors) = errors_of(&text);
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors
                    .iter()
                    .any(|e| e.starts_with(&format!("ex.toml: part.EX100.{key}: "))),
                "{key}: {errors:?}"
            );
        }
    }

    #[test]
    fn peripherals_that_exclude_each_other() {
        let table = r#"[[part.exclusive]]
peripherals = ["USB", "CAN"]
share = "one SRAM"
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", table, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.exclusive[0].peripherals, ["USB", "CAN"]);
        let (entries, errors) = errors_of(&text.replacen(", \"CAN\"", "", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.exclusive[0].peripherals: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_card_detect_switch() {
        let switch = r#"[part.card_detect]
closes_to = "shell"
pads = 2
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", switch, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let detect = entries[0].data.card_detect.as_ref().unwrap();
        assert_eq!((detect.closes_to, detect.pads), (DetectSwitch::Shell, 2));
        let (entries, errors) = errors_of(&text.replacen("pads = 2", "pads = 0", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.card_detect.pads: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_fuel_gauge() {
        let gauge = r#"[part.fuel_gauge]
battery_pin = "SRP"
load_pin = "SRN"
leg = "low_side"
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", gauge, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let gauge = entries[0].data.fuel_gauge.as_ref().unwrap();
        assert_eq!(
            (gauge.battery_pin.as_str(), gauge.leg),
            ("SRP", SenseLeg::LowSide)
        );
        let (entries, errors) = errors_of(&text.replacen("\"SRN\"", "\"\"", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.fuel_gauge.load_pin: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_pulse_power_curve() {
        let curve = r#"[part.pulse_power]
watts = [[0.01, 10.0], [1.0, 1.0]]
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", curve, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let curve = entries[0].data.pulse_power.as_ref().unwrap();
        assert_eq!(curve.at(0.001), None);
        assert!((curve.at(0.1).unwrap() - 10f64.sqrt()).abs() < 1e-9);
        assert_eq!(curve.at(5.0), Some(1.0));
        let (entries, errors) = errors_of(&text.replacen("[1.0, 1.0]", "[1.0, 20.0]", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.pulse_power.watts: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_current_limit() {
        let limit = r#"[part.current_limit]
pin = "ILIM"
output = "OUT"
min = { amps_at_1k = 20.0, power = 2.0 }
typ = { amps_at_1k = 30.0 }
sense = { pins = ["CSP", "CSN"], ohms = 0.01 }
resistor = { min = 10e3, doc = "DS1 p. 5" }
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", limit, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let limit = entries[0].data.current_limit.as_ref().unwrap();
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(limit.typ.amps(10e3), 3.0));
        assert!(close(limit.min.unwrap().amps(10e3), 0.2));
        let (entries, errors) =
            errors_of(&text.replacen("amps_at_1k = 30.0", "amps_at_1k = 0.0", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.current_limit.typ: "),
            "{errors:?}"
        );
    }

    #[test]
    fn rom_bootloader_interfaces() {
        let tables = r#"[[part.rom_interface]]
name = "USART1"
pins = ["PA9", "PA10"]
drives_high = ["PA9"]
doc = "DS1 table 9 p. 12"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", tables, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.rom_interfaces[0].drives_high, ["PA9"]);
        let (entries, errors) =
            errors_of(&text.replacen("high = [\"PA9\"]", "high = [\"PA8\"]", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.rom_interface[0].drives_high: "),
            "{errors:?}"
        );
    }

    #[test]
    fn configuration_pins_and_a_hub() {
        let tables = r#"[[part.config_pins]]
pins = ["CDONE"]
pull = "up"
open_drain = true
doc = "DS1 table 9 p. 12"

[part.usb_hub]
upstream = ["DP_UP", "DM_UP"]
ports = [["DP1", "DM1"], ["DP2", "DM2"]]
vbus_detect = "VBUS_DET"
mode = ["SEL0", "SEL1"]
straps_when_low = "SEL0"
non_removable = ["NR0"]
doc = "DS1 table 9 p. 13"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", tables, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert!(entries[0].data.config_pins[0].open_drain);
        assert_eq!(entries[0].data.usb_hub.as_ref().unwrap().ports.len(), 2);
        for (from, to, key) in [
            ("pull = \"up\"\n", "", "config_pins[0]"),
            (
                "low = \"SEL0\"",
                "low = \"SEL2\"",
                "usb_hub.straps_when_low",
            ),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors[0].starts_with(&format!("ex.toml: part.EX100.{key}: ")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn an_erratum() {
        let erratum = r#"[[part.erratum]]
id = "EX100-E1"
match = ["EX100??T*"]
when = { switched_high = { pins = ["EN"], pull_down_max = 8200.0 } }
effect = "the input stays high"
fix = "a stronger pull-down"
doc = "DS1 section 9 p. 12"

[[part.erratum]]
id = "EX100-E2"
when = "i2c_controller"
effect = "the bus hangs"
fix = "clock the bus free"
by_firmware = true
doc = "DS1 section 9 p. 13"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", erratum, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data_of("EX10033T7").errata.len(), 2);
        assert_eq!(entries[0].data_of("EX10033U7").errata.len(), 1);
        for (from, to, key) in [
            ("8200.0", "0.0", "erratum[0].when"),
            ("??T*", "[", "erratum[0].match"),
            ("the bus hangs", " ", "erratum[1].effect"),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors[0].starts_with(&format!("ex.toml: part.EX100.{key}: ")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn a_powered_device() {
        let device = r#"[part.powered_device]
inputs = ["VDD", "VSS"]
output = "RTN"
detection = { pin = "DEN", to = "VDD", ohms = { typ = 24900.0, doc = "DS1 p. 5" } }
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", device, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let device = entries[0].data.powered_device.as_ref().unwrap();
        assert_eq!(device.inputs, ["VDD", "VSS"]);
        assert!(device.detection.is_some() && device.classification.is_none());
        let (entries, errors) = errors_of(&text.replacen("\"DEN\"", "\"\"", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.powered_device.detection: "),
            "{errors:?}"
        );
    }

    #[test]
    fn supplies_that_are_off() {
        let data = r#"[[part.supply_order]]
first = ["VDD"]
then = ["VDDIO"]
doc = "DS1 p. 5"

[part.reverse_blocked]
is = true
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert!(entries[0].data.reverse_blocked.as_ref().unwrap().is);
        assert_eq!(entries[0].data.load_disconnect, None);
        assert_eq!(entries[0].data.supply_order[0].then, ["VDDIO"]);
        let (entries, errors) = errors_of(&text.replacen("[\"VDDIO\"]", "[]", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.supply_order[0].then: "),
            "{errors:?}"
        );
    }

    #[test]
    fn strap_windows() {
        let with = |windows: &str| {
            let strap = format!("when_open = \"forbidden\"\nstrap = {{ windows = [{windows}] }}");
            FILE.replacen("when_open = \"forbidden\"", &strap, 1)
        };
        let good = "{ min = 0.0, max = 0.1 }, { min = 0.2, max = 0.3 }";
        let mut errors = Vec::new();
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        let strap = entries[0].data.pins[0].strap.as_ref().unwrap();
        assert_eq!(strap.windows.len(), 2);
        for bad in [
            "{ min = 0.2, max = 0.3 }, { min = 0.0, max = 0.1 }",
            "{ min = 0.3, max = 0.2 }",
            "{ min = 0.9, max = 1.2 }",
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            assert!(
                errors[0].starts_with("ex.toml: part.EX100.pin[0].strap.windows: "),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn what_a_passive_is() {
        let with = |stated: &str| {
            let table = format!("[part.passive]\n{stated}\n\n[part.figures]");
            FILE.replacen("[part.figures]", &table, 1)
        };
        let mut errors = Vec::new();
        let good = "technology = { is = \"ta_polymer\", doc = \"DS1 p. 1\" }";
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        let stated = &entries[0].data.passive["technology"];
        assert_eq!(stated.is.word(), Some("ta_polymer"));
        for (bad, key) in [
            (
                "technology = { is = \"clay\", doc = \"DS1 p. 1\" }",
                "technology",
            ),
            ("esr = { is = true, doc = \"DS1 p. 1\" }", "esr"),
            ("colour = { is = \"red\", doc = \"DS1 p. 1\" }", "colour"),
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            let want = format!("ex.toml: part.EX100.passive.{key}: ");
            assert!(errors[0].starts_with(&want), "{errors:?}");
        }
    }

    #[test]
    fn what_a_pin_needs_from_its_capacitor() {
        let with = |select: &str| {
            let table = format!(
                "optional = true\ndoc = \"DS1 section 7 p. 9\"\n\n[[part.required.select]]\n{select}\nsays = \"as in the text\"\ndoc = \"DS1 p. 9\"\n"
            );
            FILE.replacen("doc = \"DS1 section 7 p. 9\"\n", &table, 1)
        };
        let mut errors = Vec::new();
        let good = "param = \"dielectric\"\nany = [\"class1\", \"X7R\"]";
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        let required = &entries[0].data.required[0];
        assert!(required.optional);
        assert_eq!(required.select[0].wanted(), "class 1 or X7R");
        for bad in [
            "param = \"dielectric\"\nany = [\"clay\"]",
            "param = \"dielectric\"\nmax = 1.0",
            "param = \"tolerance\"\nany = [\"1%\"]",
            "param = \"tolerance\"\nmin = 1.0",
            "param = \"esr\"\nmin = 2.0\nmax = 1.0",
            "param = \"esr\"",
            "param = \"polarized\"\nnot = [\"yes\"]",
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            let want = "ex.toml: part.EX100.required[0].select[0]: ";
            assert!(errors[0].starts_with(want), "{errors:?}");
        }
    }

    #[test]
    fn what_a_pin_drives_into_its_network() {
        let with = |keys: &str| {
            let table = format!("when_open = \"forbidden\"\n{keys}\n");
            FILE.replacen("when_open = \"forbidden\"\n", &table, 1)
        };
        let mut errors = Vec::new();
        let good = "source_current = { min = 1e-6, typ = 2e-6, max = 3e-6, doc = \"DS1 p. 4\" }\nramp_end = 0.6";
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.pins[0].ramp_end, Some(0.6));
        for (bad, key) in [
            ("ramp_end = 0.0", "ramp_end"),
            (
                "source_current = { typ = 0.0, doc = \"DS1 p. 4\" }",
                "source_current",
            ),
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            let want = format!("ex.toml: part.EX100.pin[0].{key}: ");
            assert!(errors[0].starts_with(&want), "{errors:?}");
        }
    }

    #[test]
    fn rgmii_delays_name_their_mistakes() {
        let with = |skew: &str| {
            format!(
                "{FILE}\n[[part]]\nname = \"EX300\"\nmatch = [\"EX300*\"]\n[part.ethernet_phy]\nlines = [\"TXP\", \"TXN\"]\ncentre_taps = \"supply\"\ndoc = \"DS1 p. 1\"\nrgmii_tx_delay = {skew}\n"
            )
        };
        let (entries, errors) = errors_of(&with(
            "{ straps = [\"S1\"], windows = [{ min = 0.0, max = 0.1 }, { min = 0.5, max = 1.0 }], delays = [{ modes = [[1, 2]], ns = 2.0 }], doc = \"DS1 p. 4\" }",
        ));
        assert_eq!((entries, errors), (2, Vec::new()));
        for (bad, key) in [
            (
                "{ delays = [{ ns = -1.0 }], doc = \"DS1 p. 4\" }",
                ".delays[0].ns",
            ),
            ("{ delays = [], doc = \"DS1 p. 4\" }", ".delays"),
            ("{ delays = [{ ns = 1.0 }], doc = \"DS1\" }", ".doc"),
            (
                "{ straps = [\"S1\"], windows = [{ min = 0.0, max = 0.1 }, { min = 0.5, max = 1.0 }], delays = [{ ns = 1.0 }], doc = \"DS1 p. 4\" }",
                ".delays[0].modes",
            ),
            (
                "{ straps = [\"S1\"], windows = [{ min = 0.0, max = 0.1 }, { min = 0.5, max = 1.0 }], delays = [{ modes = [[3]], ns = 1.0 }], doc = \"DS1 p. 4\" }",
                ".delays[0].modes",
            ),
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 1, "{bad}");
            let want = format!("ex.toml: part.EX300.ethernet_phy.rgmii_tx_delay{key}: ");
            assert!(errors[0].starts_with(&want), "{errors:?}");
        }
    }

    #[test]
    fn one_mistake_costs_one_entry() {
        let second = "\n[[part]]\nname = \"EX200\"\nmatch = [\"EX200*\"]\nfigure = 1\n";
        let (entries, errors) = errors_of(&format!("{FILE}{second}"));
        assert_eq!((entries, errors.len()), (1, 1));
        assert!(errors[0].starts_with("ex.toml: part.EX200: "), "{errors:?}");
        let (entries, errors) = errors_of("[docs\n");
        assert_eq!((entries, errors.len()), (0, 1));
    }

    #[test]
    fn a_tie_between_entries() {
        let entry = |name: &str, pattern: &str| Entry {
            file: "ex.toml".to_owned(),
            name: name.to_owned(),
            docs: Vec::new(),
            patterns: vec![Pattern::parse(pattern).unwrap()],
            data: PartData::default(),
            variants: Vec::new(),
        };
        let apart = [entry("A", "EX100*"), entry("B", "EX1003*")];
        assert!(ties(&apart).is_empty());
        let tied = [entry("A", "EX100*A"), entry("B", "EX100B*")];
        assert!(ties(&tied).is_empty(), "the longer literal prefix wins");
        let tied = [entry("A", "EX100*A"), entry("B", "EX100?A")];
        assert_eq!(ties(&tied).len(), 1);
    }
}
