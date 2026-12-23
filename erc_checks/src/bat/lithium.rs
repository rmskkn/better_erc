//! Lithium cells, their packs and chargers: what `BAT-1`, `BAT-3` and `BAT-6` share

use super::bat_1;
use crate::Ctx;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::{net_parts, part_nets};
use erc_analysis::pins::named_pins;
use erc_analysis::power_tree::ConverterKind;
use erc_model::{NetId, NetKind, PartClass, PartId, Provenance};
use erc_parts::mpn::mpns;
use std::collections::BTreeSet;

/// The names of a charger's battery pin
pub(super) const BATTERY_PINS: &[&str] = &["BAT", "VBAT", "BATT", "VBATT", "BAT+", "BATT+"];

/// The two FET outputs of a cell protector, by the names their makers use
const PROTECTOR_GATES: &[(&str, &str)] =
    &[("OD", "OC"), ("DO", "CO"), ("DOUT", "COUT"), ("DSG", "CHG")];

/// The type a cell states
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chemistry {
    /// Lithium-ion or lithium-polymer
    LithiumIon,
    IronPhosphate,
    /// A cell that is never charged
    Primary,
}

/// What a text says of a cell: `None` when it names no type this module knows
fn chemistry(text: &str) -> Option<Chemistry> {
    let upper = text.to_uppercase();
    let words: Vec<&str> = words(&upper).collect();
    let coded = |code: &str| {
        words.iter().any(|w| {
            w.strip_prefix(code)
                .and_then(|rest| rest.get(..3))
                .is_some_and(|size| size.chars().all(|c| c.is_ascii_digit()))
        })
    };
    let says = |any_of: &[&str]| names_any(&words, any_of);
    let sized = |code: &str| words.iter().any(|w| w.contains(code));
    if coded("CR") || says(&["PRIMARY", "NONRECHARGEABLE"]) {
        Some(Chemistry::Primary)
    } else if says(&["LIFEPO", "IRONPHOSPHATE"]) || words.contains(&"LFP") {
        Some(Chemistry::IronPhosphate)
    } else if coded("LIR")
        || says(&["LIION", "LITHIUMION", "LIPO", "LITHIUMPOLYMER"])
        || sized("18650")
        || sized("21700")
    {
        Some(Chemistry::LithiumIon)
    } else {
        None
    }
}

/// Whether a cell's text says that it has a protection circuit of its own: `protected`, `with PCM`
fn states_protection(text: &str) -> bool {
    let upper = text.to_uppercase();
    let words: Vec<&str> = words(&upper).collect();
    let polarity = words.contains(&"POLARITY");
    words.iter().enumerate().any(|(i, word)| {
        let before = &words[..i];
        // `without a PCM`, `no battery protection`
        let absent = || {
            before
                .iter()
                .rev()
                .take(3)
                .any(|w| matches!(*w, "WITHOUT" | "NO"))
        };
        match *word {
            "PROTECTED" => !matches!(before.last(), Some(&("NON" | "NOT"))),
            "PCM" | "BMS" => !absent(),
            "PROTECTION" => !polarity && !absent(),
            _ => false,
        }
    })
}

/// Whether the words of a text spell one of `phrases`, written without spaces: `LI-ION` spells `LIION`, `CLIP-ON`
/// spells no `LIPO`. In a word with a digit (`3V7LIPO`) the phrase may start anywhere.
pub(super) fn names_any(words: &[&str], phrases: &[&str]) -> bool {
    (0..words.len()).any(|i| {
        let rest = words[i..].concat();
        let coded = words[i].contains(|c: char| c.is_ascii_digit());
        phrases
            .iter()
            .any(|p| rest.starts_with(p) || (coded && words[i].contains(p)))
    })
}

pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// The texts that say what a part is, each with its source: its value, description, part numbers and library symbol
fn texts(cx: &Ctx, part: PartId) -> Vec<(String, Provenance)> {
    let view = cx.view();
    let numbers = mpns(view, part).into_iter().map(|(field, _)| field);
    let mut out: Vec<(String, Provenance)> = ["Value", "Description"]
        .into_iter()
        .chain(numbers)
        .filter_map(|field| view.field_fact(part, field))
        .map(|fact| (fact.value.clone(), fact.source.clone()))
        .collect();
    if let Some(symbol) = cx.board().part(part).symbol {
        let symbol = &cx.board().symbols[symbol.index()];
        out.push((
            format!("{} {}", symbol.description, symbol.keywords),
            Provenance::Derived {
                rule: "the description of the library symbol".into(),
            },
        ));
    }
    out
}

/// A lithium cell on the board
pub(crate) struct Cell {
    pub part: PartId,
    /// The text that names its type, and where that is from
    pub kind: String,
    pub source: Provenance,
    chemistry: Chemistry,
    protected: bool,
}

