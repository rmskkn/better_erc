//! `CLK-8` Crystal load capacitors vs the crystal's CL

use super::clk_parts::{Crystal, crystals, load};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::supply::caps_to_ground;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};

pub struct Clk8;

static META: CheckMeta = CheckMeta {
    id: "CLK-8",
    category: "CLK",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[
        Param {
            name: "stray_capacitance",
            default: 3e-12,
            unit: "F",
            doc: "the stray capacitance across the crystal, board and oscillator pins together",
            choices: &[],
        },
        Param {
            name: "load_tolerance",
            default: 0.25,
            unit: "",
            doc: "how far the load may be from the crystal's CL, as a fraction of CL",
            choices: &[],
        },
        Param {
            name: "load_difference",
            default: 2e-12,
            unit: "F",
            doc: "a difference from CL up to this is within what the stray capacitance leaves open",
            choices: &[],
        },
    ],
};

impl Check for Clk8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A crystal that states its load capacitance, with fitted capacitors to ground on both of its nets, whose
    /// load (the two sides in series, plus the stray capacitance) is off by more than both tolerances. A crystal
    /// without a capacitor on either side may use ones inside the oscillator and is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        crystals(cx).iter().filter_map(|c| judge(cx, c)).collect()
    }
}

fn judge(cx: &Ctx, crystal: &Crystal) -> Option<Finding> {
    let wanted = load(cx, crystal.part)?;
    let (one, one_farads) = side(cx, crystal.nets[0])?;
    let (other, other_farads) = side(cx, crystal.nets[1])?;
    let stray = cx.param(&META, "stray_capacitance");
    let made = one_farads * other_farads / (one_farads + other_farads) + stray;
    let off = made - wanted.value;
    let allowed =
        (cx.param(&META, "load_tolerance") * wanted.value).max(cx.param(&META, "load_difference"));
    if off.abs() <= allowed {
        return None;
    }
    let farads = |v: f64| format_si(v, Unit::Farad);
    let name = &cx.board().part(crystal.part).designator;
    let caps: Vec<PartId> = one.into_iter().chain(other).collect();
    let effect = if off > 0.0 {
        "it runs slow, and a much too large load keeps it from starting"
    } else {
        "it runs fast"
    };
    let stray_source = match cx.param_source(&META, "stray_capacitance") {
        Provenance::Derived { .. } => Provenance::Assumed {
            rule: "usual stray capacitance, CLK-8 default".into(),
        },
        stated => stated,
    };
    let mut finding = cx
        .finding(&META)
        .part(crystal.part)
        .parts(caps.iter().copied())
        .related_nets(crystal.nets)
        .message(format!(
            "crystal {name} is made for a load of {}, but {} and {} of stray capacitance give it {}: {effect}",
            farads(wanted.value),
            designators(cx, caps.iter().copied()),
            farads(stray),
            farads(made)
        ))
        .fact(format!("{name} CL"), farads(wanted.value), wanted.source)
        .fact("stray capacitance", farads(stray), stray_source)
        .input("CL", wanted.value)
        .input("stray", stray)
        .input("load", made);
    for cap in caps {
        let value = cx.values().get(cap);
        if let Some(source) = &value.source {
            let cap = &cx.board().part(cap).designator;
            finding = finding.fact(cap.as_str(), &value.text, source.clone());
        }
    }
    let each = 2.0 * (wanted.value - stray);
    let fix = if each > 0.0 {
        format!(
            "about {} on each side, 2 × (CL - stray); measure the frequency on the board",
            farads(each)
        )
    } else {
        "a crystal made for a larger load".to_owned()
    };
    Some(finding.fix(fix).build())
}

/// The capacitors from a crystal's net to ground and their sum, farads; `None` without one or when a value does
/// not read
fn side(cx: &Ctx, net: NetId) -> Option<(Vec<PartId>, f64)> {
    let caps = caps_to_ground(cx.view(), cx.classes(), cx.power(), net);
    let farads: f64 = caps
        .iter()
        .map(|c| cx.values().get(*c).value)
        .sum::<Option<f64>>()?;
    (farads > 0.0).then_some((caps, farads))
}

inventory::submit!(Registered(&Clk8));

#[cfg(test)]
mod tests {
    #[test]
    fn load_capacitors() {
        // Y1: 22 pF on an 8 pF crystal; Y3: 6.8 pF on an 18 pF one. Right or not judged: Y2 and Y5 (close to CL),
        // Y4 (no CL stated)
        let found = crate::testing::fingerprints(&super::Clk8, "clk-8_crystal_load");
        assert_eq!(
            found,
            [
                "CLK-8:part C1|part C2|part Y1",
                "CLK-8:part C5|part C6|part Y3"
            ],
            "{found:?}"
        );
    }
}
