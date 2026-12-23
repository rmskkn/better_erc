//! `LAY-17` Decoupling capacitor far from the pin it serves

use super::NM_PER_MM;
use super::copper::pads_gap;
use crate::dec::dec_7::{Decoupled, decoupled};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, Layout, Pad};
use erc_model::{NetId, PartId, PinId, Provenance, natural_cmp};

pub struct Lay17;

static META: CheckMeta = CheckMeta {
    id: "LAY-17",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::Layout,
    ],
    overlaps: &[],
    params: &[Param {
        name: "distance",
        default: 6.0,
        unit: "mm",
        doc: "the farthest the nearest capacitor may be from a supply pin, from pad edge to pad edge",
        choices: &[],
    }],
};

/// A supply pin and the capacitor nearest to it
struct Far {
    pin: PinId,
    cap: PartId,
    /// nm
    gap: f64,
}

/// The pads of a part's footprint that carry the pin's number
fn pads_of<'l>(
    cx: &Ctx,
    layout: &'l Layout,
    footprint: &'l Footprint,
    pin: PinId,
) -> impl Iterator<Item = &'l Pad> {
    let number = cx.board().pin(pin).number.clone();
    footprint
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(move |p| p.number == number)
}

fn placed(layout: &Layout, part: PartId) -> Option<&Footprint> {
    layout.footprints.iter().find(|f| f.part == Some(part))
}

/// The pads of the capacitors on the net, each with its capacitor
fn cap_pads<'l>(
    cx: &Ctx,
    layout: &'l Layout,
    net: NetId,
    caps: &[PartId],
) -> Vec<(PartId, &'l Pad)> {
    let b = cx.board();
    let mut out = Vec::new();
    for cap in caps {
        let Some(f) = placed(layout, *cap) else {
            continue;
        };
        for pin in b
            .part(*cap)
            .pins
            .iter()
            .filter(|p| b.pin(**p).net == Some(net))
        {
            out.extend(pads_of(cx, layout, f, *pin).map(|pad| (*cap, pad)));
        }
    }
    out
}

/// The supply pins of a part farther than `max` nm from every capacitor that can serve them, the farthest first
fn far_pins(cx: &Ctx, layout: &Layout, net: NetId, load: &Decoupled, max: f64) -> Vec<Far> {
    let Some(f) = placed(layout, load.part) else {
        return Vec::new();
    };
    let caps = cap_pads(cx, layout, net, &load.caps);
    let mut out: Vec<Far> = load
        .pins
        .iter()
        .filter_map(|pin| {
            pads_of(cx, layout, f, *pin)
                .flat_map(|pad| caps.iter().map(move |(cap, c)| (*cap, pads_gap(pad, c))))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(cap, gap)| Far {
                    pin: *pin,
                    cap,
                    gap,
                })
        })
        .filter(|far| far.gap > max)
        .collect();
    let b = cx.board();
    out.sort_by(|a, c| {
        c.gap
            .total_cmp(&a.gap)
            .then_with(|| natural_cmp(&b.pin(a.pin).number, &b.pin(c.pin).number))
    });
    out
}

fn finding(cx: &Ctx, layout: &Layout, net: NetId, part: PartId, far: &[Far], max: f64) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let said: Vec<String> = far
        .iter()
        .map(|f| {
            format!(
                "{} is {} from {}",
                b.pin_name(f.pin),
                u.len(f.gap.round() as i64),
                b.part(f.cap).designator
            )
        })
        .collect();
    let nearest = if far.len() == 1 {
        "the nearest capacitor"
    } else {
        "the nearest capacitor of each"
    };
    cx.finding(&META)
        .part(part)
        .net(net)
        .related_pins(far.iter().map(|f| f.pin))
        .related_parts(far.iter().map(|f| f.cap))
        .message(format!(
            "no decoupling capacitor on {} close to {}: {}, {nearest}",
            b.net(net).name,
            b.part(part).designator,
            and_list(&said),
        ))
        .fact(
            "distance",
            format!("at most {}", u.len(max.round() as i64)),
            cx.param_source(&META, "distance"),
        )
        .fact(
            "positions",
            "pad edge to pad edge",
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fix(
            "move a small capacitor of the rail next to the pin, on the same side of the board, with a short via to \
             ground",
        )
        .build()
}

impl Check for Lay17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On the rails with enough capacitors for every part ([`decoupled`]; the others are DEC-7's), each supply pin
    /// whose nearest capacitor is farther than `distance`. Connectors are left out: the load is on the other board.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let max = cx.param(&META, "distance") * NM_PER_MM;
        let mut out = Vec::new();
        for net in cx.power().rails.keys() {
            for load in decoupled(cx, *net) {
                if cx.classes().get(load.part).is_connector() {
                    continue;
                }
                let far = far_pins(cx, layout, *net, &load, max);
                if !far.is_empty() {
                    out.push(finding(cx, layout, *net, load.part, &far, max));
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay17));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    const SCHEMATIC: &str = "lay-17_far_capacitor";

    // U1: C1 at pin 1, C2 20 mm away from pin 5. U2: C3 at its pin (right). U3: C4 at its pin on the bottom side
    // (right). U4 and U5 on /+5V with one capacitor for both, far away: DEC-7's.
    #[test]
    fn capacitor_away_from_its_pin() {
        let found = fingerprints(&super::Lay17, SCHEMATIC);
        assert_eq!(found, ["LAY-17:net /+3V3|part U1"], "{found:?}");
    }

    #[test]
    fn quiet_with_a_longer_distance() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("LAY-17.distance", 30.0).unwrap();
        let found = fingerprints_with(&super::Lay17, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
