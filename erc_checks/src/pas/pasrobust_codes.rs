//! What the checks on robust passives share: the order codes of a part that lack something, their names, and one
//! finding for all the parts of a board that lack it

use super::paspower_circuit::order_code;
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::meta::CheckMeta;
use crate::text::{and_list, first_of};
use erc_analysis::passive_tech::Stated;
use erc_model::passive::{PassiveParam, PassiveValue};
use erc_model::{PartId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// How many parts the message of a finding on the whole board names
const NAMED_MAX: usize = 6;

/// The parts of a board of which some order codes lack one thing, with what is stated of those codes
pub(super) type Lacking<'c> = BTreeMap<PartId, Vec<&'c Stated>>;

/// What the sources state of a parameter for each order code of a part, where `bad` holds. A code of which nothing is
/// known is not among them.
pub(super) fn failing<'c>(
    cx: &'c Ctx,
    part: PartId,
    param: PassiveParam,
    bad: impl Fn(&PassiveValue) -> bool,
) -> Vec<&'c Stated> {
    let Some(tech) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    let mut out: Vec<&Stated> = tech
        .each(param)
        .into_iter()
        .flatten()
        .filter(|s| bad(s.value()))
        .collect();
    // One statement that holds for every order code is there once for each
    out.dedup_by(|a, b| std::ptr::eq(*a, *b));
    out
}

/// A part with the order codes a statement is of: `C3 (GRM188R71H104KA93D)`, or `C3` alone for a statement of the part
pub(super) fn named(cx: &Ctx, part: PartId, stated: &[&Stated]) -> String {
    let name = &cx.board().part(part).designator;
    let codes: Vec<&str> = stated
        .iter()
        .filter_map(|s| order_code(cx, part, s))
        .collect();
    if codes.is_empty() {
        name.clone()
    } else {
        format!("{name} ({})", and_list(&codes))
    }
}

/// One finding for all the parts that lack the same thing, with their names for the message: on the first of them, so
/// that it stays the same finding when one more part joins, with every part as related and as an input. A fact for
/// each document that says it.
pub(super) fn board_finding<'c, 'a>(
    cx: &'c Ctx<'a>,
    meta: &'static CheckMeta,
    lacking: &Lacking,
) -> Option<(FindingBuilder<'c, 'a>, String)> {
    let name = |part: PartId| cx.board().part(part).designator.as_str();
    let mut parts: Vec<PartId> = lacking.keys().copied().collect();
    parts.sort_by(|a, b| natural_cmp(name(*a), name(*b)));
    let mut f = cx
        .finding(meta)
        .part(*parts.first()?)
        .related_parts(parts.iter().copied());
    let mut told = BTreeSet::new();
    for part in &parts {
        for stated in &lacking[part] {
            let what = format!("{} {}", name(*part), stated.param.name());
            let code = order_code(cx, *part, stated).unwrap_or_default();
            f = f.input(what.clone(), format!("{code} {}", stated.value()));
            if told.insert(&stated.fact.source) {
                f = f.fact(what, stated.value(), stated.fact.source.clone());
            }
        }
    }
    let names: Vec<String> = parts
        .iter()
        .map(|part| named(cx, *part, &lacking[part]))
        .collect();
    Some((f, first_of(&names, NAMED_MAX)))
}
