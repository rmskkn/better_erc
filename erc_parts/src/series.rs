//! What the order code of a passive says (CFG-7): the maker, the series, the values in the code, and what the series
//! implies, such as its technology.
//!
//! An order code is read by the schemes of the `mpn_schemes` crate, with the files of `schemes/` laid over them.
//! `data/series.toml` adds what the scheme language cannot state, by scheme and segment codes. `docs/part-series.md`
//! describes both formats.

mod embedded;

use erc_model::passive::{Band, PassiveParam, PassiveValue};
use mpn_schemes::{Parse, Scheme, SchemeSet, Value};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The text of the table
const TABLE: &str = include_str!("../data/series.toml");

/// The parameters a scheme sets that say something of the part's nature
const KEYS: &[(&str, PassiveParam)] = &[
    ("aec_q200", PassiveParam::AecQ200),
    ("capacitance", PassiveParam::Capacitance),
    ("case_eia", PassiveParam::Case),
    ("case_metric", PassiveParam::CaseMetric),
    ("dielectric", PassiveParam::Dielectric),
    ("inductance", PassiveParam::Inductance),
    ("power", PassiveParam::Power),
    ("rated_current", PassiveParam::RatedCurrent),
    ("rated_voltage", PassiveParam::RatedVoltage),
    ("resistance", PassiveParam::Resistance),
    ("series", PassiveParam::Series),
    ("tcr", PassiveParam::Tcr),
    ("technology", PassiveParam::Technology),
    ("tolerance", PassiveParam::Tolerance),
];

/// One fact an order code gives
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesFact {
    pub param: PassiveParam,
    pub value: PassiveValue,
    /// The maker's document and the pages in it
    pub doc: String,
}

/// An order code read whole
#[derive(Clone, Debug, PartialEq)]
pub struct Decoded {
    /// The scheme that reads it (`murata.grm`)
    pub scheme: String,
    pub maker: String,
    /// The kind of part, the general word first (`capacitor.ceramic`)
    pub class: String,
    /// Each parameter once, in the order of [`PassiveParam`]
    pub facts: Vec<SeriesFact>,
}

impl Decoded {
    /// The fact of one parameter
    pub fn fact(&self, param: PassiveParam) -> Option<&SeriesFact> {
        self.facts.iter().find(|f| f.param == param)
    }

    /// The kind of part in one word: `capacitor`, `resistor`, `inductor`, `bead`, `thermistor`
    pub fn family(&self) -> &str {
        self.class.split('.').next().unwrap_or(&self.class)
    }
}

/// The table's file
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    docs: BTreeMap<String, String>,
    series: Vec<Row>,
}

/// Values by parameter name
type Values = BTreeMap<String, PassiveValue>;

/// One `[[series]]` table: what the parts of a scheme are, all of them or those with some segment codes
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    scheme: String,
    /// Codes by segment; a code ending in `*` stands for every code that starts so
    #[serde(default)]
    when: BTreeMap<String, Vec<String>>,
    /// A document ID of `[docs]` and the page
    doc: String,
    #[serde(default)]
    facts: Values,
    /// Values that depend on a segment's code: by segment, parameter and code
    #[serde(default)]
    by: BTreeMap<String, BTreeMap<String, Values>>,
}

/// The code of a segment in a reading
fn code<'p>(parse: &'p Parse, segment: &str) -> Option<&'p str> {
    let found = parse.segments.iter().find(|s| s.name == segment)?;
    Some(found.code.as_str())
}

fn code_fits(pattern: &str, code: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(start) => code.starts_with(start),
        None => code == pattern,
    }
}

impl Row {
    fn fits(&self, parse: &Parse) -> bool {
        self.scheme == parse.scheme
            && self.when.iter().all(|(segment, codes)| {
                code(parse, segment).is_some_and(|c| codes.iter().any(|p| code_fits(p, c)))
            })
    }

    /// The row's values for a reading, by parameter name
    fn values<'r>(&'r self, parse: &'r Parse) -> impl Iterator<Item = (&'r str, &'r PassiveValue)> {
        let by_code = self.by.iter().flat_map(move |(segment, params)| {
            let code = code(parse, segment);
            params
                .iter()
                .filter_map(move |(name, values)| Some((name.as_str(), values.get(code?)?)))
        });
        self.facts
            .iter()
            .map(|(name, value)| (name.as_str(), value))
            .chain(by_code)
    }
}

/// The schemes and the table, read once
struct Data {
    schemes: SchemeSet,
    table: Table,
    /// What does not load; none in a tested build
    errors: Vec<String>,
}

/// What does not load of the embedded schemes and the table; empty in a tested build
pub fn load_errors() -> &'static [String] {
    &data().errors
}

fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut errors: Vec<String> = Vec::new();
        let mut schemes = SchemeSet::embedded().unwrap_or_else(|found| {
            errors.extend(found.iter().map(ToString::to_string));
            SchemeSet::default()
        });
        let own = embedded::FILES
            .iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
        let (own, found) = SchemeSet::from_texts(own, true);
        errors.extend(found.iter().map(ToString::to_string));
        schemes.overlay(own);
        let table = toml::from_str(TABLE).unwrap_or_else(|e| {
            errors.push(format!("series.toml: {e}"));
            Table {
                docs: BTreeMap::new(),
                series: Vec::new(),
            }
        });
        Data {
            schemes,
            table,
            errors,
        }
    })
}

/// A scheme's value as a passive's parameter; `None` for one the parameter does not take
fn value_of(param: PassiveParam, value: &Value) -> Option<PassiveValue> {
    let value = match (param, value) {
        (PassiveParam::AecQ200, Value::Text(t)) => PassiveValue::Flag(t == "yes"),
        (_, Value::Text(t)) => PassiveValue::Word(t.clone()),
        (_, Value::Quantity(q)) => PassiveValue::Number(q.value.to_f64()),
        (_, Value::Tolerance(t)) => PassiveValue::Band(Band {
            minus: t.minus.to_f64().abs(),
            plus: t.plus.to_f64().abs(),
            unit: t.unit.to_owned(),
        }),
    };
    param.check(value).ok()
}

/// The document of a scheme, with its pages
fn source_of(scheme: &Scheme) -> String {
    match scheme.sources.first() {
        Some(s) => match &s.pages {
            Some(pages) => format!("{}, p. {pages}", s.doc),
            None => s.doc.clone(),
        },
        None => scheme.title.clone(),
    }
}

/// The document of a table row: its ID replaced by the title
fn source_in(table: &Table, doc: &str) -> String {
    let (id, page) = doc.split_once(' ').unwrap_or((doc, ""));
    let title = table.docs.get(id).map_or(id, String::as_str);
    format!("{title}, {page}")
}

fn read(data: &Data, scheme: &Scheme, parse: &Parse) -> Decoded {
    let mut facts: BTreeMap<PassiveParam, SeriesFact> = BTreeMap::new();
    let doc = source_of(scheme);
    for (key, param) in KEYS {
        if let Some(value) = parse.get(key).and_then(|v| value_of(*param, v)) {
            facts.insert(
                *param,
                SeriesFact {
                    param: *param,
                    value,
                    doc: doc.clone(),
                },
            );
        }
    }
    for row in data.table.series.iter().filter(|r| r.fits(parse)) {
        for (name, value) in row.values(parse) {
            let Some(param) = PassiveParam::from_name(name) else {
                continue;
            };
            if let Ok(value) = param.check(value.clone()) {
                let doc = source_in(&data.table, &row.doc);
                facts.insert(param, SeriesFact { param, value, doc });
            }
        }
    }
    Decoded {
        scheme: scheme.id.clone(),
        maker: scheme.maker.clone(),
        class: scheme.class.clone(),
        facts: facts.into_values().collect(),
    }
}

