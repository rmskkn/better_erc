//! The part files: their text read into entries. Each entry is read and checked on its own, so that one mistake
//! costs one entry and is reported with its key.

use super::pattern::Pattern;
use super::pin_merge;
use super::{Bound, FIGURES, PartFileError};
use erc_model::PartClass;
use erc_model::part_data::{
    CardDetect, Exclusive, Figure, FuelGauge, GateDriver, I2cData, PartData, PinData, RadioData,
    Required, RequiredKind, RequiredTo,
};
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
    i2c: Option<I2cData>,
    #[serde(default)]
    gate_driver: Option<GateDriver>,
    #[serde(default)]
    fuel_gauge: Option<FuelGauge>,
    #[serde(default)]
    card_detect: Option<CardDetect>,
    #[serde(default)]
    radio: Option<RadioData>,
    #[serde(default)]
    exclusive: Vec<Exclusive>,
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
        if let Some(i2c) = &part.i2c {
            self.i2c("i2c", i2c);
        }
        if let Some(driver) = &part.gate_driver {
            self.gate_driver("gate_driver", driver);
        }
        if let Some(gauge) = &part.fuel_gauge {
            self.fuel_gauge("fuel_gauge", gauge);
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
                exclusive: part.exclusive,
                i2c: part.i2c,
                gate_driver: part.gate_driver,
                fuel_gauge: part.fuel_gauge,
                card_detect: part.card_detect,
                radio: part.radio,
            },
            variants,
        }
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
        if let Some(pull) = &pin.pull {
            self.doc(&format!("{key}.pull"), &pull.doc);
            if let Some(ohms) = &pull.ohms {
                self.figure(&format!("{key}.pull.ohms"), ohms);
            }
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
        self.doc(key, &required.doc);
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