/// The cell of a battery part that states a rechargeable lithium type. `None` without one, or when a text names a
/// primary type (a holder for either).
fn cell(cx: &Ctx, part: PartId) -> Option<Cell> {
    let texts = texts(cx, part);
    if texts
        .iter()
        .any(|(t, _)| chemistry(t) == Some(Chemistry::Primary))
    {
        return None;
    }
    let protected = texts.iter().any(|(t, _)| states_protection(t));
    let (chemistry, kind, source) = texts
        .into_iter()
        .find_map(|(text, source)| Some((chemistry(&text)?, text, source)))?;
    Some(Cell {
        part,
        kind,
        source,
        chemistry,
        protected,
    })
}

/// Lithium cells that share a terminal, or a pack that plugs into the board
pub(crate) struct Pack {
    /// Empty for a pack that plugs in
    pub cells: Vec<Cell>,
    /// The connectors or battery parts of no stated type on a charger's battery net
    pub plugs: BTreeSet<PartId>,
    /// The charger of a pack that plugs in
    pub charger: Option<PartId>,
    /// The nets of the terminals, grounds left out
    pub terminals: BTreeSet<NetId>,
}

/// What guards a pack against overcharge, deep discharge and a short
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Protection {
    /// A protector on the board, or the pack's own by the project or the cell's text
    Present,
    Missing,
    /// A pack off the board of which nothing is said
    Unstated,
}

impl Pack {
    pub fn parts(&self) -> BTreeSet<PartId> {
        let cells = self.cells.iter().map(|c| c.part);
        cells.chain(self.plugs.iter().copied()).collect()
    }

    /// Whether a cell is lithium iron phosphate, which is discharged further than the other types
    pub fn is_iron_phosphate(&self) -> bool {
        self.cells
            .iter()
            .any(|c| c.chemistry == Chemistry::IronPhosphate)
    }

    pub fn protection(&self, cx: &Ctx) -> Protection {
        let setting = cx.choice(&bat_1::META, bat_1::PACK);
        let stated = setting == "protected" || self.cells.iter().any(|c| c.protected);
        if stated || self.has_protector(cx) {
            Protection::Present
        } else if self.cells.is_empty() && setting == "unstated" {
            Protection::Unstated
        } else {
            Protection::Missing
        }
    }

    /// Whether a protector is wired to a terminal, through resistors, switches and transistors too
    fn has_protector(&self, cx: &Ctx) -> bool {
        let feed = cx.param(&bat_1::META, bat_1::PROTECTOR_FEED);
        let pass = |l: &Link| match l.kind {
            LinkKind::Resistor => l.ohms.is_none_or(|r| r <= feed),
            LinkKind::Diode => false,
            _ => true,
        };
        let nets: Vec<NetId> = cx
            .feeds()
            .region(self.terminals.iter().copied(), &pass)
            .into_keys()
            .collect();
        net_parts(cx.board(), &nets)
            .into_iter()
            .any(|p| cx.fitted(p) && is_protector(cx, p))
    }
}

/// Whether an IC protects lithium cells: its text says so, or it has the two gate outputs of a protector. The
/// protection of a charger or another regulator does not guard the cell against the load.
fn is_protector(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    if !class.is_ic() && class != PartClass::Unknown {
        return false;
    }
    let text: String = texts(cx, part)
        .into_iter()
        .map(|(t, _)| t.to_uppercase() + " ")
        .collect();
    let says = |any_of: &[&str]| any_of.iter().any(|w| text.contains(w));
    let guards = says(&["PROTECT"])
        && says(&["BATTER", "LI-ION", "LI-PO", "LIPO", "LITHIUM", "CELL"])
        && !class.is_regulator();
    let has = |name: &str| !named_pins(cx.view(), part, &[name.to_owned()]).is_empty();
    guards
        || says(&["OVERDISCHARGE", "OVER-DISCHARGE"])
        || PROTECTOR_GATES.iter().any(|(a, b)| has(a) && has(b))
}

/// The nets joined to `from` by fuses, ferrites, net ties and resistors too small to matter to a supply current
pub(super) fn wired(cx: &Ctx, from: impl IntoIterator<Item = NetId>) -> BTreeSet<NetId> {
    let pass = |l: &Link| match l.kind {
        LinkKind::Ferrite | LinkKind::Fuse | LinkKind::NetTie | LinkKind::Internal => true,
        LinkKind::Resistor => l.ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
        LinkKind::Inductor
        | LinkKind::Diode
        | LinkKind::Switch
        | LinkKind::Jumper
        | LinkKind::Transistor => false,
    };
    cx.feeds().region(from, &pass).into_keys().collect()
}

