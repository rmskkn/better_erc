//! `LEAK-4` Resistor divider or pull through a normally closed button or switch

use crate::io::net_pulls;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};

pub struct Leak4;

static META: CheckMeta = CheckMeta {
    id: "LEAK-4",
    category: "LEAK",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_current",
        default: 100e-6,
        unit: "A",
        doc: "the current a closed contact may draw at rest (the project's budget)",
        choices: &[],
    }],
};

/// How symbols and descriptions write a normally closed contact, lower case (`SW_Push_Open`, `SW_Reed_Opener`)
const CLOSED_AT_REST: &[&str] = &[
    "normally closed",
    "normally-closed",
    "default-closed",
    "push-to-open",
    "opener",
    "break contact",
];

const OPEN_AT_REST: &[&str] = &["normally open", "normally-open"];

/// A way from one side of a contact to a rail or ground: directly, or through a pull
struct Way {
    to: NetId,
    ohms: f64,
    parts: Vec<PartId>,
}

/// The current through a closed contact
struct Path {
    from: NetId,
    to: NetId,
    volts: f64,
    ohms: f64,
    parts: Vec<PartId>,
}

/// Whether a text abbreviates a normally closed contact, `NC` as a word in capitals (`SW_NC`, `SPST-NC`), and no
/// normally open one
fn abbreviates_closed(text: &str) -> bool {
    let word = |wanted: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == wanted)
    };
    word("NC") && !word("NO")
}

/// What says that the contact is closed at rest: its pin names, or the text of a part with one contact
pub(crate) fn closed_at_rest(cx: &Ctx, contact: &Edge) -> Option<Provenance> {
    let b = cx.board();
    let names = [contact.pins.0, contact.pins.1].map(|p| b.pin(p).name.to_uppercase());
    let named = |word: &str| names.iter().any(|n| n.starts_with(word));
    if named("NO") {
        return None;
    }
    if named("NC") && (named("COM") || names.iter().any(|n| n == "C")) {
        return Some(Provenance::Derived {
            rule: "pin names NC and COM or C".into(),
        });
    }
    let contacts = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| e.part == contact.part && e.element == Element::Switch);
    if contacts.count() != 1 {
        return None;
    }
    let part = b.part(contact.part);
    let symbol = part.symbol.map(|s| &b.symbols[s.index()]);
    let text = format!(
        "{} {} {} {}",
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        cx.view().field(contact.part, "Description").unwrap_or(""),
        cx.view().value_text(contact.part).unwrap_or(""),
    );
    let short = abbreviates_closed(&text);
    let text = text.to_lowercase();
    if OPEN_AT_REST.iter().any(|w| text.contains(w)) {
        return None;
    }
    let word = CLOSED_AT_REST
        .iter()
        .find(|w| text.contains(**w))
        .or(short.then_some(&"NC"))?;
    Some(Provenance::Derived {
        rule: format!("the switch's description or keywords say `{word}`"),
    })
}

/// The rails and grounds on `net` or behind its pulls
fn ways(cx: &Ctx, net: NetId) -> Vec<Way> {
    if cx.power().is_power_net(net) {
        return vec![Way {
            to: net,
            ohms: 0.0,
            parts: Vec::new(),
        }];
    }
    let pulls = net_pulls(cx, net);
    pulls
        .up
        .iter()
        .chain(&pulls.down)
        .filter_map(|p| {
            Some(Way {
                to: p.to,
                ohms: p.ohms(cx.classes(), cx.values())?,
                parts: p.parts().collect(),
            })
        })
        .collect()
}

fn volts(cx: &Ctx, net: NetId) -> Option<f64> {
    if cx.power().is_ground(net) {
        Some(0.0)
    } else {
        cx.power_tree().volts(net)
    }
}

/// The path through the closed contact that draws the most, higher side first
fn heaviest(cx: &Ctx, contact: &Edge) -> Option<Path> {
    let ends = ways(cx, contact.b);
    let mut found: Vec<Path> = Vec::new();
    for start in ways(cx, contact.a) {
        for end in &ends {
            let ohms = start.ohms + end.ohms;
            let (Some(a), Some(b)) = (volts(cx, start.to), volts(cx, end.to)) else {
                continue;
            };
            if ohms <= 0.0 || a == b {
                continue;
            }
            let (from, to) = if a > b {
                (start.to, end.to)
            } else {
                (end.to, start.to)
            };
            found.push(Path {
                from,
                to,
                volts: (a - b).abs(),
                ohms,
                parts: start.parts.iter().chain(&end.parts).copied().collect(),
            });
        }
    }
    found
        .into_iter()
        .max_by(|x, y| (x.volts / x.ohms).total_cmp(&(y.volts / y.ohms)))
}

impl Check for Leak4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The contacts of fitted switches that are closed at rest, by their pin names or their symbol, with a rail or
    /// ground on or behind a pull at each side, drawing more than `max_current`
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let max_current = cx.param(&META, "max_current");
        let mut out = Vec::new();
        for contact in &cx.conduction().edges {
            if contact.element != Element::Switch || !cx.classes().get(contact.part).is_switch() {
                continue;
            }
            let Some(closed) = closed_at_rest(cx, contact) else {
                continue;
            };
            let Some(path) = heaviest(cx, contact) else {
                continue;
            };
            let amps = path.volts / path.ohms;
            if amps <= max_current {
                continue;
            }
            let switch = &b.part(contact.part).designator;
            let mut f = cx
                .finding(&META)
                .part(contact.part)
                .parts(path.parts.iter().copied())
                .related_nets([path.from, path.to])
                .message(format!(
                    "{switch} is closed at rest: {} ({}) from {} to {} through it draws {} all the time",
                    designators(cx, path.parts.iter().copied()),
                    format_si(path.ohms, Unit::Ohm),
                    b.net(path.from).name,
                    b.net(path.to).name,
                    format_si(amps, Unit::Ampere),
                ))
                .fact(format!("{switch} contact"), "normally closed", closed)
                .fact(
                    "resistance",
                    format_si(path.ohms, Unit::Ohm),
                    Provenance::Derived {
                        rule: "the Value fields along the path, in series".into(),
                    },
                )
                .fact(
                    "max_current",
                    format_si(max_current, Unit::Ampere),
                    cx.param_source(&META, "max_current"),
                )
                .input("volts", path.volts)
                .input("ohms", path.ohms)
                .fix("the normally open contact with the logic inverted, a larger resistor, or a pull-up that is switched on only to read the contact");
            for net in [path.from, path.to] {
                if let Some(v) = cx.power_tree().voltage(net) {
                    f = f.fact(
                        format!("{} voltage", b.net(net).name),
                        format_si(v.value.0.nominal, Unit::Volt),
                        v.source.clone(),
                    );
                }
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Leak4));

#[cfg(test)]
mod tests {
    #[test]
    fn closed_contacts() {
        // SW1 a normally closed button, SW3 the NC throw of a changeover switch, SW5 in a divider, SW7 whose value says
        // `SPST-NC`. Right: SW2
        // normally open, SW4 on its NO throw, SW6 behind 1 MΩ
        let found = crate::testing::fingerprints(&super::Leak4, "leak-4_closed_contacts");
        assert_eq!(
            found,
            [
                "LEAK-4:part R1|part SW1",
                "LEAK-4:part R3|part SW3",
                "LEAK-4:part R5|part R6|part SW5",
                "LEAK-4:part R8|part SW7"
            ],
            "{found:?}"
        );
    }
}
