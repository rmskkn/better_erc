//! `LIB-11` Footprint pad to symbol pin mapping wrong for a polarized part

use super::model_entries::board_file;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::class::DiodeKind;
use erc_model::layout::{FootprintId, Geom, Layout, Pt};
use erc_model::{LocalFootprint, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib11;

static META: CheckMeta = CheckMeta {
    id: "LIB-11",
    category: "LIB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::PinRoles],
    overlaps: &["BOM-8"],
    params: &[Param {
        name: "bar_offset",
        default: 0.5,
        unit: "mm",
        doc: "how much further the silkscreen of a diode's footprint reaches past one pad than past the other to count as its cathode bar",
        choices: &[],
    }],
};

/// Packages with two leads on one side and lead 3 alone on the other, as footprint names start
const THREE_LEADS: &[&str] = &["SOT-23", "SOT-323", "SOT-346", "SC-59", "SC-70", "TO-236AB"];

/// A diode drawn with one anode and one cathode and no other pin
struct Diode {
    part: PartId,
    kind: Option<DiodeKind>,
    anode: PinId,
    cathode: PinId,
}

/// The fitted two-pin diodes with a polarity. An LED is left out: a mark on its footprint may show either end.
fn diodes(cx: &Ctx) -> Vec<Diode> {
    let b = cx.board();
    cx.view()
        .fitted_components()
        .filter_map(|part| {
            let PartClass::Diode { kind } = cx.classes().get(part) else {
                return None;
            };
            let both_ways = DiodeKind::Tvs {
                bidirectional: Some(true),
            };
            if kind == Some(DiodeKind::Led) || kind == Some(both_ways) {
                return None;
            }
            let &[one, other] = b.part(part).pins.as_slice() else {
                return None;
            };
            let (anode, cathode) = match (cx.pins().what(one), cx.pins().what(other)) {
                (Some(PinUse::Anode), Some(PinUse::Cathode)) => (one, other),
                (Some(PinUse::Cathode), Some(PinUse::Anode)) => (other, one),
                _ => return None,
            };
            Some(Diode {
                part,
                kind,
                anode,
                cathode,
            })
        })
        .collect()
}

/// The points that bound a shape
fn points(geom: &Geom) -> Vec<Pt> {
    match geom {
        Geom::Line(a, b) | Geom::Rect(a, b) => vec![*a, *b],
        Geom::Circle { center, radius } => vec![
            Pt {
                x: center.x - radius,
                y: center.y - radius,
            },
            Pt {
                x: center.x + radius,
                y: center.y + radius,
            },
        ],
        Geom::Arc { start, mid, end } => vec![*start, *mid, *end],
        Geom::Poly(points) => points.clone(),
        Geom::Bezier(points) => points.to_vec(),
    }
}

/// The number of the pad at the cathode bar of a two-pad footprint: the pad whose side the silkscreen reaches at
/// least `offset` mm further out on. `None` when both sides are alike, and for any other number of pads.
fn barred_pad(f: &LocalFootprint, offset: f64) -> Option<String> {
    let mut pads: BTreeMap<&str, Pt> = BTreeMap::new();
    for pad in f.pads.iter().filter(|p| !p.number.is_empty()) {
        pads.entry(&pad.number).or_insert(pad.at);
    }
    let mut pads = pads.into_iter();
    let (Some((one, a)), Some((other, b)), None) = (pads.next(), pads.next(), pads.next()) else {
        return None;
    };
    let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let length = dx.hypot(dy);
    if length == 0.0 {
        return None;
    }
    // Along the line from pad to pad, in nm from the middle between them
    let along = |p: Pt| {
        let (x, y) = (p.x as f64 - a.x as f64, p.y as f64 - a.y as f64);
        (x * dx + y * dy) / length - length / 2.0
    };
    let (low, high) = f
        .footprint
        .graphics
        .iter()
        .filter(|s| s.layer == "F.SilkS")
        .flat_map(|s| points(&s.geom))
        .map(along)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), t| {
            (low.min(t), high.max(t))
        });
    if low > high {
        return None;
    }
    let further = (-low - high) / 1e6;
    if further >= offset {
        Some(one.to_owned())
    } else if -further >= offset {
        Some(other.to_owned())
    } else {
        None
    }
}

/// The placed footprint of each part
fn placed(layout: &Layout) -> BTreeMap<PartId, FootprintId> {
    let mut out = BTreeMap::new();
    for (i, f) in layout.footprints.iter().enumerate() {
        if let Some(part) = f.part {
            out.entry(part).or_insert(FootprintId::from_index(i));
        }
    }
    out
}

