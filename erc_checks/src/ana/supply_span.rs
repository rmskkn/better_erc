//! What the checks of a signal against a part's supply share (`ANA-8`, `ANA-26`): the voltage of a net, its text, and
//! the parts whose description says they take more than their supply

use crate::Ctx;
use erc_analysis::value::format_si;
use erc_model::{Board, NetId, PartId, Provenance, Unit};

/// Whether a part's symbol description, keywords or Description field holds one of `words` (lower case)
pub(crate) fn tolerant(b: &Board, part: PartId, words: &[&str]) -> bool {
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ]
    .iter()
    .any(|t| {
        let t = t.to_lowercase();
        words.iter().any(|w| t.contains(w))
    })
}

/// The voltage a net carries: the range the project states, else its one voltage, with the source
pub(crate) fn net_range(cx: &Ctx, net: NetId) -> Option<(f64, f64, Provenance)> {
    let power = cx.power();
    if power.is_ground(net) {
        return None;
    }
    let rail = power.rails.get(&net)?;
    if let Some(r) = &rail.range {
        return Some((r.value.0, r.value.1, r.source.clone()));
    }
    let v = rail.voltage.resolve()?;
    Some((v.value, v.value, v.source.clone()))
}

/// `+12 V`, `−20 V to +20 V`
pub(crate) fn span_text(lo: f64, hi: f64) -> String {
    let v = |x: f64| format_si(x, Unit::Volt);
    if (hi - lo).abs() < 1e-9 {
        v(hi)
    } else {
        format!("{} to {}", v(lo), v(hi))
    }
}
