//! `PAS-9` Passive that sings: audio-band excitation of a class 2 ceramic or an open-core inductor

use super::pasdiel::{Unfit, finding, listed, unfit};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::passive_role::PassiveRole;
use erc_model::passive::PassiveParam;
use erc_model::{PartId, Provenance};
use erc_parts::mpn::mpns;
use std::collections::BTreeMap;

pub struct Pas9;

static META: CheckMeta = CheckMeta {
    id: "PAS-9",
    category: "PAS",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PartDb,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[Param {
        name: "case_length",
        default: 3.0,
        unit: "mm",
        doc: "the length of the ceramic capacitors that are reported on a board whose intent does not mention audio; smaller ones bend the board less",
        choices: &[],
    }],
};

impl Check for Pas9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The capacitors and the inductor of each converter that leaves out pulses at light load, when they are class 2
    /// or 3 ceramics of no quiet series or an inductor without a shield. An audio product gets a warning for every
    /// size of capacitor, one that is none (`audio = false`) nothing.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let audio = cx.config().intent.audio;
        if audio == Some(false) {
            return Vec::new();
        }
        let least = if audio == Some(true) {
            0.0
        } else {
            cx.param(&META, "case_length")
        };
        let mut found: BTreeMap<PartId, Vec<Unfit>> = BTreeMap::new();
        for (part, assignment) in cx.passive_roles().iter() {
            let assignment = &assignment.value;
            let Some(converter) = assignment.part.filter(|p| skips_pulses(cx, *p).is_some()) else {
                continue;
            };
            let sings = match assignment.role {
                PassiveRole::OutputCap | PassiveRole::InputCap => unfit(cx, part, |b| {
                    b.is_ferroelectric()
                        && !b.low_acoustic
                        && (least == 0.0 || b.length.is_some_and(|mm| mm >= least))
                }),
                PassiveRole::PowerInductor => unshielded(cx, part),
                _ => None,
            };
            let of_it = found.entry(converter).or_default();
            if let Some(sings) = sings.filter(|s| of_it.iter().all(|u| u.part != s.part)) {
                of_it.push(sings);
            }
        }
        found
            .iter()
            .filter(|(_, unfit)| !unfit.is_empty())
            .filter_map(|(converter, unfit)| report(cx, *converter, unfit, audio == Some(true)))
            .collect()
    }
}

/// What the part data says of a converter that leaves out pulses at light load: the document and where it is stated
fn skips_pulses<'c>(cx: &'c Ctx, part: PartId) -> Option<(&'c str, Provenance)> {
    let entry = cx.part_data().get(part)?;
    let stated = entry.data.light_load_skips.as_ref().filter(|b| b.is)?;
    Some((
        stated.doc.as_str(),
        Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    ))
}

fn report(cx: &Ctx, converter: PartId, unfit: &[Unfit], audio: bool) -> Option<Finding> {
    let name = &cx.board().part(converter).designator;
    let (doc, source) = skips_pulses(cx, converter)?;
    let f = finding(cx, &META, unfit)
        .part(converter)
        .message(format!(
            "{name} leaves out pulses at light load, so its ripple comes into the audible band, where {} can be heard",
            listed(cx, unfit),
        ))
        .fact(format!("{name} skips pulses at light load"), doc, source)
        .input("audio", audio)
        .fix("forced PWM above 20 kHz, a ceramic capacitor of a low acoustic noise series or a polymer one, a shielded or moulded inductor");
    Some(if audio {
        f.severity(Severity::Warning).build()
    } else {
        f.build()
    })
}

/// An inductor with an order code that has no shield
fn unshielded(cx: &Ctx, part: PartId) -> Option<Unfit> {
    let passive = cx.passive_tech().get(part)?;
    let codes = mpns(cx.view(), part);
    let open: Vec<_> = passive
        .each(PassiveParam::Shielding)
        .into_iter()
        .enumerate()
        .filter_map(|(i, s)| Some((i, s?)))
        .filter(|(_, s)| s.value().word() == Some("none"))
        .collect();
    let (_, first) = open.first()?;
    let named = if open.len() < codes.len() {
        open.iter()
            .filter_map(|(i, _)| codes.get(*i))
            .map(|(_, code)| (*code).to_owned())
            .collect()
    } else {
        Vec::new()
    };
    Some(Unfit {
        part,
        what: "unshielded inductor".to_owned(),
        codes: named,
        source: first.fact.source.clone(),
    })
}

inventory::submit!(Registered(&Pas9));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use crate::testing::{report_with, with_project};

    #[test]
    fn light_load() {
        // C1: 1206 behind a converter that skips pulses. Right: C2 (0805), C3 (nothing known of its converter)
        let found = |audio: Option<bool>| -> Vec<(String, Severity)> {
            let case = "pas-9_singing_capacitors";
            let mut opts = with_project(case);
            opts.config.intent.audio = audio;
            let mut found: Vec<_> = report_with(&super::Pas9, case, &opts)
                .findings
                .iter()
                .map(|f| (f.fingerprint_names().to_owned(), f.severity))
                .collect();
            found.sort_by(|a, b| a.0.cmp(&b.0));
            found
        };
        let one = "PAS-9:part C1|part U1".to_owned();
        let two = "PAS-9:part C2|part U2".to_owned();
        assert_eq!(found(None), [(one.clone(), Severity::Suggestion)]);
        // In an audio product the smaller one too
        assert_eq!(
            found(Some(true)),
            [(one, Severity::Warning), (two, Severity::Warning)]
        );
        assert!(found(Some(false)).is_empty());
    }
}
