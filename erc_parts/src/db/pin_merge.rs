//! The pins of an entry, each described once. A pin may be named by several `[[part.pin]]` tables, such as one with
//! the limits of every GPIO and one with the pull of a few: what the tables give is laid together, and the same key
//! given twice is a mistake.

use erc_model::part_data::PinData;
use std::collections::BTreeMap;
use toml::{Table, Value};

/// The `[[part.pin]]` tables of a `[[part]]` table as its file gives them
pub fn tables(part: &Value) -> Vec<Table> {
    part.get("pin")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .cloned()
        .collect()
}

/// Pins that the same tables name
struct Group {
    names: Vec<String>,
    tables: Vec<usize>,
}

/// A pin's name without case, overbars and spaces
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '~' | '{' | '}') && !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}

/// The pins by the tables that name them, in the order of the file
fn groups(tables: &[Table]) -> Vec<Group> {
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    let mut pins: Vec<(&str, Vec<usize>)> = Vec::new();
    for (i, table) in tables.iter().enumerate() {
        let names = table.get("names").and_then(Value::as_array);
        for name in names.into_iter().flatten().filter_map(Value::as_str) {
            let at = *index.entry(plain(name)).or_insert(pins.len());
            match pins.get_mut(at) {
                Some((_, named_by)) if named_by.contains(&i) => {}
                Some((_, named_by)) => named_by.push(i),
                None => pins.push((name, vec![i])),
            }
        }
    }
    let mut out: Vec<Group> = Vec::new();
    for (name, tables) in pins {
        match out.iter_mut().find(|g| g.tables == tables) {
            Some(group) => group.names.push(name.to_owned()),
            None => out.push(Group {
                names: vec![name.to_owned()],
                tables,
            }),
        }
    }
    out
}

/// The pins that the tables describe together, each name in one [`PinData`]
///
/// # Errors
///
/// By key, each value that two tables give for one pin.
pub fn merge(tables: &[Table]) -> Result<Vec<PinData>, BTreeMap<String, String>> {
    let mut mistakes: BTreeMap<String, String> = BTreeMap::new();
    let mut pins = Vec::new();
    for group in groups(tables) {
        let mut merged = Table::new();
        let mut docs: Vec<&str> = Vec::new();
        for &i in &group.tables {
            for (key, value) in &tables[i] {
                if key == "names" {
                    continue;
                }
                if key == "doc" {
                    let doc = value.as_str().unwrap_or_default();
                    if !docs.contains(&doc) {
                        docs.push(doc);
                    }
                } else if merged.contains_key(key) {
                    mistakes
                        .entry(format!("pin[{i}].{key}"))
                        .or_insert_with(|| {
                            format!("an earlier table gives it for `{}` too", group.names[0])
                        });
                } else {
                    merged.insert(key.clone(), value.clone());
                }
            }
        }
        let names = group.names.into_iter().map(Value::String).collect();
        merged.insert("names".to_owned(), Value::Array(names));
        merged.insert("doc".to_owned(), Value::String(docs.join("; ")));
        match Value::Table(merged).try_into() {
            Ok(pin) => pins.push(pin),
            Err(e) => {
                mistakes.insert("pin".to_owned(), e.to_string());
            }
        }
    }
    if mistakes.is_empty() {
        Ok(pins)
    } else {
        Err(mistakes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::part_data::{Level, PullSide};

    fn merged(text: &str) -> Result<Vec<PinData>, BTreeMap<String, String>> {
        let part: Table = text.parse().unwrap();
        merge(&tables(&Value::Table(part)))
    }

    const LIMITS: &str = r#"
[[pin]]
names = ["PA13", "PA14", "PB0"]
abs_max = { volts = 4.0 }
doc = "DS1 table 1 p. 3"
"#;

    #[test]
    fn tables_with_different_keys() {
        let pins = merged(&format!(
            "{LIMITS}{}",
            r#"
[[pin]]
names = ["pa13", "NRST"]
pull = { side = "up", doc = "DS1 p. 9" }
doc = "DS1 p. 9"
"#
        ))
        .unwrap();
        let names: Vec<&[String]> = pins.iter().map(|p| p.names.as_slice()).collect();
        assert_eq!(names, [vec!["PA13"], vec!["PA14", "PB0"], vec!["NRST"]]);
        assert_eq!(pins[0].abs_max, Some(Level::Volts(4.0)));
        assert_eq!(pins[0].pull.as_ref().unwrap().side, PullSide::Up);
        assert_eq!(pins[0].doc, "DS1 table 1 p. 3; DS1 p. 9");
        assert_eq!((&pins[1].pull, pins[1].abs_max), (&None, pins[0].abs_max));
        assert_eq!(pins[2].abs_max, None);
    }

    #[test]
    fn the_same_key_twice() {
        let twice = "\n[[pin]]\nnames = [\"PB0\"]\nabs_max = { volts = 5.0 }\ndoc = \"DS1 p. 4\"\n";
        let mistakes = merged(&format!("{LIMITS}{twice}")).unwrap_err();
        assert_eq!(
            mistakes.into_iter().collect::<Vec<_>>(),
            [(
                "pin[1].abs_max".to_owned(),
                "an earlier table gives it for `PB0` too".to_owned()
            )]
        );
    }

    #[test]
    fn a_name_twice_in_one_table() {
        let pins = merged(&LIMITS.replace("PB0", "~{PA13}")).unwrap();
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].names, ["PA13", "PA14"]);
    }
}
