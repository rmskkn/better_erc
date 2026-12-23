//! `RATE-29` Zero-ohm jumper or bridge carrying more than its current rating

use crate::component::{SAME_REL, candidates, case_code};
use crate::losses::{SeriesCurrent, assumed, series_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::LinkKind;
use erc_analysis::package::{CaseSize, Package};
use erc_analysis::value::format_si;
use erc_model::{PartId, Provenance, Unit};

pub struct Rate29;

static META: CheckMeta = CheckMeta {
    id: "RATE-29",
    category: "RATE",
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
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rated_0201",
            default: 0.5,
            unit: "A",
            doc: "what a 0 Ω chip of case 0201 or smaller is rated for when its part number does not say",
            choices: &[],
        },
        Param {
            name: "rated_0402",
            default: 1.0,
            unit: "A",
            doc: "what a 0 Ω chip of case 0402 or 0603 is rated for when its part number does not say",
            choices: &[],
        },
        Param {
            name: "rated_0805",
            default: 2.0,
            unit: "A",
            doc: "what a 0 Ω chip of case 0805 or larger is rated for when its part number does not say",
            choices: &[],
        },
    ],
};

/// The parts snapshot's key of a jumper's rated current
const RATED_CURRENT: &str = "rated_current";

/// What a jumper is rated for
struct Rated {
    amperes: f64,
    /// `RC0402JR-070RL rated current`, `usual rating of a 0402 chip`
    name: String,
    source: Provenance,
    /// Read from the case, not from the part's own data
    by_case: Option<&'static str>,
}

impl Check for Rate29 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted 0 Ω resistor in series with a supply whose current the project states: the current against the
    /// lowest rating of its MPNs, else the usual one of its case
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.feeds()
            .links
            .iter()
            .filter(|l| l.kind == LinkKind::Resistor && l.ohms == Some(0.0))
            .filter_map(|l| judge(cx, l.part))
            .collect()
    }
}

/// The part's case: its MPNs' in the parts snapshot, else its footprint's
fn case_of(cx: &Ctx, part: PartId) -> Option<CaseSize> {
    let stated = candidates(cx, part)
        .iter()
        .find_map(|c| CaseSize::parse(&case_code(c.text("case_eia")?)));
    stated.or_else(|| CaseSize::parse(Package::of(cx.board(), part)?.size?))
}

fn rated(cx: &Ctx, part: PartId) -> Option<Rated> {
    let mpns = candidates(cx, part);
    let lowest = mpns
        .iter()
        .filter_map(|c| Some((c.number(RATED_CURRENT)?, c)))
        .filter(|(amperes, _)| *amperes > 0.0)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((amperes, mpn)) = lowest {
        return Some(Rated {
            amperes,
            name: format!("{} rated current", mpn.mpn),
            source: mpn.source(RATED_CURRENT),
            by_case: None,
        });
    }
    let size = case_of(cx, part)?;
    let param = if size <= CaseSize::parse("0201")? {
        "rated_0201"
    } else if size <= CaseSize::parse("0603")? {
        "rated_0402"
    } else {
        "rated_0805"
    };
    let case = size.code();
    Some(Rated {
        amperes: cx.param(&META, param),
        name: format!("usual rating of a {case} jumper"),
        source: assumed(cx, &META, param),
        by_case: Some(case),
    })
}

fn judge(cx: &Ctx, part: PartId) -> Option<Finding> {
    let SeriesCurrent { stated, from, to } = series_current(cx, part)?;
    let rated = rated(cx, part)?;
    if stated.amperes <= rated.amperes * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let limit = format_si(rated.amperes, Unit::Ampere);
    let limit = match rated.by_case {
        Some(case) => format!("a 0 Ω chip of case {case} is usually rated for {limit}"),
        None => format!("it is rated for {limit}"),
    };
    let finding = cx
        .finding(&META)
        .part(part)
        .nets([from, to])
        .message(format!(
            "0 Ω resistor {} between {} and {} carries the {}, and {limit}",
            b.part(part).designator,
            b.net(from).name,
            b.net(to).name,
            stated.describe(cx),
        ));
    Some(
        stated
            .state(cx, finding)
            .fact(
                rated.name.as_str(),
                format_si(rated.amperes, Unit::Ampere),
                rated.source,
            )
            .input(rated.name.as_str(), rated.amperes)
            .fix("a larger case, a jumper with a higher rated current, or a copper bridge or solder jumper")
            .build(),
    )
}

inventory::submit!(Registered(&Rate29));

#[cfg(test)]
mod tests {
    use super::Rate29;
    use crate::testing::{fingerprints_with, with_lock, with_project};

    #[test]
    fn jumpers_on_high_currents() {
        // R1 is an 0402 without part data at 2 A; R2 an 0805 at 2.5 A, its MPN rated for 2 A. Right or not judged:
        // R3 (0805 without part data at 2 A), R4 (0603 at 800 mA), R5 (no stated current), R6 (0402 at 2 A, its MPN
        // rated for 3 A), R7 and R8 (two side by side at 2 A)
        let name = "rate-29_zero_ohm_current";
        let mut opts = with_lock(name);
        opts.config = with_project(name).config;
        let found = fingerprints_with(&Rate29, name, &opts);
        assert_eq!(
            found,
            [
                "RATE-29:net +5V|net +5V_A|part R1",
                "RATE-29:net +5V|net +5V_B|part R2",
            ],
            "{found:?}"
        );
    }
}
