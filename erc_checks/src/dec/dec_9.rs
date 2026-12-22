//! `DEC-9` Ferrite bead in series with a high-current rail

use crate::component::{Candidate, SAME_REL, candidates};
use crate::losses::{SeriesCurrent, about, series_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{PartClass, PartId, Unit};

pub struct Dec9;

static META: CheckMeta = CheckMeta {
    id: "DEC-9",
    category: "DEC",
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
        Need::PartsLock,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "max_share",
            default: 0.5,
            unit: "",
            doc: "the most of its rated current a bead may carry, as a fraction, before its impedance falls too far",
            choices: &[],
        },
        Param {
            name: "max_drop",
            default: 0.03,
            unit: "",
            doc: "the most of the rail's voltage a bead's DC resistance may drop, as a fraction",
            choices: &[],
        },
    ],
};

/// The parts snapshot's keys of a bead's rated current and DC resistance
const RATED_CURRENT: &str = "rated_current";
const DC_RESISTANCE: &str = "dcr";
/// The derating key of the rated current
const DERATING: &str = "ferrite_bead_i";

impl Check for Dec9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each ferrite bead with a stated current through it: the current against the lowest rating of its MPNs, and the
    /// voltage it loses in the highest DC resistance of them against the rail
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let beads = cx
            .feeds()
            .links
            .iter()
            .map(|l| l.part)
            .filter(|p| cx.classes().get(*p) == PartClass::FerriteBead);
        beads.filter_map(|p| overloaded(cx, p)).collect()
    }
}

/// The largest share of its rated current a bead may carry, and the setting that says so
fn largest_share(cx: &Ctx) -> (f64, &'static str) {
    let factor = cx
        .derating()
        .get(DERATING)
        .expect("ferrite_bead_i is a derating key");
    let (share, by_factor) = (cx.param(&META, "max_share"), 1.0 / factor);
    if by_factor < share {
        (by_factor, "derating.ferrite_bead_i")
    } else {
        (share, "DEC-9.max_share")
    }
}

fn overloaded(cx: &Ctx, part: PartId) -> Option<Finding> {
    let mpns = candidates(cx, part);
    let facts = |key: &str| -> Vec<(f64, &Candidate)> {
        mpns.iter()
            .filter_map(|c| Some((c.number(key)?, c)))
            .filter(|(value, _)| *value > 0.0)
            .collect()
    };
    let rated = facts(RATED_CURRENT)
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let resistance = facts(DC_RESISTANCE)
        .into_iter()
        .max_by(|a, b| a.0.total_cmp(&b.0));
    if rated.is_none() && resistance.is_none() {
        return None;
    }
    let SeriesCurrent { stated, from, to } = series_current(cx, part)?;
    let (share, setting) = largest_share(cx);
    let too_much = rated.filter(|(amps, _)| stated.amperes > amps * share * (1.0 + SAME_REL));
    let tree = cx.power_tree();
    let max_drop = cx.param(&META, "max_drop");
    let rail = [to, from].into_iter().find_map(|n| tree.voltage(n));
    let drops = resistance.zip(rail).filter(|((ohms, _), rail)| {
        stated.amperes * ohms > max_drop * rail.value.0.nominal.abs() * (1.0 + SAME_REL)
    });
    if too_much.is_none() && drops.is_none() {
        return None;
    }

    let b = cx.board();
    let who = &b.part(part).designator;
    let mut faults = Vec::new();
    let mut f = cx.finding(&META).part(part).nets([from, to]);
    if let Some((amps, mpn)) = too_much {
        let limit = format_si(amps, Unit::Ampere);
        faults.push(format!(
            "that is {:.0} % of the {limit} {} is rated for, and a bead loses most of its impedance as it nears its rating",
            100.0 * stated.amperes / amps,
            mpn.mpn
        ));
        let source = if setting.starts_with("derating") {
            cx.derating().source(DERATING)
        } else {
            cx.param_source(&META, "max_share")
        };
        f = f
            .fact(
                format!("{} rated current", mpn.mpn),
                limit,
                mpn.source(RATED_CURRENT),
            )
            .fact(setting, format!("{:.0} % of it", 100.0 * share), source)
            .input(format!("{} rated current", mpn.mpn), amps)
            .input("share", share);
    }
    if let Some(((ohms, mpn), rail)) = drops {
        let nominal = rail.value.0.nominal;
        faults.push(format!(
            "its DC resistance of {} takes {} off {}",
            format_si(ohms, Unit::Ohm),
            about(stated.amperes * ohms, Unit::Volt),
            format_si(nominal, Unit::Volt)
        ));
        f = f
            .fact(
                format!("{} DC resistance", mpn.mpn),
                format_si(ohms, Unit::Ohm),
                mpn.source(DC_RESISTANCE),
            )
            .fact(
                "rail voltage",
                format_si(nominal, Unit::Volt),
                rail.source.clone(),
            )
            .input(format!("{} DC resistance", mpn.mpn), ohms)
            .input("rail", nominal)
            .input("max_drop", max_drop);
    }
    let message = format!(
        "{who} between {} and {} carries the {}: {}",
        b.net(from).name,
        b.net(to).name,
        stated.describe(cx),
        faults.join("; ")
    );
    Some(
        stated
            .state(cx, f.message(message))
            .fix("a bead rated for several times the current, a power inductor with a capacitor behind it, or no filter on this rail")
            .build(),
    )
}

inventory::submit!(Registered(&Dec9));

#[cfg(test)]
mod tests {
    use super::Dec9;
    use crate::testing::{fingerprints_with, with_lock, with_project};

    #[test]
    fn beads_on_high_currents() {
        // FB1 carries 1 A of the 1.3 A it is rated for; FB2 drops 0.3 V at 1 A, within half its rating. Right or not
        // judged: FB3 (200 mA), FB4 (3 A bead at 1 A), FB5 (no stated current), FB6 (a second bead beside it), FB8 (its
        // rail has a regulator of its own)
        let name = "dec-9_bead_current";
        let mut opts = with_lock(name);
        opts.config = with_project(name).config;
        let found = fingerprints_with(&Dec9, name, &opts);
        assert_eq!(
            found,
            [
                "DEC-9:net +3V3|net +3V3_A|part FB1",
                "DEC-9:net +3V3|net +3V3_B|part FB2",
            ],
            "{found:?}"
        );
    }
}
