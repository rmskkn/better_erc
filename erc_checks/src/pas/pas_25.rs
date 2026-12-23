//! `PAS-25` Current-sense shunt whose technology limits the accuracy

use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::passive_tech::{Passive, Stated};
use erc_analysis::value::format_si;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{PartClass, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas25;

static META: CheckMeta = CheckMeta {
    id: "PAS-25",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
    ],
    overlaps: &[],
    params: &[Param {
        name: "two_terminal_min",
        default: 10e-3,
        unit: "Ω",
        doc: "a shunt below this value needs four terminals",
        choices: &[],
    }],
};

impl Check for Pas25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each current-sense resistor across which an amplifier, a monitor or an ADC measures: a thick film part, whichever
    /// order code is mounted, and a part of two terminals below `two_terminal_min`. The second alone is a suggestion,
    /// as a good layout makes up for most of it. A shunt that only a converter reads sets its current limit, which
    /// asks for no such accuracy.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut shunts: BTreeMap<PartId, BTreeSet<PinId>> = BTreeMap::new();
        for (part, fact) in cx.passive_roles().with_role(PassiveRole::Shunt) {
            let measuring = fact.value.serves.iter().filter(|p| measures(cx, **p));
            shunts.entry(part).or_default().extend(measuring);
        }
        shunts
            .into_iter()
            .filter(|(_, pins)| !pins.is_empty())
            .filter_map(|(part, pins)| judge(cx, part, &pins))
            .collect()
    }
}

/// Whether a pin's part gives a reading of the current, and does not just limit it
fn measures(cx: &Ctx, pin: PinId) -> bool {
    let class = cx.classes().get(cx.board().pin(pin).part);
    class.is_ic() && !class.is_regulator() && class != PartClass::LoadSwitch
}

/// The first order code that is a thick film part
fn thick_film(passive: &Passive) -> Option<&Stated> {
    passive
        .each(PassiveParam::Technology)
        .into_iter()
        .flatten()
        .find(|s| s.technology() == Some(Technology::ThickFilm))
}

fn judge(cx: &Ctx, part: PartId, pins: &BTreeSet<PinId>) -> Option<Finding> {
    let b = cx.board();
    let ohms = cx.values().get(part).value?;
    let passive = cx.passive_tech().get(part);
    let film = passive.and_then(thick_film);
    let min = cx.param(&META, "two_terminal_min");
    let terminals = passive
        .and_then(|p| p.number(PassiveParam::Terminals))
        .unwrap_or(b.part(part).pins.len() as f64);
    let short = ohms < min && terminals < 4.0;
    if film.is_none() && !short {
        return None;
    }
    let readers: BTreeSet<PartId> = pins.iter().map(|p| b.pin(*p).part).collect();
    let name = &b.part(part).designator;
    let value = format_si(ohms, Unit::Ohm);
    let mut faults = Vec::new();
    if let Some(stated) = film {
        let code = stated
            .mpn
            .as_ref()
            .and_then(|field| cx.view().field(part, field))
            .map(|mpn| format!(" ({mpn})"))
            .unwrap_or_default();
        faults.push(format!(
            "it is a thick film part{code}, whose value moves with temperature and after overloads"
        ));
    }
    if short {
        faults.push(format!(
            "it has two terminals, and below {} their solder joints are a sizeable part of the value",
            format_si(min, Unit::Ohm)
        ));
    }
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_parts(readers.iter().copied())
        .message(format!(
            "{name} is the {value} shunt that {} measures across: {}",
            designators(cx, readers.iter().copied()),
            faults.join("; ")
        ))
        .input("value", ohms);
    if let Some(stated) = film {
        f = f
            .fact("technology", "thick film", stated.fact.source.clone())
            .input("technology", "thick film");
    }
    if let Some(tcr) = passive.and_then(|p| p.best(PassiveParam::Tcr))
        && let Some(band) = tcr.value().band()
    {
        f = f.fact("temperature coefficient", band, tcr.fact.source.clone());
    }
    if short {
        f = f
            .fact(
                "two_terminal_min",
                format_si(min, Unit::Ohm),
                cx.param_source(&META, "two_terminal_min"),
            )
            .input("terminals", terminals);
    }
    if film.is_none() {
        f = f.severity(Severity::Suggestion);
    }
    let fix = if short {
        "a metal strip or metal plate shunt with four terminals, or the sense lines taken from the inner edges of the pads"
    } else {
        "a metal strip or metal plate shunt"
    };
    Some(f.fix(fix).build())
}

inventory::submit!(Registered(&Pas25));

#[cfg(test)]
mod tests {
    #[test]
    fn shunts_that_limit_the_reading() {
        // R1 is a thick film part, R2 has two terminals at 5 mΩ, R3 has a thick film second source. Right: R4 a metal
        // strip part of 20 mΩ, R5 with four terminals at 2 mΩ, R6 a thick film part that a converter's current limit
        // reads
        let found = crate::testing::fingerprints(&super::Pas25, "pas-25_shunt_technology");
        assert_eq!(
            found,
            ["PAS-25:part R1", "PAS-25:part R2", "PAS-25:part R3"],
            "{found:?}"
        );
    }
}
