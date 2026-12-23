//! The circuits whose tolerances `BOM-16` and `BOM-19` judge, and the tolerance a part states. The circuits come from
//! the roles of the resistors ([`networks`]).

use super::bom_12::percent;
use super::mpns;
use crate::Ctx;
use crate::component;
use crate::pas::pasres_net::networks;
use crate::text::and_list;
use erc_model::{PartId, Provenance, natural_cmp};

pub(super) use crate::pas::pasres_net::{Network as Circuit, Purpose as Role};

/// The most parts a message lists by name
const LISTED_MAX: usize = 8;

/// The circuits of the board whose tolerances are judged: all but the resistors at setting pins
pub(super) fn circuits(cx: &Ctx) -> Vec<Circuit> {
    let mut out = networks(cx);
    out.retain(|c| c.role != Role::Setting);
    out
}

/// What a part states of its tolerance
pub(super) enum Tolerance {
    /// In percent, and where it is written
    Percent(f64, Provenance),
    /// By a part number whose tolerance no data gives
    InPartNumber,
    Nothing,
}

/// The tolerance of a part: its `Tolerance` field, its value (`10k 1%`), or the widest of its part numbers in the
/// parts snapshot
pub(super) fn tolerance(cx: &Ctx, part: PartId) -> Tolerance {
    // `B` and `D` are percent on a resistor only: on a small capacitor they are picofarads
    let letter = |text: &str| match text.trim() {
        "B" if cx.classes().get(part).is_resistor() => Some(0.1),
        "D" if cx.classes().get(part).is_resistor() => Some(0.5),
        other => percent(other),
    };
    let field = component::field(cx, part, "Tolerance")
        .and_then(|s| Some(Tolerance::Percent(letter(&s.text)?, s.source)));
    if let Some(stated) = field {
        return stated;
    }
    let value = cx.values().get(part);
    if let (Some(t), Some(source)) = (value.tolerance, &value.source) {
        return Tolerance::Percent(t, source.clone());
    }
    let widest = component::candidates(cx, part)
        .iter()
        .filter_map(|c| Some((c.tolerance_pct(value.value)?, c.source("tolerance"))))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match widest {
        Some((t, source)) => Tolerance::Percent(t, source),
        None if mpns(cx.view(), part).is_empty() => Tolerance::Nothing,
        None => Tolerance::InPartNumber,
    }
}

/// `R1 and R2`, or the first [`LISTED_MAX`] and `38 more`: parts as `name` writes them, in natural order
pub(super) fn listed(
    cx: &Ctx,
    parts: impl IntoIterator<Item = PartId>,
    name: impl Fn(PartId) -> String,
) -> String {
    let b = cx.board();
    let mut parts: Vec<PartId> = parts.into_iter().collect();
    parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
    let mut names: Vec<String> = parts.iter().take(LISTED_MAX).map(|p| name(*p)).collect();
    if parts.len() > LISTED_MAX {
        names.push(format!("{} more", parts.len() - LISTED_MAX));
    }
    and_list(&names)
}
