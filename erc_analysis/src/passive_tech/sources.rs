//! The readers of the sources, one per [`TechSource`]

use super::{Passive, PassiveKind, Sources, Stated, TechSource};
use crate::package::{CaseSize, Package};
use crate::value::PartValue;
use erc_model::part_data::PartEntry;
use erc_model::passive::{
    Band, DielectricClass, PassiveParam, PassiveValue, Technology, dielectric_code,
};
use erc_model::{Fact, PartId, Provenance, Unit, Value, View};
use erc_parts::db::entries_of;
use erc_parts::lock::{self, FactValue, LockedPart};
use erc_parts::mpn::{MpnEntry, mpn_entries};
use erc_parts::series;
use std::collections::BTreeMap;

/// The case size above which a ceramic is no longer the usual part of a chip footprint
const MLCC_CASE_MAX: &str = "1210";

/// A field and the parameter it states, for the kinds of passives that have it
const FIELDS: &[(&str, PassiveParam)] = &[
    ("Dielectric", PassiveParam::Dielectric),
    ("Package", PassiveParam::Case),
    ("Power", PassiveParam::Power),
    ("TCR", PassiveParam::Tcr),
    ("Technology", PassiveParam::Technology),
    ("Tolerance", PassiveParam::Tolerance),
    ("Voltage", PassiveParam::RatedVoltage),
];

/// The board defaults of chip resistors and capacitors, by the text variable
const DEFAULTS: &[(PassiveKind, &str, PassiveParam)] = &[
    (
        PassiveKind::Capacitor,
        "DEFAULT_C_DIELECTRIC",
        PassiveParam::Dielectric,
    ),
    (
        PassiveKind::Capacitor,
        "DEFAULT_C_PACKAGE",
        PassiveParam::Case,
    ),
    (
        PassiveKind::Capacitor,
        "DEFAULT_C_VOLTAGE",
        PassiveParam::RatedVoltage,
    ),
    (
        PassiveKind::Resistor,
        "DEFAULT_R_PACKAGE",
        PassiveParam::Case,
    ),
    (
        PassiveKind::Resistor,
        "DEFAULT_R_POWER",
        PassiveParam::Power,
    ),
];

/// Every fitted passive with what the sources state
pub(super) fn read(sources: Sources) -> BTreeMap<PartId, Passive> {
    let passives: Vec<(PartId, PassiveKind)> = sources
        .view
        .fitted_components()
        .filter_map(|p| Some((p, PassiveKind::of(sources.classes.get(p))?)))
        .collect();
    let codes: BTreeMap<PartId, Vec<Code>> = passives
        .iter()
        .map(|(p, _)| (*p, codes(sources.view, *p)))
        .collect();
    let entries = part_entries(&sources, &codes);
    passives
        .into_iter()
        .map(|(part, kind)| {
            let codes = &codes[&part];
            let mut reader = Reader {
                sources,
                part,
                kind,
                out: Vec::new(),
            };
            for code in codes {
                reader.snapshot(code);
                if let Some(entry) = entries.get(code.mpn) {
                    reader.part_data(code, entry);
                }
                reader.order_code(code);
            }
            reader.fields();
            reader.value();
            reader.board_defaults();
            reader.description();
            reader.drawn();
            let mpns = codes.iter().filter_map(|c| c.field.map(str::to_owned));
            (part, Passive::new(kind, mpns.collect(), reader.out))
        })
        .collect()
}

/// An order code a part names
struct Code<'a> {
    /// The MPN field; `None` for a Value field that is read as an order code
    field: Option<&'a str>,
    mpn: &'a str,
    maker: Option<&'a str>,
}

/// The order codes of a part: its MPN fields, else its Value field
fn codes(view: View<'_>, part: PartId) -> Vec<Code<'_>> {
    let named: Vec<Code> = mpn_entries(view, part)
        .into_iter()
        .map(|e: MpnEntry| Code {
            field: Some(e.field),
            mpn: e.mpn,
            maker: e.maker.map(|(_, m)| m),
        })
        .collect();
    if !named.is_empty() {
        return named;
    }
    view.value_text(part)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|mpn| Code {
            field: None,
            mpn,
            maker: None,
        })
        .into_iter()
        .collect()
}

