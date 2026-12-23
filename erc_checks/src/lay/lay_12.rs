//! `LAY-12` Big THT pads or connector pins into a plane without thermal relief

use super::NM_PER_MM;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, Layout, Pad, Pt, Zone};
use erc_model::{PartClass, PartId, PinId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay12;

static META: CheckMeta = CheckMeta {
    id: "LAY-12",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "drill",
            default: 0.8,
            unit: "mm",
            doc: "hole width from which a through-hole pad counts as big; below it are thin leads, shell tabs and \
                  thermal vias",
            choices: &[],
        },
        Param {
            name: "plane",
            default: 200.0,
            unit: "mm²",
            doc: "zone outline area from which a zone counts as a plane that draws the heat away",
            choices: &[],
        },
    ],
};

/// KiCad's zone connection setting for a solid one, on a pad or a footprint
const SOLID: i32 = 2;

/// How KiCad names the zones it makes for teardrops
pub(super) const TEARDROP: &str = "$teardrop";

/// The area of a zone's outline, mm²
fn area(outline: &[Pt]) -> f64 {
    let next = outline.iter().cycle().skip(1);
    let twice: f64 = outline
        .iter()
        .zip(next)
        .map(|(a, b)| a.x as f64 * b.y as f64 - b.x as f64 * a.y as f64)
        .sum();
    twice.abs() / 2.0 / NM_PER_MM.powi(2)
}

/// Whether `at` is inside the outline (an even-odd count of the edges to its right)
pub(super) fn holds(outline: &[Pt], at: Pt) -> bool {
    let next = outline.iter().cycle().skip(1);
    let crossed = outline.iter().zip(next).filter(|(a, b)| {
        (a.y > at.y) != (b.y > at.y) && {
            let along = (at.y - a.y) as f64 / (b.y - a.y) as f64;
            (at.x as f64) < a.x as f64 + along * (b.x - a.x) as f64
        }
    });
    crossed.count() % 2 == 1
}

/// Whether a layer list names the copper layer, itself or by a wildcard
pub(super) fn lists(layers: &[String], layer: &str) -> bool {
    layers
        .iter()
        .any(|l| l == layer || l == "*.Cu" || (l == "F&B.Cu" && matches!(layer, "F.Cu" | "B.Cu")))
}

/// The zone that fills around the pad on a layer: the one of the highest priority over the pad's centre. `None`
/// where a rule area keeps copper out. Teardrops lie over the zone they belong to and do not count.
fn zone_at<'l>(layout: &'l Layout, pad: &Pad, layer: &str) -> Option<&'l Zone> {
    let over: Vec<&Zone> = layout
        .zones
        .iter()
        .filter(|z| {
            lists(&z.layers, layer)
                && !z.name.as_deref().is_some_and(|n| n.starts_with(TEARDROP))
                && holds(&z.outline, pad.at)
        })
        .collect();
    let no_copper = |z: &&Zone| {
        z.keepout
            .iter()
            .any(|(what, rule)| what == "copperpour" && rule == "not_allowed")
    };
    if over.iter().any(no_copper) {
        return None;
    }
    over.into_iter()
        .filter(|z| z.keepout.is_empty())
        .max_by_key(|z| (z.priority, z.net_name == pad.net_name))
}

/// Whether the pad joins the zone without spokes: the pad's own setting, else its footprint's, else the zone's
fn solid(f: &Footprint, pad: &Pad, zone: &Zone) -> bool {
    match pad.zone_connect.or(f.settings.zone_connect) {
        Some(setting) => setting == SOLID,
        None => zone.connect_pads == "solid",
    }
}

/// Where the solid connection is set
fn set_by(f: &Footprint, pad: &Pad) -> &'static str {
    if pad.zone_connect.is_some() {
        "the pad"
    } else if f.settings.zone_connect.is_some() {
        "the footprint"
    } else {
        "the zone"
    }
}

/// A plated hole for a lead of at least `drill` mm that is soldered: no press-fit pin, no castellated edge
fn takes_lead(pad: &Pad, drill: f64) -> bool {
    pad.kind == "thru_hole"
        && pad
            .drill
            .is_some_and(|d| d.x.min(d.y) as f64 >= drill * NM_PER_MM)
        && !matches!(
            pad.property.as_deref(),
            Some("pad_prop_pressfit" | "pad_prop_castellated")
        )
}

/// The solid pads of one part on one net
#[derive(Default)]
struct Solid {
    numbers: BTreeSet<String>,
    layers: BTreeSet<String>,
    set_by: BTreeSet<&'static str>,
}

/// The pads of `f` that join planes solidly, by net
fn solid_pads(
    layout: &Layout,
    f: &Footprint,
    copper: &BTreeSet<&str>,
    drill: f64,
    plane: f64,
) -> BTreeMap<String, Solid> {
    let mut out: BTreeMap<String, Solid> = BTreeMap::new();
    for pad in f.pads.iter().map(|id| layout.pad(*id)) {
        let Some(net) = pad.net_name.as_ref().filter(|_| takes_lead(pad, drill)) else {
            continue;
        };
        for layer in copper.iter().filter(|l| lists(&pad.layers, l)) {
            let joined = zone_at(layout, pad, layer).is_some_and(|z| {
                z.net_name.as_ref() == Some(net) && solid(f, pad, z) && area(&z.outline) >= plane
            });
            if joined {
                let s = out.entry(net.clone()).or_default();
                s.numbers.insert(pad.number.clone());
                s.layers.insert((*layer).to_owned());
                s.set_by.insert(set_by(f, pad));
            }
        }
    }
    out
}