/// What an order code says of a passive; `None` for one that no scheme reads to its end, or that is only the order code
/// of another maker than the one named beside it
///
/// Where several schemes read the same code, only what all of them say is given.
pub fn decode(mpn: &str, maker: Option<&str>) -> Option<Decoded> {
    let data = data();
    // The table's codes are upper case
    let mpn = mpn.trim().to_ascii_uppercase();
    let maker = maker.map(str::trim).filter(|m| !m.is_empty());
    let mut read_by: Vec<Decoded> = Vec::new();
    for parse in data.schemes.parse(&mpn, maker) {
        if !parse.complete || read_by.iter().any(|d| d.scheme == parse.scheme) {
            continue;
        }
        let Some(scheme) = data.schemes.get(&parse.scheme) else {
            continue;
        };
        if maker.is_none_or(|m| scheme.maker_matches(m)) {
            read_by.push(read(data, scheme, &parse));
        }
    }
    let mut readings = read_by.into_iter();
    let mut first = readings.next()?;
    for other in readings {
        first.facts.retain(|f| {
            other
                .fact(f.param)
                .is_some_and(|o| o.value.agrees(&f.value))
        });
    }
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    fn word(mpn: &str, param: PassiveParam) -> Option<String> {
        let decoded = decode(mpn, None)?;
        Some(decoded.fact(param)?.value.to_string())
    }

    #[test]
    fn everything_loads() {
        assert_eq!(super::load_errors(), Vec::<String>::new());
    }

    #[test]
    fn every_scheme_file_is_embedded() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("schemes");
        let mut on_disk = BTreeSet::new();
        for maker in std::fs::read_dir(&root).unwrap() {
            for file in std::fs::read_dir(maker.unwrap().path()).unwrap() {
                let file = file.unwrap().path();
                let name = file.strip_prefix(&root).unwrap();
                on_disk.insert(name.to_str().unwrap().replace('\\', "/"));
            }
        }
        let listed: BTreeSet<String> = embedded::FILES
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
        assert_eq!(listed, on_disk);
    }

    /// A scheme of this crate that the pinned `mpn_schemes` has in the same or a newer version is not used
    #[test]
    fn every_scheme_file_is_in_force() {
        let files = embedded::FILES
            .iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
        let (own, _) = SchemeSet::from_texts(files, true);
        for scheme in own.schemes() {
            let used = data().schemes.get(&scheme.id).unwrap();
            assert_eq!(used.version, scheme.version, "{}", scheme.id);
            let docs = |s: &Scheme| -> Vec<String> {
                s.sources.iter().map(|source| source.doc.clone()).collect()
            };
            assert_eq!(docs(used), docs(scheme), "{}", scheme.id);
        }
    }

    #[test]
    fn every_row_names_what_there_is() {
        let table = &data().table;
        let mut used = BTreeSet::new();
        for row in &table.series {
            let at = format!("{} ({})", row.scheme, row.doc);
            assert!(data().schemes.get(&row.scheme).is_some(), "{at}: no scheme");
            let (id, page) = row.doc.split_once(' ').unwrap();
            assert!(table.docs.contains_key(id), "{at}: no document {id}");
            assert!(page.starts_with("p. "), "{at}: no page");
            used.insert(id.to_owned());
            assert!(!row.facts.is_empty() || !row.by.is_empty(), "{at}: empty");
            let by_code = row
                .by
                .values()
                .flatten()
                .flat_map(|(name, values)| values.values().map(move |v| (name, v)));
            for (name, value) in row.facts.iter().chain(by_code) {
                let param = PassiveParam::from_name(name).unwrap_or_else(|| panic!("{at}: {name}"));
                assert_eq!(param.check(value.clone()), Ok(value.clone()), "{at}");
            }
        }
        let listed: BTreeSet<String> = table.docs.keys().cloned().collect();
        assert_eq!(listed, used, "documents and those the rows name");
    }

    #[test]
    fn rows_reach_order_codes() {
        for (mpn, param, want) in [
            ("T491B106K016AT", PassiveParam::Technology, "ta_mno2"),
            ("GCJ188R71H104KA12D", PassiveParam::Termination, "soft"),
            ("GRM155R71H104KE14D", PassiveParam::Technology, "mlcc"),
            ("GRM155R71H104KE14D", PassiveParam::Dielectric, "X7R"),
            ("CL05B104KO5NNNC", PassiveParam::Termination, "standard"),
            ("RC0402FR-0710KL", PassiveParam::Technology, "thick_film"),
            ("RC0402FR-0710KL", PassiveParam::Power, "0.0625"),
            ("RC0402FR-0710KL", PassiveParam::WorkingVoltage, "50"),
            ("RT0603BRD0710KL", PassiveParam::Technology, "thin_film"),
            ("RT0603BRD0710KL", PassiveParam::Tcr, "±25 ppm/K"),
            ("WSL2512R0100FEA", PassiveParam::Technology, "metal_strip"),
            ("WSL2512R0100FEA", PassiveParam::Power, "1"),
            ("CRCW040210K0FKED", PassiveParam::AecQ200, "yes"),
            ("T491B106K016AT", PassiveParam::LeakageCv, "0.01"),
            ("T520V157M006ATK045", PassiveParam::LeakageCv, "0.05"),
            ("UWT1C100MCL1GB", PassiveParam::LeakageFloor, "0.000003"),
            ("CL05B104KO5NNNC", PassiveParam::InsulationRc, "100"),
        ] {
            assert_eq!(word(mpn, param).as_deref(), Some(want), "{mpn} {param}");
        }
    }

    #[test]
    fn a_code_of_another_maker_is_not_read() {
        assert!(decode("RC0402FR-0710KL", Some("Yageo")).is_some());
        assert!(decode("RC0402FR-0710KL", Some("Murata")).is_none());
        assert!(decode("rc0402fr-0710kl", Some(" ")).is_some());
        assert!(decode("RC0402FR-07", None).is_none());
        assert!(decode("STM32H743VIT6", None).is_none());
    }

    #[test]
    fn a_fact_names_its_document() {
        let decoded = decode("RC0402FR-0710KL", None).unwrap();
        let power = decoded.fact(PassiveParam::Power).unwrap();
        assert!(power.doc.ends_with("V.14 (14 Nov 2025), p. 7"), "{power:?}");
        assert_eq!(decoded.family(), "resistor");
        assert_eq!(decoded.maker, "YAGEO");
    }
}