/// The part files' entries that state what a passive is, by order code
fn part_entries<'a>(
    sources: &Sources,
    codes: &BTreeMap<PartId, Vec<Code<'a>>>,
) -> BTreeMap<&'a str, PartEntry> {
    let mut numbers: Vec<&str> = codes.values().flatten().map(|c| c.mpn).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let entries = entries_of(sources.part_files, &numbers);
    numbers
        .into_iter()
        .zip(entries)
        .filter_map(|(n, e)| Some((n, e.filter(|e| !e.data.passive.is_empty())?)))
        .collect()
}

/// Reads the sources of one part
struct Reader<'a> {
    sources: Sources<'a>,
    part: PartId,
    kind: PassiveKind,
    out: Vec<Stated>,
}

/// Which source a statement is from, and of which order code
struct Origin<'c> {
    from: TechSource,
    mpn: Option<&'c str>,
    source: Provenance,
    note: Option<String>,
}

impl Origin<'_> {
    /// A statement that holds whichever order code is mounted
    fn part(from: TechSource, source: Provenance) -> Origin<'static> {
        Origin {
            from,
            mpn: None,
            source,
            note: None,
        }
    }

    fn noted(mut self, note: &str) -> Self {
        self.note = Some(note.to_owned());
        self
    }
}

fn word(text: &str) -> PassiveValue {
    PassiveValue::Word(text.to_owned())
}

