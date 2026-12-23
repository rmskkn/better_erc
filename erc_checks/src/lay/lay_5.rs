//! `LAY-5` Stitching vias

use super::copper::{Pour, is_teardrop, pours, stack, via_on};
use super::lay_12::{holds, lists};
use super::{NM_PER_MM, distance};
use crate::meta::*;
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_model::layout::{Layout, Pt};
use erc_model::{NetId, Provenance};
use std::collections::BTreeMap;
use std::f64::consts::SQRT_2;

pub struct Lay5;

static META: CheckMeta = CheckMeta {
    id: "LAY-5",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Rails,
        Need::Layout,
        Need::Project("LAY-5.frequency"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "frequency",
            default: 1000.0,
            unit: "MHz",
            doc: "the highest frequency with real content on the board: 0.35 / rise time of its fastest edges",
            choices: &[],
        },
        Param {
            name: "per_wavelength",
            default: 6.0,
            unit: "",
            doc: "ground vias wanted in each wavelength",
            choices: &[],
        },
        Param {
            name: "epsilon",
            default: 4.3,
            unit: "",
            doc: "relative permittivity of the board, where the stackup of the board file gives none",
            choices: &[],
        },
    ],
};

/// The speed of light, nm per µs: divided by a frequency in MHz it is a wavelength in nm
const LIGHT_NM_PER_US: f64 = 299_792_458.0 * 1e3;

/// How many places are looked at along the via spacing, and at most along the longer side of a pour
const STEPS_PER_SPACING: f64 = 6.0;
const STEPS_MAX: f64 = 200.0;

