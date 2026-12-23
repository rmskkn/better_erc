//! `PIN-7` Fuse rating vs the expected current

use crate::component::{self, SAME_REL, candidates};
use crate::losses::{SeriesCurrent, about, series_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::class::FuseKind;
use erc_model::{PartClass, PartId, Provenance, Unit};

pub struct Pin7;

static META: CheckMeta = CheckMeta {
    id: "PIN-7",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Hard,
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
    params: &[Param {
        name: "max_load",
        default: 0.75,
        unit: "",
        doc: "the most of its rated current a one-time fuse may carry in normal operation at 25 °C, as a fraction",
        choices: &[],
    }],
};

/// The parts snapshot's key of a rated current
const RATED_CURRENT: &str = "rated_current";

/// What a fuse is rated for
pub(super) struct Rated {
    pub amperes: f64,
    /// `F1 value`, `0451001 rated current`
    pub name: String,
    pub source: Provenance,
}

impl Check for Pin7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted one-time fuse in series with a supply whose current the project states: the current against the
    /// share of the rated current that the fuse carries for good
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let one_time = PartClass::Fuse {
            kind: Some(FuseKind::Fuse),
        };
        component::fitted_sorted(cx)
            .into_iter()
            .filter(|p| cx.classes().get(*p) == one_time)
            .filter_map(|p| judge(cx, p))
            .collect()
    }
}

/// The lowest rated current of the fuse's MPNs in the parts snapshot, else the one its value states
pub(super) fn rated(cx: &Ctx, part: PartId) -> Option<Rated> {
    let mpns = candidates(cx, part);
    let lowest = mpns
        .iter()
        .filter_map(|c| Some((c.number(RATED_CURRENT)?, c)))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((amperes, mpn)) = lowest {
        return Some(Rated {
            amperes,
            name: format!("{} rated current", mpn.mpn),
            source: mpn.source(RATED_CURRENT),
        });
    }
    let value = cx.values().get(part);
    let amperes = value.value.filter(|_| value.unit == Some(Unit::Ampere))?;
    Some(Rated {
        amperes,
        name: format!("{} value", cx.board().part(part).designator),
        source: value.source.clone()?,
    })
}

fn judge(cx: &Ctx, part: PartId) -> Option<Finding> {
    let SeriesCurrent { stated, from, to } = series_current(cx, part)?;
    let rated = rated(cx, part).filter(|r| r.amperes > 0.0)?;
    let share = cx.param(&META, "max_load");
    let carries = rated.amperes * share;
    if stated.amperes <= carries * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let limit = about(rated.amperes, Unit::Ampere);
    let finding = cx.finding(&META).part(part).nets([from, to]).message(format!(
        "Fuse {} between {} and {} is rated {limit} and carries the {}: a fuse carries {} of its rating for good, {} here",
        b.part(part).designator,
        b.net(from).name,
        b.net(to).name,
        stated.describe(cx),
        percent(share),
        about(carries, Unit::Ampere),
    ));
    Some(
        stated
            .state(cx, finding)
            .fact(rated.name.as_str(), &limit, rated.source)
            .fact("max_load", share, cx.param_source(&META, "max_load"))
            .input(rated.name.as_str(), rated.amperes)
            .input("max_load", share)
            .fix(format!(
                "a fuse rated for at least {}, and more in a hot enclosure, that still opens at the lowest fault current",
                about(stated.amperes / share, Unit::Ampere)
            ))
            .build(),
    )
}

fn percent(share: f64) -> String {
    format!("{} %", (share * 1000.0).round() / 10.0)
}

inventory::submit!(Registered(&Pin7));

#[cfg(test)]
mod tests {
    use super::Pin7;
    use crate::testing::{fingerprints_with, with_lock, with_project};

    #[test]
    fn loads_on_one_time_fuses() {
        // F1 is a 1 A fuse with 800 mA through it, F2 a 5 A one by its value and 1 A by its MPN with 900 mA. Right or
        // not judged: F3 (2 A at 1 A), F4 (resettable), F5 (no stated current), F6 (no rating)
        let name = "pin-7_fuse_load";
        let mut opts = with_lock(name);
        opts.config = with_project(name).config;
        let found = fingerprints_with(&Pin7, name, &opts);
        assert_eq!(
            found,
            [
                "PIN-7:net +5V|net +5V_A|part F1",
                "PIN-7:net +5V|net +5V_B|part F2",
            ],
            "{found:?}"
        );
        let found = fingerprints_with(&Pin7, name, &with_lock(name));
        assert!(found.is_empty(), "no stated current: {found:?}");
    }
}
