//! Text for finding messages: lists of designators and pins

use crate::Ctx;
use erc_model::{PartId, PinId, natural_cmp};

/// `R1, R2 and C3`: designators in natural order
pub(crate) fn designators(cx: &Ctx, parts: impl IntoIterator<Item = PartId>) -> String {
    let b = cx.board();
    let mut names: Vec<&str> = parts
        .into_iter()
        .map(|p| b.part(p).designator.as_str())
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    names.dedup();
    and_list(&names)
}

/// `U1.3 (VDD), U1.7 (VDDA)`: pins with their names
pub(crate) fn pin_list(cx: &Ctx, pins: &[PinId]) -> String {
    let b = cx.board();
    let mut names: Vec<String> = pins
        .iter()
        .map(|p| {
            let name = &b.pin(*p).name;
            if name.is_empty() || name == "~" {
                b.pin_name(*p)
            } else {
                format!("{} ({name})", b.pin_name(*p))
            }
        })
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    and_list(&names)
}

/// `a`, `a and b`, `a, b and c`
pub(crate) fn and_list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [rest @ .., last] => format!(
            "{} and {}",
            rest.iter()
                .map(|s| s.as_ref())
                .collect::<Vec<_>>()
                .join(", "),
            last.as_ref()
        ),
    }
}

/// `a, b, c` or, past `max` names, `a, b and 7 more`
pub(crate) fn first_of<S: AsRef<str>>(names: &[S], max: usize) -> String {
    let more = names.len().saturating_sub(max);
    if more == 0 {
        return and_list(names);
    }
    let shown: Vec<&str> = names.iter().take(max).map(AsRef::as_ref).collect();
    format!("{} and {more} more", shown.join(", "))
}