impl Reader<'_> {
    /// Keeps a statement; a value its parameter does not take is left out
    fn state(&mut self, param: PassiveParam, value: PassiveValue, from: &Origin) {
        let Ok(value) = param.check(value) else {
            return;
        };
        let mut fact = Fact::new(value, from.source.clone());
        fact.note.clone_from(&from.note);
        self.out.push(Stated {
            param,
            from: from.from,
            mpn: from.mpn.map(str::to_owned),
            fact,
        });
    }

    /// The technology a text names, in the words of this kind of part
    fn technology(&self, text: &str) -> Option<Technology> {
        match self.kind {
            PassiveKind::Capacitor => Technology::read_capacitor(text),
            PassiveKind::Resistor | PassiveKind::Thermistor => Technology::read_resistor(text),
            PassiveKind::Inductor | PassiveKind::FerriteBead => None,
        }
    }

    /// What a text of a `Dielectric` or a `Technology` says: a ceramic code also tells the technology
    fn material(&mut self, text: &str, from: &Origin) {
        if self.kind == PassiveKind::Capacitor && DielectricClass::of(text).is_some() {
            self.state(PassiveParam::Dielectric, word(text), from);
            self.state(
                PassiveParam::Technology,
                word(Technology::Mlcc.name()),
                from,
            );
        } else if let Some(t) = self.technology(text) {
            self.state(PassiveParam::Technology, word(t.name()), from);
        }
    }

    /// The parameter of a snapshot key; `None` for one read apart, or that says nothing of the part's nature
    fn snapshot_param(&self, key: &str) -> Option<PassiveParam> {
        match key {
            "case_eia" => Some(PassiveParam::Case),
            "saturation_current" => Some(PassiveParam::Isat),
            "rated_voltage" if self.kind == PassiveKind::Resistor => {
                Some(PassiveParam::WorkingVoltage)
            }
            _ => PassiveParam::from_name(key),
        }
    }

    /// Whether the snapshot states the part's technology in a word this reads
    fn has_technology(&self, part: &LockedPart) -> bool {
        match part.fact("technology").map(|f| &f.value) {
            Some(FactValue::Text { text }) => self.technology(text).is_some(),
            _ => false,
        }
    }

    fn snapshot(&mut self, code: &Code) {
        let key = lock::PartKey::new(code.mpn, code.maker);
        let Some(locked) = self.sources.lock.and_then(|l| l.part_of(&key)) else {
            return;
        };
        for fact in &locked.facts {
            let from = Origin {
                from: TechSource::Snapshot,
                mpn: code.field,
                source: Provenance::PartDb {
                    file: lock::FILE_NAME.to_owned(),
                    entry: format!("{} {} ({})", code.mpn, fact.key, fact.source),
                },
                note: fact
                    .conflict
                    .then(|| "the store's own sources disagree".to_owned()),
            };
            match (fact.key.as_str(), &fact.value) {
                ("technology", FactValue::Text { text }) => self.material(text, &from),
                ("dielectric", FactValue::Text { text }) => {
                    // One that also has a technology gives the ceramic code alone
                    if self.has_technology(locked) {
                        self.state(PassiveParam::Dielectric, word(text), &from);
                    } else {
                        self.material(text, &from);
                    }
                }
                (key, value) => {
                    if let Some(param) = self.snapshot_param(key) {
                        self.state(param, snapshot_value(value), &from);
                    }
                }
            }
        }
    }

    fn part_data(&mut self, code: &Code, entry: &PartEntry) {
        for (name, stated) in &entry.data.passive {
            let Some(param) = PassiveParam::from_name(name) else {
                continue;
            };
            let from = Origin {
                from: TechSource::PartData,
                mpn: code.field,
                source: Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: format!("{} {name}", entry.entry),
                },
                note: Some(stated.doc.clone()),
            };
            self.state(param, stated.is.clone(), &from);
        }
    }

    fn order_code(&mut self, code: &Code) {
        let Some(decoded) = series::decode(code.mpn, code.maker) else {
            return;
        };
        if !self.kind.fits(decoded.family()) {
            return;
        }
        for fact in decoded.facts {
            let from = Origin {
                from: TechSource::OrderCode,
                mpn: code.field,
                source: Provenance::Datasheet { doc: fact.doc },
                note: Some(format!("{} read as {}", code.mpn, decoded.scheme)),
            };
            self.state(fact.param, fact.value, &from);
        }
    }

    /// Whether a field or a rating of this parameter means something on this kind of part
    fn has(&self, param: PassiveParam) -> bool {
        match param {
            PassiveParam::Dielectric | PassiveParam::RatedVoltage => {
                self.kind == PassiveKind::Capacitor
            }
            PassiveParam::Power | PassiveParam::Tcr => self.kind == PassiveKind::Resistor,
            _ => true,
        }
    }

    /// A parameter from a text a person wrote
    fn written(&mut self, param: PassiveParam, text: &str, from: &Origin) {
        let value = match param {
            PassiveParam::Dielectric | PassiveParam::Technology => {
                self.material(text, from);
                return;
            }
            PassiveParam::Case => CaseSize::parse(text).map(|c| word(c.code())),
            PassiveParam::Power => number(text, Unit::Watt),
            PassiveParam::RatedVoltage => number(text, Unit::Volt),
            PassiveParam::Tolerance => amount(text, &["%"], "%"),
            PassiveParam::Tcr => amount(text, &["ppm/K", "ppm/°C", "ppm/C", "ppm"], "ppm/K"),
            _ => None,
        };
        if let Some(value) = value {
            self.state(param, value, from);
        }
    }

    fn fields(&mut self) {
        let view = self.sources.view;
        for (name, param) in FIELDS {
            let field = view
                .board
                .part(self.part)
                .fields
                .iter()
                .find(|f| f.name.eq_ignore_ascii_case(name));
            let Some(field) = field else { continue };
            let Some(fact) = view.field_fact(self.part, &field.name) else {
                continue;
            };
            let text = fact.value.trim();
            if text.is_empty() || text == "~" || !self.has(*param) {
                continue;
            }
            let from = Origin::part(TechSource::Field, fact.source.clone())
                .noted(&format!("the {} field", field.name));
            self.written(*param, text, &from);
        }
    }

    fn value(&mut self) {
        let value: &PartValue = self.sources.values.get(self.part);
        let Some(source) = value.source.clone() else {
            return;
        };
        let from = Origin::part(TechSource::Value, source).noted(&value.label());
        if let Some(v) = value.value.filter(|_| value.unit == value.expected) {
            self.state(self.kind.main_value(), PassiveValue::Number(v), &from);
        }
        if let Some(pct) = value.tolerance {
            self.state(
                PassiveParam::Tolerance,
                PassiveValue::Band(Band::symmetric(pct, "%")),
                &from,
            );
        }
        for rating in &value.ratings {
            let param = match (self.kind, rating.unit) {
                (PassiveKind::Capacitor, Unit::Volt) => PassiveParam::RatedVoltage,
                (PassiveKind::Resistor, Unit::Watt) => PassiveParam::Power,
                (PassiveKind::Inductor | PassiveKind::FerriteBead, Unit::Ampere) => {
                    PassiveParam::RatedCurrent
                }
                _ => continue,
            };
            self.state(param, PassiveValue::Number(rating.value), &from);
        }
        match &value.dielectric {
            Some(code) => self.material(code, &from),
            None => self.material(&value.text, &from),
        }
    }

    fn board_defaults(&mut self) {
        // The defaults are of the chip parts: a polarized capacitor is none
        if self.is_polarized() {
            return;
        }
        for (kind, var, param) in DEFAULTS {
            if *kind != self.kind {
                continue;
            }
            let settings = &self.sources.view.board.settings;
            let fact = settings
                .text_vars
                .iter()
                .find(|v| v.key == *var)
                .and_then(|v| v.value.resolve());
            if let Some(fact) = fact {
                let from = Origin::part(TechSource::BoardDefault, fact.source.clone()).noted(var);
                self.written(*param, &fact.value, &from);
            }
        }
    }

    fn is_polarized(&self) -> bool {
        let class = self.sources.classes.get(self.part);
        class == erc_model::PartClass::Capacitor { polarized: true }
    }

    fn description(&mut self) {
        let view = self.sources.view;
        let part = view.board.part(self.part);
        let field = view
            .field_fact(self.part, "Description")
            .map(|f| (f.value.clone(), f.source.clone()));
        let symbol = part.symbol.map(|s| {
            let s = &view.board.symbols[s.index()];
            let source = Provenance::Derived {
                rule: "the symbol's description and keywords".to_owned(),
            };
            (format!("{} {}", s.description, s.keywords), source)
        });
        for (text, source) in field.into_iter().chain(symbol) {
            let from = Origin::part(TechSource::Description, source).noted("the description");
            self.described(&text, &from);
        }
    }

    /// What the words of a description say
    fn described(&mut self, text: &str, from: &Origin) {
        self.material(text, from);
        // Other class 1 codes look like the end of an order code (`C1H`)
        let code = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| w.starts_with(['X', 'Y', 'Z']) || dielectric_code(w) == "C0G")
            .find(|w| DielectricClass::of(w).is_some());
        if let Some(code) = code.filter(|_| self.kind == PassiveKind::Capacitor) {
            self.material(code, from);
        }
        let text = text.to_lowercase().replace(['-', '_'], " ");
        let has = |phrase: &str| text.contains(phrase);
        let magnetic = matches!(self.kind, PassiveKind::Inductor | PassiveKind::FerriteBead);
        if magnetic {
            let shielding = if has("unshielded") || has("non shielded") {
                Some("none")
            } else if has("semi shielded") {
                Some("semi")
            } else if has("shielded") {
                Some("full")
            } else {
                None
            };
            if let Some(shielding) = shielding {
                self.state(PassiveParam::Shielding, word(shielding), from);
            }
        }
        if self.kind == PassiveKind::Resistor
            && (has("anti sulfur") || has("anti sulphur") || has("sulfur resistant"))
        {
            self.state(PassiveParam::AntiSulfur, PassiveValue::Flag(true), from);
        }
        if self.kind == PassiveKind::Capacitor
            && (has("soft termination") || has("flexible termination") || has("soft term"))
        {
            self.state(PassiveParam::Termination, word("soft"), from);
        }
        if has("aec q200") {
            self.state(PassiveParam::AecQ200, PassiveValue::Flag(true), from);
        }
    }

    /// What the symbol and footprint show
    fn drawn(&mut self) {
        let board = self.sources.view.board;
        if self.is_polarized() {
            let class = self.sources.classes.fact(self.part);
            let from = Origin::part(TechSource::Drawn, class.source.clone()).noted("the symbol");
            self.state(PassiveParam::Polarized, PassiveValue::Flag(true), &from);
        }
        if self.kind == PassiveKind::FerriteBead {
            let from = Origin::part(
                TechSource::Drawn,
                Provenance::Derived {
                    rule: "a ferrite bead has a ferrite core".to_owned(),
                },
            );
            self.state(PassiveParam::Core, word("ferrite"), &from);
        }
        let Some(package) = Package::of(board, self.part) else {
            return;
        };
        let assumed = |rule: &str| {
            Origin::part(
                TechSource::Drawn,
                Provenance::Assumed {
                    rule: rule.to_owned(),
                },
            )
            .noted(&package.name)
        };
        if let Some(size) = package.size {
            let from = Origin::part(
                TechSource::Drawn,
                Provenance::Derived {
                    rule: "the footprint's case size".to_owned(),
                },
            )
            .noted(&package.name);
            self.state(PassiveParam::Case, word(size), &from);
        }
        if self.kind == PassiveKind::Capacitor
            && let Some((t, rule)) = self.usual_capacitor(&package)
        {
            self.state(PassiveParam::Technology, word(t.name()), &assumed(rule));
        }
        if self.kind == PassiveKind::Inductor && package.name.contains("_Drum") {
            let from = assumed("a drum core footprint");
            self.state(PassiveParam::Shielding, word("none"), &from);
        }
    }

    /// The technology most capacitors on such a footprint have, and why
    fn usual_capacitor(&self, package: &Package) -> Option<(Technology, &'static str)> {
        let name = package.name.as_str();
        if name.starts_with("CP_Tantalum") {
            return Some((Technology::Tantalum, "a tantalum footprint"));
        }
        if ["CP_Elec", "CP_Radial", "CP_Axial"]
            .iter()
            .any(|p| name.starts_with(p))
        {
            return Some((Technology::AlWet, "an electrolytic capacitor's footprint"));
        }
        if name.starts_with("C_Disc") {
            return Some((Technology::CeramicDisc, "a ceramic disc footprint"));
        }
        let chip = CaseSize::parse(package.size?)?;
        let small = CaseSize::parse(MLCC_CASE_MAX).is_some_and(|max| chip <= max);
        (small && !self.is_polarized())
            .then_some((Technology::Mlcc, "an unpolarized chip capacitor up to 1210"))
    }
}

