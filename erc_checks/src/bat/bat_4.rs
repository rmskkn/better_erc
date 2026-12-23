//! `BAT-4` Primary cell with a path that can charge it

use super::lithium::{names_any, words};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::feed::SourceKind;
use erc_analysis::value::{format_si, value_text};
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use erc_parts::mpn::mpns;
use std::collections::{BTreeSet, VecDeque};

pub struct Bat4;

static META: CheckMeta = CheckMeta {
    id: "BAT-4",
    category: "BAT",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "reverse_current",
            default: 1e-6,
            unit: "A",
            doc: "the charge current a primary cell may see, from the supply's voltage over the resistors on the way",
            choices: &[],
        },
        Param {
            name: "max_chain",
            default: 6.0,
            unit: "",
            doc: "the most parts in series followed from a cell to a supply",
            choices: &[],
        },
    ],
};

/// What a text says of a cell: `Some(true)` for a primary type (`CR2032`, `LR44`, `alkaline`), `Some(false)` for a
/// rechargeable one (`LIR2032`, `ML1220`, `Li-Ion`), `None` when it names neither
fn primary(text: &str) -> Option<bool> {
    let text = text.to_uppercase();
    let non_rechargeable = ["NON-RECHARGEABLE", "NON RECHARGEABLE", "NONRECHARGEABLE"]
        .iter()
        .any(|w| text.contains(w));
    let words: Vec<&str> = words(&text).collect();
    // A letter code with the cell's size: at least `digits` digits, then a short suffix (`CR123A`, `CR2032H`)
    let coded = |codes: &[&str], digits: usize| {
        words.iter().any(|word| {
            codes.iter().any(|code| {
                word.strip_prefix(code).is_some_and(|rest| {
                    let suffix = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                    rest.len() - suffix.len() >= digits
                        && suffix.len() <= 3
                        && suffix.chars().all(|c| c.is_ascii_alphabetic())
                })
            })
        })
    };
    let rechargeable = (!non_rechargeable && text.contains("RECHARGEABLE"))
        || coded(&["LIR", "ML", "VL", "MS"], 3)
        || names_any(
            &words,
            &["LIION", "LITHIUMION", "LIPO", "LIFEPO", "NIMH", "NICD"],
        );
    if rechargeable {
        Some(false)
    } else if non_rechargeable
        || text.contains("ALKALINE")
        || text.contains("PRIMARY")
        || coded(&["CR", "BR", "ER"], 3)
        || coded(&["LR", "SR"], 1)
    {
        Some(true)
    } else {
        None
    }
}

/// The text that says a battery is a primary cell, with its source: its value, part number or description. `None`
/// when none does, or when one names a rechargeable type (a holder for either).
fn primary_type(cx: &Ctx, cell: PartId) -> Option<(String, Provenance)> {
    let b = cx.board();
    let view = cx.view();
    let mut texts: Vec<(String, Provenance)> = Vec::new();
    if let Some(value) = value_text(view, cell) {
        texts.push((value.fact.value.clone(), value.fact.source.clone()));
    }
    for (field, mpn) in mpns(view, cell) {
        if let Some(fact) = view.field_fact(cell, field) {
            texts.push((mpn.to_owned(), fact.source.clone()));
        }
    }
    if let Some(fact) = view.field_fact(cell, "Description") {
        texts.push((fact.value.clone(), fact.source.clone()));
    }
    if let Some(symbol) = b.part(cell).symbol {
        texts.push((
            b.symbols[symbol.index()].description.clone(),
            Provenance::Derived {
                rule: "the description of the library symbol".into(),
            },
        ));
    }
    if texts.iter().any(|(t, _)| primary(t) == Some(false)) {
        return None;
    }
    texts.into_iter().find(|(t, _)| primary(t) == Some(true))
}

