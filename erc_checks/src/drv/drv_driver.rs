//! Gate driver ICs, for `DRV-16` and `DRV-19`: their outputs and the bootstrap supplies of their high sides, from
//! the part database, else from the symbol's description and pin names

use crate::Ctx;
use crate::finding::FindingBuilder;
use erc_analysis::pins::named_pins;
use erc_model::part_data::BootstrapDiode;
use erc_model::{EcadPinType, PartId, PinId, Provenance};

/// What the description of a gate driver says
const WORDS: &[&str] = &[
    "gate driver",
    "gate-driver",
    "gate drive",
    "mosfet driver",
    "fet driver",
    "igbt driver",
    "half-bridge driver",
    "half bridge driver",
    "side driver",
];

/// The supply pin of a high side and the pin its capacitor returns to, as the makers name them
const BOOTSTRAP_PAIRS: &[(&str, &str)] = &[
    ("HB", "HS"),
    ("VB", "VS"),
    ("BOOT", "PHASE"),
    ("BST", "SH"),
    ("BST", "HS"),
    // LTC7065, L6498, L6387E and NCP5106
    ("BST", "SW"),
    ("BOOT", "OUT"),
    ("VBOOT", "OUT"),
    ("VBOOT", "BRIDGE"),
    ("BOOST", "TS"),
];

/// A high side supplied from a bootstrap capacitor
pub(super) struct Bootstrap {
    pub supply: PinId,
    pub switch: PinId,
    /// Where the diode is; `None` without part data
    pub diode: Option<BootstrapDiode>,
    /// The place in the datasheet
    pub doc: Option<String>,
}

pub(super) struct GateDriver {
    pub part: PartId,
    pub outputs: Vec<PinId>,
    pub bootstraps: Vec<Bootstrap>,
    source: Provenance,
}

impl GateDriver {
    /// Adds what the part was recognised by
    pub fn fact<'c, 'a>(&self, cx: &Ctx, f: FindingBuilder<'c, 'a>) -> FindingBuilder<'c, 'a> {
        let name = &cx.board().part(self.part).designator;
        f.fact(format!("{name} type"), "gate driver", self.source.clone())
    }
}

/// The fitted gate drivers
pub(super) fn gate_drivers(cx: &Ctx) -> Vec<GateDriver> {
    cx.view()
        .fitted_components()
        .filter_map(|part| by_data(cx, part).or_else(|| by_symbol(cx, part)))
        .collect()
}

fn by_data(cx: &Ctx, part: PartId) -> Option<GateDriver> {
    let entry = cx.part_data().get(part)?;
    let data = entry.data.gate_driver.as_ref()?;
    let one = |name: &String| {
        named_pins(cx.view(), part, std::slice::from_ref(name))
            .first()
            .copied()
    };
    let bootstraps = data
        .bootstraps
        .iter()
        .filter_map(|supply| {
            Some(Bootstrap {
                supply: one(&supply.pin)?,
                switch: one(&supply.switch)?,
                diode: Some(supply.diode),
                doc: Some(supply.doc.clone()),
            })
        })
        .collect();
    Some(GateDriver {
        part,
        outputs: named_pins(cx.view(), part, &data.outputs),
        bootstraps,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

fn by_symbol(cx: &Ctx, part: PartId) -> Option<GateDriver> {
    let b = cx.board();
    let class = cx.classes().get(part);
    if !class.is_ic() || class.is_regulator() {
        return None;
    }
    let placed = b.part(part);
    let mut text = placed.field("Description").unwrap_or_default().to_owned();
    if let Some(symbol) = placed.symbol.map(|s| &b.symbols[s.index()]) {
        text = format!("{text}\n{}\n{}", symbol.description, symbol.keywords);
    }
    let text = text.to_lowercase();
    if !WORDS.iter().any(|w| text.contains(w)) {
        return None;
    }
    let outputs = placed
        .pins
        .iter()
        .copied()
        .filter(|p| b.pin(*p).etype.get() == Some(&EcadPinType::Output))
        .collect();
    Some(GateDriver {
        part,
        outputs,
        bootstraps: named_bootstraps(cx, part),
        source: Provenance::Derived {
            rule: "gate driver from the symbol's description".into(),
        },
    })
}

/// The bootstrap supplies by pin name, a pair for each prefix and number (`HB1` and `HS1`, `AHB` and `AHS`)
fn named_bootstraps(cx: &Ctx, part: PartId) -> Vec<Bootstrap> {
    let b = cx.board();
    let named: Vec<(String, PinId)> = b
        .part(part)
        .pins
        .iter()
        .map(|p| (plain(&b.pin(*p).name), *p))
        .collect();
    let mut out: Vec<Bootstrap> = Vec::new();
    for (supply_name, switch_name) in BOOTSTRAP_PAIRS {
        for (name, supply) in &named {
            let Some((before, after)) = around(name, supply_name) else {
                continue;
            };
            let wanted = format!("{before}{switch_name}{after}");
            let Some((_, switch)) = named.iter().find(|(n, _)| *n == wanted) else {
                continue;
            };
            if out.iter().all(|known| known.supply != *supply) {
                out.push(Bootstrap {
                    supply: *supply,
                    switch: *switch,
                    diode: None,
                    doc: None,
                });
            }
        }
    }
    out
}

/// The channel letter before and the number after `word` in a pin name
fn around<'n>(name: &'n str, word: &str) -> Option<(&'n str, &'n str)> {
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    ["", "A", "B", "C"].into_iter().find_map(|channel| {
        let after = name.strip_prefix(channel)?.strip_prefix(word)?;
        digits(after).then_some((&name[..channel.len()], after))
    })
}

/// Upper case, without overbars and separators
fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_in_pin_names() {
        assert_eq!(around("HB", "HB"), Some(("", "")));
        assert_eq!(around("HB2", "HB"), Some(("", "2")));
        assert_eq!(around("AHB", "HB"), Some(("A", "")));
        assert_eq!(around("VBUS", "VB"), None);
        assert_eq!(around("BST1", "BST"), Some(("", "1")));
        assert_eq!(plain("V_{B}"), "VB");
    }
}
