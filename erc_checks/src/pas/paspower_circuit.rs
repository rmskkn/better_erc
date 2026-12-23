//! What the checks on the passives of a converter share: whether it switches, the capacitors at its output by what
//! lies between, and the order code a statement is of

use crate::Ctx;
use erc_analysis::conduction::Element;
use erc_analysis::passive_tech::Stated;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::{NetId, PartClass, PartId};
use std::collections::BTreeSet;

/// Whether a converter makes its output with a switch and an inductor
pub(crate) fn switches(c: &Converter) -> bool {
    matches!(
        c.kind,
        ConverterKind::Buck
            | ConverterKind::Boost
            | ConverterKind::BuckBoost
            | ConverterKind::Switching
    )
}

/// The order code a statement is of (`SRN5040-4R7M`); `None` for one that holds whichever code is mounted
pub(crate) fn order_code<'a>(cx: &Ctx<'a>, part: PartId, stated: &Stated) -> Option<&'a str> {
    let field = stated.mpn.as_deref()?;
    erc_parts::mpn::mpn_entries(cx.view(), part)
        .into_iter()
        .find(|e| e.field == field)
        .map(|e| e.mpn)
}

/// The capacitors from a converter's output to ground
pub(crate) struct OutputCaps {
    /// On the output itself
    pub direct: BTreeSet<PartId>,
    /// Behind a small resistor
    pub damped: BTreeSet<PartId>,
    /// Behind a ferrite bead
    pub filtered: BTreeSet<PartId>,
}

impl OutputCaps {
    /// `max_series` is the largest resistor, in ohms, behind which a capacitor still belongs to the output. `None`
    /// with an array among them: which of its elements count is not known.
    pub(crate) fn of(cx: &Ctx, output: NetId, max_series: f64) -> Option<OutputCaps> {
        let direct = to_ground(cx, &joined(cx, output, 0.0, false));
        let mut damped = to_ground(cx, &joined(cx, output, max_series, false));
        let mut filtered = to_ground(cx, &joined(cx, output, max_series, true));
        filtered.retain(|p| !damped.contains(p));
        damped.retain(|p| !direct.contains(p));
        let caps = OutputCaps {
            direct,
            damped,
            filtered,
        };
        let single = caps.all().all(|p| cx.board().part(p).pins.len() == 2);
        single.then_some(caps)
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = PartId> {
        self.direct
            .iter()
            .chain(&self.damped)
            .chain(&self.filtered)
            .copied()
    }
}

/// The nets joined with `net` through links of no resistance, resistors up to `max_series` and, with `beads`,
/// ferrite beads
pub(crate) fn joined(cx: &Ctx, net: NetId, max_series: f64, beads: bool) -> BTreeSet<NetId> {
    let mut seen = BTreeSet::from([net]);
    let mut todo = vec![net];
    while let Some(net) = todo.pop() {
        for edge in cx.conduction().edges_at(net) {
            let passes = match edge.element {
                Element::Short => true,
                Element::Resistor(Some(ohms)) => ohms <= max_series,
                Element::Ferrite => beads,
                _ => false,
            };
            let far = edge.far(net);
            if passes && !cx.power().is_ground(far) && seen.insert(far) {
                todo.push(far);
            }
        }
    }
    seen
}

fn to_ground(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    let conduction = cx.conduction();
    nets.iter()
        .flat_map(|net| conduction.edges_at(*net).map(move |e| (e, e.far(*net))))
        .filter(|(e, far)| {
            matches!(e.element, Element::Capacitor(_))
                && matches!(cx.classes().get(e.part), PartClass::Capacitor { .. })
                && cx.power().is_ground(*far)
        })
        .map(|(e, _)| e.part)
        .collect()
}

/// The order codes of a part that its maker's numbering says are ferrite beads
pub(crate) fn bead_codes<'a>(cx: &Ctx<'a>, part: PartId) -> Vec<&'a str> {
    erc_parts::mpn::mpn_entries(cx.view(), part)
        .into_iter()
        .filter(|e| {
            erc_parts::series::decode(e.mpn, e.maker.map(|(_, maker)| maker))
                .is_some_and(|d| d.family() == "bead")
        })
        .map(|e| e.mpn)
        .collect()
}