/// The net of a cell's positive terminal: by the pin's name, else the one net beside a ground
fn positive_net(cx: &Ctx, cell: PartId) -> Option<NetId> {
    let b = cx.board();
    let pins = || b.part(cell).pins.iter().map(|p| b.pin(*p));
    let ground = |n: NetId| cx.power().is_ground(n);
    let named = pins().find(|p| {
        matches!(
            p.name.to_uppercase().as_str(),
            "+" | "P" | "POS" | "POSITIVE" | "B+" | "BAT+" | "BATT+" | "VBAT+" | "V+"
        )
    });
    if let Some(pin) = named {
        return pin.net.filter(|n| !ground(*n));
    }
    let nets: BTreeSet<NetId> = pins().filter_map(|p| p.net).collect();
    let mut live = nets.iter().copied().filter(|n| !ground(*n));
    match (live.next(), live.next()) {
        (Some(net), None) if nets.len() == 2 => Some(net),
        _ => None,
    }
}

/// A supply that can drive current into a cell
struct Charging {
    net: NetId,
    supply: PartId,
    /// The parts on the way, from the cell
    through: Vec<PartId>,
}

/// A way back from a cell to a net that conducts into it
struct Step {
    net: NetId,
    through: Vec<PartId>,
    ohms: f64,
    diode: bool,
}

/// The nearest supply with a DC path into the cell's net, diodes only from anode to cathode
fn charged_by(cx: &Ctx, cell: PartId, positive: NetId) -> Option<Charging> {
    let max_chain = cx.param(&META, "max_chain") as usize;
    let fed_by_cell = downstream(cx, positive, max_chain);
    let mut seen = BTreeSet::from([positive]);
    let mut queue = VecDeque::from([Step {
        net: positive,
        through: Vec::new(),
        ohms: 0.0,
        diode: false,
    }]);
    while let Some(step) = queue.pop_front() {
        if let Some(supply) = supply_on(cx, cell, &step, &fed_by_cell) {
            if !limited(cx, &step) {
                return Some(Charging {
                    net: step.net,
                    supply,
                    through: step.through,
                });
            }
            continue;
        }
        if step.through.len() >= max_chain {
            continue;
        }
        for edge in cx.conduction().edges_at(step.net) {
            let far = edge.far(step.net);
            if cx.power().is_ground(far) || !edge.passes(far, Mode::Dc) {
                continue;
            }
            let ohms = match edge.element {
                Element::Resistor(Some(ohms)) => ohms,
                // A resistor whose value does not read may be large enough
                Element::Resistor(None) => continue,
                _ => 0.0,
            };
            if !seen.insert(far) {
                continue;
            }
            let mut through = step.through.clone();
            through.push(edge.part);
            queue.push_back(Step {
                net: far,
                through,
                ohms: step.ohms + ohms,
                diode: step.diode || edge.element == Element::Diode,
            });
        }
    }
    None
}

/// The nets the cell itself supplies
fn downstream(cx: &Ctx, positive: NetId, parts_max: usize) -> BTreeSet<NetId> {
    let limits = Limits {
        parts_max,
        stop_at_power: false,
    };
    cx.conduction()
        .reach(cx.power(), positive, Mode::Dc, limits)
        .into_iter()
        .map(|path| path.end)
        .chain([positive])
        .collect()
}

/// The part that supplies the net of `step`: a regulator, charger, load switch or power output not fed by the cell
/// alone, or a connector behind a diode. Without a diode a connector may as well hand the cell's voltage out.
fn supply_on(cx: &Ctx, cell: PartId, step: &Step, fed_by_cell: &BTreeSet<NetId>) -> Option<PartId> {
    let tree = cx.power_tree();
    let from_cell = |part: PartId| {
        let mut inputs = tree.of_part(part).flat_map(|c| &c.inputs).peekable();
        inputs.peek().is_some() && inputs.all(|n| fed_by_cell.contains(n))
    };
    let made = tree.made_by(step.net).map(|c| c.part);
    let sources = cx.feeds().sources_on(step.net).iter();
    made.into_iter()
        .chain(
            sources
                .filter(|s| match s.kind {
                    SourceKind::Regulator | SourceKind::LoadSwitch | SourceKind::PowerOut => true,
                    SourceKind::Connector => step.diode,
                    SourceKind::Battery => false,
                })
                .map(|s| s.part),
        )
        .find(|part| *part != cell && !from_cell(*part))
}