/// The diodes whose symbol has the anode at the pad with the footprint's cathode bar, by footprint and that pad
fn against_the_bar<'d>(
    cx: &Ctx,
    layout: &Layout,
    diodes: &'d [Diode],
) -> BTreeMap<(String, String), Vec<&'d Diode>> {
    let b = cx.board();
    let offset = cx.param(&META, "bar_offset");
    let placed = placed(layout);
    let mut out: BTreeMap<(String, String), Vec<&Diode>> = BTreeMap::new();
    for d in diodes {
        let Some(id) = placed.get(&d.part) else {
            continue;
        };
        if let Some(pad) = barred_pad(&layout.local_footprint(*id), offset)
            && b.pin(d.anode).number == pad
        {
            let lib_id = layout.footprint(*id).lib_id.clone();
            out.entry((lib_id, pad)).or_default().push(d);
        }
    }
    out
}

/// Whether the part's footprint is a three-lead package, by its name, with a pad 3 where the board file has it
fn three_leads(cx: &Ctx, part: PartId) -> bool {
    let named = cx
        .view()
        .field(part, "Footprint")
        .and_then(|f| f.rsplit(':').next())
        .and_then(|name| name.split('_').next())
        .is_some_and(|package| THREE_LEADS.contains(&package));
    let mut on_board = cx
        .board()
        .layout
        .iter()
        .flat_map(|l| l.footprints.iter().map(move |f| (l, f)))
        .filter(|(_, f)| f.part == Some(part));
    named && on_board.all(|(l, f)| f.pads.iter().any(|id| l.pad(*id).number == "3"))
}

/// Whether no diode of a three-lead package can be drawn as this one: one diode is on pads 1 and 3 or 2 and 3, and
/// of two in series pad 1 is the anode and pad 2 the cathode. A Zener is left out, as a shunt reference drawn as
/// one may have its cathode on pad 1 and its anode on pad 2.
fn never_in_three_leads(cx: &Ctx, d: &Diode) -> bool {
    let b = cx.board();
    matches!(d.kind, Some(DiodeKind::Schottky | DiodeKind::Rectifier))
        && b.pin(d.cathode).number == "1"
        && b.pin(d.anode).number == "2"
        && three_leads(cx, d.part)
}

impl Check for Lib11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted two-pin diodes, LEDs and bidirectional parts left out. On a placed footprint with a cathode bar on the
    /// silkscreen: the bar against the pad of the symbol's anode, one finding per footprint. And a Schottky or
    /// rectifier diode with cathode 1 and anode 2 in a three-lead package.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let diodes = diodes(cx);
        let mut out = Vec::new();
        if let Some(layout) = b.layout.as_ref() {
            for ((lib_id, pad), group) in against_the_bar(cx, layout, &diodes) {
                let parts: BTreeSet<PartId> = group.iter().map(|d| d.part).collect();
                out.push(
                    cx.finding(&META)
                        .parts(parts.iter().copied())
                        .message(format!(
                            "{} on footprint {lib_id}: the cathode bar on the silkscreen is at pad {pad}, which is \
                             the anode in the symbol",
                            designators(cx, parts)
                        ))
                        .fact("cathode bar", format!("pad {pad}"), board_file(cx))
                        .input("footprint", &lib_id)
                        .input("anode", &pad)
                        .fix(
                            "compare the symbol's pin names and drawing with the datasheet: give the cathode the \
                             number of the pad at the bar, then check the nets on both pins",
                        )
                        .build(),
                );
            }
        }
        for d in diodes.iter().filter(|d| never_in_three_leads(cx, d)) {
            out.push(
                cx.finding(&META)
                    .part(d.part)
                    .related_pins([d.cathode, d.anode])
                    .message(format!(
                        "{} is a diode in a three-lead package with its cathode on pad 1, its anode on pad 2 and \
                         nothing on pad 3: no diode of such a package is connected that way",
                        b.part(d.part).designator
                    ))
                    .input(
                        "footprint",
                        cx.view().field(d.part, "Footprint").unwrap_or_default(),
                    )
                    .fix("use a three-pin symbol with the pinout of the part's datasheet")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lib11));

#[cfg(test)]
mod tests {
    // On a footprint with the bar at pad 1: D1 cathode 1 (right), D2 and D3 (turned by 90 degrees) anode 1, D5 an
    // LED with anode 1 (not judged). D4: anode 1, the bar at pad 2 (right). D6: anode 1, no bar. In SOT-23: D7
    // cathode 1 and anode 2, D8 anode 1 and cathode 3 (right).
    #[test]
    fn diode_polarity() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib11, "lib-11_diode_polarity"),
            ["LIB-11:part D2|part D3", "LIB-11:part D7"]
        );
    }
}
