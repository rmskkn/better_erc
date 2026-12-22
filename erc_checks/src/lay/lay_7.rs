//! `LAY-7` Test points without their net name on the silk

use super::{NM_PER_MM, SIDES, distance, on_layer, prefix};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::layout::{BoardText, Footprint, Layout, Pad};
use erc_model::system::primary_name;
use erc_model::{NetKind, PartClass};

pub struct Lay7;

static META: CheckMeta = CheckMeta {
    id: "LAY-7",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[Param {
        name: "reach",
        default: 5.0,
        unit: "mm",
        doc: "how far from a test point's pad a board text may stand and still be its label",
        choices: &[],
    }],
};

/// The shortest net name looked for anywhere in a text; a shorter one must be a word of it
const ANYWHERE_LEN_MIN: usize = 3;

/// The shortest text that counts as a short label of a net
const SHORT_LABEL_LEN_MIN: usize = 2;

/// The words of a net name or a silk text, upper case: `+3.3V` and `3V3` as `3V3`, `D+` as `DP`, `D-` as `DN`,
/// `~{RST}` as `RST`
fn words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.to_uppercase().chars().collect();
    let mut words = Vec::new();
    let mut word = String::new();
    // A decimal point was written as `V`: the unit after the decimals is not written again
    let mut decimal = false;
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|j| chars[j]);
        let after = chars.get(i + 1).copied();
        let last =
            before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric);
        match c {
            'V' if decimal => decimal = false,
            _ if c.is_alphanumeric() => word.push(c),
            '.' if before.is_some_and(|b| b.is_ascii_digit())
                && after.is_some_and(|a| a.is_ascii_digit()) =>
            {
                word.push('V');
                decimal = true;
            }
            '+' if last => word.push('P'),
            '-' if last => word.push('N'),
            '~' | '{' | '}' => {}
            _ => {
                decimal = false;
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Whether a text holds the net name (`SWCLK` or `J2 SWCLK` for `SWCLK`)
fn holds_name(text: &str, net: &[String]) -> bool {
    let text = words(text);
    let name = net.concat();
    if name.len() < ANYWHERE_LEN_MIN {
        text.contains(&name) || text.concat() == name
    } else {
        text.concat().contains(&name)
    }
}

/// Whether a text is a short label of the net: how its name starts or ends, or one of its words (`TX` for `UART_TX`)
fn short_label(text: &str, net: &[String]) -> bool {
    let label = words(text).concat();
    let name = net.concat();
    label.len() >= SHORT_LABEL_LEN_MIN
        && label.chars().any(char::is_alphabetic)
        && (name.starts_with(&label) || name.ends_with(&label) || net.contains(&label))
}

/// Whether a text prints the net name through a KiCad text variable (`${NET_NAME(1)}`, `${SHORT_NET_NAME(1)}`)
fn net_variable(text: &str) -> bool {
    text.contains("NET_NAME(")
}

/// Whether a silk text on a side the test point's copper is on names the net: any text of its footprint, or a board
/// text within `reach` nm of one of its pads
fn labelled(layout: &Layout, f: &Footprint, net: &[String], reach: f64) -> bool {
    let pads: Vec<&Pad> = f.pads.iter().map(|id| layout.pad(*id)).collect();
    let on_silk = |t: &BoardText| {
        !t.hidden
            && SIDES.iter().any(|side| {
                t.layer == format!("{}.SilkS", prefix(*side))
                    && pads.iter().any(|p| on_layer(p, *side, "Cu"))
            })
    };
    let own = f.texts.iter().any(|t| {
        let text = t.text.replace("${VALUE}", &f.value);
        // A designator is no short label: `TP1` says nothing about a net `TP1_EN`
        let designator = text == f.reference || text == "${REFERENCE}";
        on_silk(t)
            && (net_variable(&text)
                || holds_name(&text, net)
                || (!designator && short_label(&text, net)))
    });
    let beside = layout.texts.iter().any(|t| {
        on_silk(t)
            && pads.iter().any(|p| distance(p.at, t.at) <= reach)
            && (net_variable(&t.text) || holds_name(&t.text, net) || short_label(&t.text, net))
    });
    own || beside
}

impl Check for Lay7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each test point placed on the board, on a net somebody named, with no silk text that names the net: neither
    /// a text of its footprint nor a board text within `reach` of its pad, on a side its copper is on
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let reach = cx.param(&META, "reach") * NM_PER_MM;
        let mut out = Vec::new();
        for f in &layout.footprints {
            let Some(part) = f
                .part
                .filter(|p| b.is_component(*p) && cx.classes().get(*p) == PartClass::TestPoint)
            else {
                continue;
            };
            let Some(net) = b.part(part).pins.iter().find_map(|p| b.pin(*p).net) else {
                continue;
            };
            if !matches!(b.net(net).kind, NetKind::Named | NetKind::Power) {
                continue;
            }
            let full = primary_name(&b.net(net).name);
            let name = full.rsplit('/').next().unwrap_or(full);
            let net_words = words(name);
            if f.pads.is_empty() || net_words.is_empty() || labelled(layout, f, &net_words, reach) {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .part(part)
                    .related_nets([net])
                    .message(format!(
                        "test point {} is on {name}, but no silk text at it says so",
                        b.part(part).designator
                    ))
                    .fix(
                        "print the net name beside the test point; the text variable ${NET_NAME(1)} on the \
                         footprint's silk keeps it in step with the schematic",
                    )
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lay7));

#[cfg(test)]
mod tests {
    use super::{holds_name, short_label, words};

    // TP1: only its designator on the silk. TP2: its name as a board text beside it (right). TP3: the net name
    // variable (right). TP4: its name on the fab layer and as a silk text 20 mm away. TP5: `TX` for UART_TX
    // (right). TP6: `3.3V` for +3V3 (right). TP7: on the bottom, its name on the top silk. TP8: on a net nobody
    // named (right).
    #[test]
    fn test_points_without_names() {
        let found = crate::testing::fingerprints(&super::Lay7, "lay-7_test_point_names");
        assert_eq!(
            found,
            ["LAY-7:part TP1", "LAY-7:part TP4", "LAY-7:part TP7"],
            "{found:?}"
        );
    }

    #[test]
    fn names_and_labels() {
        assert_eq!(words("+3.3V"), ["3V3"]);
        assert_eq!(words("+3V3"), ["3V3"]);
        assert_eq!(words("USB_D-"), ["USB", "DN"]);
        assert_eq!(words("~{RST}"), ["RST"]);
        assert!(holds_name("J2 SWCLK", &words("SWCLK")));
        assert!(holds_name("+5V", &words("+5V")));
        assert!(!holds_name("+15V", &words("+5V")));
        assert!(short_label("CLK", &words("SWCLK")));
        assert!(!short_label("TP", &words("OUTPUT")));
        assert!(!short_label("1", &words("OUT_1")));
    }
}