/// Whether the resistors on the way keep the current below what a primary cell may see, the cell taken as empty
fn limited(cx: &Ctx, step: &Step) -> bool {
    cx.power_tree()
        .volts_max(step.net)
        .is_some_and(|volts| volts <= step.ohms * cx.param(&META, "reverse_current"))
}

impl Check for Bat4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The batteries stated as primary cells whose positive terminal a supply conducts into, straight or through
    /// resistors and forward diodes
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for cell in cx.view().fitted_components() {
            if cx.classes().get(cell) != PartClass::Battery {
                continue;
            }
            let Some((kind, source)) = primary_type(cx, cell) else {
                continue;
            };
            let Some(positive) = positive_net(cx, cell) else {
                continue;
            };
            if let Some(charging) = charged_by(cx, cell, positive) {
                out.push(finding(cx, cell, positive, (kind, source), &charging));
            }
        }
        out
    }
}

fn finding(
    cx: &Ctx,
    cell: PartId,
    positive: NetId,
    (kind, source): (String, Provenance),
    charging: &Charging,
) -> Finding {
    let b = cx.board();
    let name = &b.part(cell).designator;
    let rail = &b.net(charging.net).name;
    let supply = designators(cx, [charging.supply]);
    let way = if charging.through.is_empty() {
        format!("is on {rail} together with {supply}")
    } else {
        format!(
            "takes current from {rail} ({supply}) through {}",
            designators(cx, charging.through.iter().copied())
        )
    };
    let mut f = cx
        .finding(&META)
        .part(cell)
        .net(positive)
        .related_nets([charging.net])
        .related_parts(charging.through.iter().copied().chain([charging.supply]))
        .message(format!(
            "{name} ({kind}) is a primary cell and {way}: nothing blocks a charge current into it"
        ))
        .input("cell", &kind)
        .fact(format!("{name} type"), &kind, source);
    if let Some(volts) = cx.power_tree().voltage(charging.net) {
        f = f.fact(
            format!("{rail} voltage"),
            format_si(volts.value.0.nominal, Unit::Volt),
            volts.source.clone(),
        );
    }
    f.fix("a low-leakage diode in series with the cell, its anode to the cell, and a resistor that limits the current if the diode fails")
        .build()
}

inventory::submit!(Registered(&Bat4));

#[cfg(test)]
mod tests {
    use super::primary;

    #[test]
    fn cell_types() {
        for t in [
            "CR2032",
            "CR123A",
            "Holder for CR1220",
            "LR44",
            "AA alkaline",
            "Non-rechargeable lithium cell",
        ] {
            assert_eq!(primary(t), Some(true), "{t}");
        }
        for t in [
            "LIR2032",
            "CR2032/LIR2032",
            "ML1220",
            "Li-Ion",
            "Rechargeable cell",
        ] {
            assert_eq!(primary(t), Some(false), "{t}");
        }
        for t in [
            "Battery_Cell",
            "Single-cell battery",
            "BAT-HLD-001",
            "Clip-on battery holder",
            "CR",
            "3 V",
        ] {
            assert_eq!(primary(t), None, "{t}");
        }
    }

    #[test]
    fn primary_cells_charged() {
        // BT9's description says "clip-on", which spells no LiPo. Right: BT3 (its own diode), BT4 (rechargeable), BT5 (no type stated), BT7 (only a divider to ground), BT8
        // (10 MΩ to the rail)
        let found = crate::testing::fingerprints(&super::Bat4, "bat-4_primary_cells");
        assert_eq!(
            found,
            [
                "BAT-4:net +3V0|part BT2",
                "BAT-4:net /VB1|part BT1",
                "BAT-4:net /VB6|part BT6",
                "BAT-4:net /VB9|part BT9",
            ],
            "{found:?}"
        );
    }
}