/// The board's copper layers: those of its layer table and its zones, the outer ones always
pub(super) fn copper_layers(layout: &Layout) -> BTreeSet<&str> {
    layout
        .zones
        .iter()
        .flat_map(|z| &z.layers)
        .chain(layout.layers.iter().map(|l| &l.name))
        .map(String::as_str)
        .filter(|l| l.ends_with(".Cu") && !l.contains(['*', '&']))
        .chain(["F.Cu", "B.Cu"])
        .collect()
}

fn finding(cx: &Ctx, layout: &Layout, part: PartId, nets: &BTreeMap<String, Solid>) -> Finding {
    let b = cx.board();
    let mut said = Vec::new();
    let mut set_by = BTreeSet::new();
    let mut pins: Vec<PinId> = Vec::new();
    for (net, s) in nets {
        let mut numbers: Vec<&str> = s.numbers.iter().map(String::as_str).collect();
        numbers.sort_by(|a, b| natural_cmp(a, b));
        let named: Vec<&str> = numbers.iter().copied().filter(|n| !n.is_empty()).collect();
        let pads = match named.as_slice() {
            [] => "an unnumbered pad".to_owned(),
            [one] => format!("pad {one}"),
            many => format!("pads {}", and_list(many)),
        };
        let layers = match s.layers.len() {
            1 => "1 layer".to_owned(),
            n => format!("{n} layers"),
        };
        said.push(format!("{pads} into {net} on {layers}"));
        pins.extend(numbers.iter().flat_map(|n| b.pins_by_number(part, n)));
        set_by.extend(s.set_by.iter().copied());
    }
    let set_by: Vec<&str> = set_by.into_iter().collect();
    cx.finding(&META)
        .part(part)
        .related_pins(pins)
        .related_nets(nets.keys().filter_map(|n| b.net_by_name(n)))
        .message(format!(
            "{} joins planes without thermal relief: {}",
            b.part(part).designator,
            said.join("; ")
        ))
        .fact(
            "solid connection",
            format!("set by {}", and_list(&set_by)),
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact(
            "plane",
            format!("from {} mm²", cx.param(&META, "plane")),
            cx.param_source(&META, "plane"),
        )
        .fix(
            "thermal relief on through-hole pads: the zone's pad connection `Reliefs for PTH`, or the \
             pad's own setting; keep a solid joint only where the current needs it",
        )
        .build()
}

impl Check for Lay12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted part with a plated hole of at least `drill` on a net whose zone of at least `plane` joins the
    /// pad solidly, by the setting of the pad, its footprint or the zone. Mounting holes and test points take no
    /// lead and are left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let (drill, plane) = (cx.param(&META, "drill"), cx.param(&META, "plane"));
        let copper = copper_layers(layout);
        layout
            .footprints
            .iter()
            .filter_map(|f| Some((f.part?, f)))
            .filter(|(p, _)| {
                let class = cx.classes().get(*p);
                b.is_component(*p)
                    && cx.fitted(*p)
                    && !class.is_mechanical()
                    && class != PartClass::TestPoint
            })
            .filter_map(|(part, f)| {
                let nets = solid_pads(layout, f, &copper, drill, plane);
                (!nets.is_empty()).then(|| finding(cx, layout, part, &nets))
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lay12));

#[cfg(test)]
mod tests {
    use super::{area, holds};
    use erc_model::pt_mm;

    // J1: pin 2 in the solid /GND plane. J3: pin 1 in the thermal /VMAIN plane, solid by the footprint. Right: J1
    // pin 1 (thermal by the zone); J2 (thermal by the pad); J4 (a small solid zone); J5 (a zone of another net on
    // top of the plane); C1 (thin leads); H1 (a mounting hole).
    #[test]
    fn solid_pads_in_planes() {
        let found = crate::testing::fingerprints(&super::Lay12, "lay-12_solid_pads");
        assert_eq!(found, ["LAY-12:part J1", "LAY-12:part J3"], "{found:?}");
    }

    #[test]
    fn outlines() {
        let l = [
            pt_mm(0.0, 0.0),
            pt_mm(20.0, 0.0),
            pt_mm(20.0, 10.0),
            pt_mm(10.0, 10.0),
            pt_mm(10.0, 20.0),
            pt_mm(0.0, 20.0),
        ];
        assert!((area(&l) - 300.0).abs() < 1e-6);
        assert!(holds(&l, pt_mm(5.0, 15.0)) && holds(&l, pt_mm(15.0, 5.0)));
        assert!(!holds(&l, pt_mm(15.0, 15.0)));
    }
}