/// The battery chargers with the net each charges: that of its battery pin, else of its one output
pub(super) fn chargers(cx: &Ctx) -> Vec<(PartId, NetId)> {
    let b = cx.board();
    let tree = cx.power_tree();
    let parts: BTreeSet<PartId> = tree
        .converters
        .iter()
        .filter(|c| c.kind == ConverterKind::Charger)
        .map(|c| c.part)
        .collect();
    let names: Vec<String> = BATTERY_PINS.iter().map(|n| (*n).to_owned()).collect();
    parts
        .into_iter()
        .filter_map(|part| {
            let named = named_pins(cx.view(), part, &names);
            let nets: BTreeSet<NetId> = if named.is_empty() {
                tree.of_part(part).filter_map(|c| c.output).collect()
            } else {
                named.into_iter().filter_map(|p| b.pin(p).net).collect()
            };
            let mut live = nets
                .into_iter()
                .filter(|n| !cx.power().is_ground(*n) && b.net(*n).kind != NetKind::Unconnected);
            match (live.next(), live.next()) {
                (Some(net), None) => Some((part, net)),
                _ => None,
            }
        })
        .collect()
}

/// Whether the project says that the packs of the design protect themselves
pub(crate) fn states_protected_packs(cx: &Ctx) -> bool {
    cx.choice(&bat_1::META, bat_1::PACK) == "protected"
}

/// The lithium cells of the board by the terminals they share, then the packs that plug into the battery net of a
/// charger
pub(crate) fn packs(cx: &Ctx) -> Vec<Pack> {
    let b = cx.board();
    let mut packs: Vec<Pack> = Vec::new();
    for part in cx.view().fitted_components() {
        if cx.classes().get(part) != PartClass::Battery {
            continue;
        }
        let Some(cell) = cell(cx, part) else {
            continue;
        };
        let mut terminals = part_nets(b, part);
        terminals.retain(|n| !cx.power().is_ground(*n) && b.net(*n).kind != NetKind::Unconnected);
        let (shared, apart): (Vec<Pack>, Vec<Pack>) = packs
            .into_iter()
            .partition(|p| !p.terminals.is_disjoint(&terminals));
        packs = apart;
        let mut pack = Pack {
            cells: Vec::new(),
            plugs: BTreeSet::new(),
            charger: None,
            terminals,
        };
        for other in shared {
            pack.cells.extend(other.cells);
            pack.terminals.extend(other.terminals);
        }
        pack.cells.push(cell);
        packs.push(pack);
    }
    let own: BTreeSet<PartId> = packs.iter().flat_map(Pack::parts).collect();
    for (charger, battery) in chargers(cx) {
        let terminals = wired(cx, [battery]);
        let nets: Vec<NetId> = terminals.iter().copied().collect();
        let on_net = net_parts(b, &nets);
        if !on_net.is_disjoint(&own) {
            continue;
        }
        let plugs: BTreeSet<PartId> = on_net
            .into_iter()
            .filter(|p| {
                let class = cx.classes().get(*p);
                cx.fitted(*p) && (class.is_connector() || class == PartClass::Battery)
            })
            .collect();
        if !plugs.is_empty() {
            packs.push(Pack {
                cells: Vec::new(),
                plugs,
                charger: Some(charger),
                terminals,
            });
        }
    }
    packs
}

#[cfg(test)]
mod tests {
    use super::{Chemistry, chemistry, states_protection};

    #[test]
    fn cell_types() {
        for t in [
            "Li-Ion 18650",
            "INR18650-35E",
            "LiPo 1000mAh",
            "Li-Polymer pack",
            "Lithium-ion cell",
            "LIR2032",
            "Battery 3V7LiPo",
        ] {
            assert_eq!(chemistry(t), Some(Chemistry::LithiumIon), "{t}");
        }
        for t in ["LiFePO4 18650", "LFP cell"] {
            assert_eq!(chemistry(t), Some(Chemistry::IronPhosphate), "{t}");
        }
        for t in ["CR2032", "CR2032/LIR2032", "Non-rechargeable lithium-ion"] {
            assert_eq!(chemistry(t), Some(Chemistry::Primary), "{t}");
        }
        for t in [
            "Battery_Cell",
            "Single-cell battery",
            "Clip-on battery holder",
            "NiMH AA",
            "CR",
            "3 V",
        ] {
            assert_eq!(chemistry(t), None, "{t}");
        }
    }

    #[test]
    fn stated_protection() {
        for t in [
            "LiPo with PCM",
            "Protected 18650",
            "Li-Ion, protection circuit",
            "Protected cell without tabs",
        ] {
            assert!(states_protection(t), "{t}");
        }
        for t in [
            "Unprotected 18650",
            "Non-protected 18650",
            "18650, not protected",
            "18650 without protection",
            "Li-Ion without a PCM",
            "LiPo, no BMS",
            "Holder with polarity protection",
            "LiPo 500mAh",
        ] {
            assert!(!states_protection(t), "{t}");
        }
    }
}