/// Two ground layers of one net, one after the other in the stack
struct Pair<'p, 'l> {
    net: &'l str,
    layers: [&'l str; 2],
    pours: [Vec<&'p Pour<'l>>; 2],
}

/// The place in the overlap of two pours that is farthest from any ground via
struct Gap<'l> {
    layers: [&'l str; 2],
    at: Pt,
    /// To the nearest via, nm; `None` where no via joins the two layers
    reach: Option<f64>,
}

/// The ground nets with pours on two layers or more, a pair for each two layers that follow one another
fn pairs<'p, 'l>(
    cx: &Ctx,
    layout: &'l Layout,
    pours: &'p [Pour<'l>],
) -> Vec<(NetId, Pair<'p, 'l>)> {
    let layers = stack(layout);
    let mut nets: BTreeMap<&'l str, Vec<&'p Pour<'l>>> = BTreeMap::new();
    for pour in pours {
        let zone = pour.zone;
        if let Some(net) = zone.net_name.as_deref()
            && zone.filled
            && !is_teardrop(zone)
        {
            nets.entry(net).or_default().push(pour);
        }
    }
    let mut out = Vec::new();
    for (net, own) in nets {
        let Some(id) = cx.board().net_by_name(net) else {
            continue;
        };
        if !cx.power().is_ground(id) {
            continue;
        }
        let poured: Vec<(&'l str, Vec<&'p Pour<'l>>)> = layers
            .iter()
            .map(|layer| {
                let on = own.iter().copied().filter(|p| p.layer == *layer);
                (*layer, on.collect())
            })
            .filter(|(_, on): &(_, Vec<_>)| !on.is_empty())
            .collect();
        out.extend(poured.windows(2).map(|two| {
            let pair = Pair {
                net,
                layers: [two[0].0, two[1].0],
                pours: [two[0].1.clone(), two[1].1.clone()],
            };
            (id, pair)
        }));
    }
    out
}

/// The places where copper through the board joins the two layers of a pair: vias and plated holes of the net
fn stitches(layout: &Layout, pair: &Pair) -> Vec<Pt> {
    let of_net = |net: &Option<String>| net.as_deref() == Some(pair.net);
    let vias = layout
        .vias
        .iter()
        .filter(|v| of_net(&v.net_name) && pair.layers.iter().all(|l| via_on(v, l)))
        .map(|v| v.at);
    let holes = layout
        .pads
        .iter()
        .filter(|p| p.kind == "thru_hole" && of_net(&p.net_name))
        .map(|p| p.at);
    vias.chain(holes).collect()
}

/// Whether both layers have copper of the net at a place: a fill, or the outline of a zone that was never filled, with
/// no zone of another net and no rule area there
fn both_poured(layout: &Layout, pair: &Pair, at: Pt) -> bool {
    let taken = |layer: &str| {
        layout.zones.iter().any(|z| {
            z.net_name.as_deref() != Some(pair.net)
                && lists(&z.layers, layer)
                && holds(&z.outline, at)
        })
    };
    pair.pours.iter().all(|pours| {
        let mut here = pours.iter().filter(|p| p.area.holds(at));
        here.any(|p| p.filled || !taken(p.layer))
    })
}

/// The place in the overlap of a pair's pours farthest from its vias, on a grid of `spacing` / [`STEPS_PER_SPACING`]
fn widest_gap<'l>(layout: &Layout, pair: &Pair<'_, 'l>, spacing: f64) -> Option<Gap<'l>> {
    let around = |pours: &[&Pour]| {
        let boxes = pours.iter().map(|p| p.area.bbox());
        boxes.reduce(Rect::union)
    };
    let shared = around(&pair.pours[0])?.intersection(around(&pair.pours[1])?)?;
    let longer = shared.width().max(shared.height()) as f64;
    let step = (spacing / STEPS_PER_SPACING)
        .max(longer / STEPS_MAX)
        .max(1.0) as i64;
    let vias = stitches(layout, pair);
    let mut worst: Option<Gap> = None;
    // From the middle of the first step, off the outlines, which often run through round numbers
    let mut x = shared.min.x + step / 2;
    while x < shared.max.x {
        let mut y = shared.min.y + step / 2;
        while y < shared.max.y {
            let at = Pt::new(x, y);
            let reach = vias.iter().map(|v| distance(*v, at)).min_by(f64::total_cmp);
            let farther = worst.as_ref().is_none_or(|w| match (reach, w.reach) {
                (Some(new), Some(old)) => new > old,
                _ => false,
            });
            if farther && both_poured(layout, pair, at) {
                worst = Some(Gap {
                    layers: pair.layers,
                    at,
                    reach,
                });
            }
            y += step;
        }
        x += step;
    }
    worst
}

/// The permittivity the wavelength is taken with: the highest of the stackup's, else the setting, and its source
fn epsilon(cx: &Ctx, layout: &Layout) -> (f64, Provenance) {
    let stated = layout
        .stackup
        .iter()
        .filter(|l| matches!(l.kind.as_str(), "core" | "prepreg"))
        .filter_map(|l| l.epsilon_r)
        .filter(|e| *e >= 1.0)
        .max_by(f64::total_cmp);
    match stated {
        Some(e) => (
            e,
            Provenance::Board {
                file: layout.file.clone(),
            },
        ),
        None => (
            cx.param(&META, "epsilon").max(1.0),
            cx.param_source(&META, "epsilon"),
        ),
    }
}

impl Check for Lay5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each ground net with pours on two layers or more: a place where both of two pours that follow one another
    /// in the stack have copper, farther from every via and plated hole joining them than the middle of a square of
    /// vias `per_wavelength` to the wavelength would be. One finding for a net, at its widest gap. A zone that was
    /// never filled counts by its outline, less the zones of other nets and rule areas.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let megahertz = cx.param(&META, "frequency");
        let wanted = cx.param(&META, "per_wavelength");
        if megahertz <= 0.0 || wanted <= 0.0 {
            return Vec::new();
        }
        let (epsilon, epsilon_source) = epsilon(cx, layout);
        let spacing = LIGHT_NM_PER_US / megahertz / epsilon.sqrt() / wanted;
        // The middle of a square of four vias `spacing` apart
        let allowed = spacing / SQRT_2;
        let mut widest: BTreeMap<NetId, Gap> = BTreeMap::new();
        let pours = pours(layout);
        for (net, pair) in pairs(cx, layout, &pours) {
            let Some(gap) = widest_gap(layout, &pair, spacing) else {
                continue;
            };
            let reach = gap.reach.unwrap_or(f64::INFINITY);
            let known = widest.get(&net).map(|g| g.reach.unwrap_or(f64::INFINITY));
            if reach > allowed && known.is_none_or(|k| reach > k) {
                widest.insert(net, gap);
            }
        }
        let u = cx.units();
        let mm = |nm: f64| u.len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000);
        widest
            .into_iter()
            .map(|(net, gap)| {
                let name = &cx.board().net(net).name;
                let [upper, lower] = gap.layers;
                let place = u.xy(gap.at.x, gap.at.y);
                let what = match gap.reach {
                    Some(reach) => format!(
                        "the {name} pours on {upper} and {lower} have no via between them within {} of {place}",
                        mm(reach)
                    ),
                    None => format!("no via joins the {name} pours on {upper} and {lower}"),
                };
                cx.finding(&META)
                    .net(net)
                    .message(format!(
                        "{what}; at {megahertz} MHz they need one at least every {}",
                        mm(spacing)
                    ))
                    .fact(
                        "frequency",
                        format!("{megahertz} MHz"),
                        cx.param_source(&META, "frequency"),
                    )
                    .fact("permittivity", epsilon, epsilon_source.clone())
                    .fact(
                        "vias per wavelength",
                        wanted,
                        cx.param_source(&META, "per_wavelength"),
                    )
                    .fix(
                        "ground vias on a grid of this spacing over the pours, along the board edge and beside each \
                         via of a fast signal that changes layers",
                    )
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lay5));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    // 1 GHz: a via every 24 mm. /GND pours on both sides, 80 by 30 mm, with vias at the left end only. Right: the
    // pours of /AGND, with vias on a 20 mm grid; /VOUT, no ground, with no via at all.
    const SCHEMATIC: &str = "lay-5_ground_stitching";

    #[test]
    fn a_wide_gap() {
        let found = fingerprints(&super::Lay5, SCHEMATIC);
        assert_eq!(found, ["LAY-5:net /GND"], "{found:?}");
    }

    #[test]
    fn by_frequency() {
        for (value, nets) in [
            ("100", &[][..]),
            ("3000", &["LAY-5:net /AGND", "LAY-5:net /GND"][..]),
        ] {
            let mut opts = with_project(SCHEMATIC);
            opts.config.set_text("LAY-5.frequency", value).unwrap();
            let found = fingerprints_with(&super::Lay5, SCHEMATIC, &opts);
            assert_eq!(found, nets, "{value} MHz");
        }
    }

    #[test]
    fn not_run_without_a_frequency() {
        let report = report_with(&super::Lay5, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-5"));
    }
}