fn snapshot_value(value: &FactValue) -> PassiveValue {
    match value {
        FactValue::Number { value, .. } => PassiveValue::Number(*value),
        FactValue::Range { max, .. } => PassiveValue::Number(*max),
        FactValue::Tolerance { minus, plus, unit } => PassiveValue::Band(Band {
            minus: minus.abs(),
            plus: plus.abs(),
            unit: unit.clone(),
        }),
        FactValue::Text { text } => match text.as_str() {
            "yes" => PassiveValue::Flag(true),
            "no" => PassiveValue::Flag(false),
            _ => word(text),
        },
    }
}

/// A quantity a field writes in `unit`
fn number(text: &str, unit: Unit) -> Option<PassiveValue> {
    Some(PassiveValue::Number(Value::written(text, unit)?.value))
}

/// `±5 %`, `1%`, `0.1`, `100ppm/K` as a band in `unit`; `endings` are its spellings
fn amount(text: &str, endings: &[&str], unit: &str) -> Option<PassiveValue> {
    let text = text.trim();
    let text = endings
        .iter()
        .find_map(|e| text.strip_suffix(e))
        .unwrap_or(text);
    let text = text
        .trim()
        .trim_start_matches("+/-")
        .trim_start_matches(['±', '+', '-'])
        .trim();
    let amount = text.parse::<f64>().ok()?;
    Some(PassiveValue::Band(Band::symmetric(amount, unit)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(text: &str, endings: &[&str], unit: &str) -> Option<String> {
        amount(text, endings, unit).map(|v| v.to_string())
    }

    #[test]
    fn amounts() {
        for (text, want) in [
            ("1%", Some("±1 %")),
            ("±5 %", Some("±5 %")),
            ("+/-0.1", Some("±0.1 %")),
            ("tight", None),
            ("", None),
        ] {
            assert_eq!(band(text, &["%"], "%").as_deref(), want, "{text}");
        }
        let tcr = band("±25ppm/°C", &["ppm/K", "ppm/°C"], "ppm/K");
        assert_eq!(tcr.as_deref(), Some("±25 ppm/K"));
    }
}
