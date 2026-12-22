//! `DEC-13` Datasheet-specified bias or set resistors missing, off value, or looser than the tolerance asked

use crate::component::{candidates, field};
use crate::meta::*;
use crate::required::{Accepted, Case, Found, Owner, cases, find};
use crate::{Ctx, Finding};
use erc_model::part_data::Figure;
use erc_model::{PartId, Provenance};

pub struct Dec13;

static META: CheckMeta = CheckMeta {
    id: "DEC-13",
    category: "DEC",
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
        Need::PartDb,
    ],
    overlaps: &["DEC-5"],
    params: &[Param {
        name: "value_deviation_max",
        default: 0.01,
        unit: "",
        doc: "how far the resistor may be from the datasheet's typical value where the datasheet gives no range, as a fraction",
        choices: &[],
    }],
};

impl Check for Dec13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each pin the part data asks a resistor at, apart from the timing pins of `RAIL-16`: none there, a value out of
    /// the datasheet's range, or one resistor of a looser tolerance than the datasheet's
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let deviation = cx.param(&META, "value_deviation_max");
        cases(cx, Owner::SetResistor)
            .iter()
            .filter_map(|case| {
                let found = find(cx, case);
                let figure = case.required.value.as_ref();
                let accepted = figure.map_or_else(Accepted::default, |f| Accepted {
                    min: f.min.or(f.typ.map(|typ| typ * (1.0 - deviation))),
                    max: f.max.or(f.typ.map(|typ| typ * (1.0 + deviation))),
                });
                case.judge(
                    cx,
                    &META,
                    &found,
                    accepted,
                    "the resistor the datasheet gives for this pin, next to it",
                )
                .or_else(|| too_loose(cx, case, &found, asked_tolerance(figure?)?))
            })
            .collect()
    }
}

/// The tolerance a datasheet asks for, percent: how far its limits are from the typical value
fn asked_tolerance(figure: &Figure) -> Option<f64> {
    let typ = figure.typ.filter(|typ| *typ > 0.0)?;
    Some((figure.max? - typ).max(typ - figure.min?) / typ * 100.0)
}

/// The finding on a single resistor whose stated tolerance is wider than `asked`, percent
fn too_loose(cx: &Ctx, case: &Case, found: &Found, asked: f64) -> Option<Finding> {
    let Found::Fitted(fitted) = found else {
        return None;
    };
    let [resistor] = fitted.parts[..] else {
        return None;
    };
    let (tolerance, source) = tolerance(cx, resistor)?;
    // The limits in the part data are rounded to a few digits
    if tolerance <= asked * 1.01 {
        return None;
    }
    let asked = (asked * 100.0).round() / 100.0;
    let name = &cx.board().part(resistor).designator;
    let f = case.finding(cx, &META).input("tolerance", tolerance);
    Some(
        case.with_fitted(cx, f, fitted)
            .fact(
                format!("{name} tolerance"),
                format!("±{tolerance} %"),
                source,
            )
            .message(format!(
                "{name} at {} is ±{tolerance} %; the datasheet asks for ±{asked} %",
                case.pin_text(cx)
            ))
            .fix("a resistor of the same value with the datasheet's tolerance or a tighter one")
            .build(),
    )
}

/// A resistor's tolerance in percent: the widest of its MPNs in the parts snapshot, else its `Tolerance` field, else
/// the one in its value
fn tolerance(cx: &Ctx, resistor: PartId) -> Option<(f64, Provenance)> {
    let value = cx.values().get(resistor);
    let by_mpn = candidates(cx, resistor)
        .iter()
        .filter_map(|c| Some((c.tolerance_pct(value.value)?, c.source("tolerance"))))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let by_field = || {
        let stated = field(cx, resistor, "Tolerance")?;
        let percent = stated
            .text
            .trim_start_matches('±')
            .trim_end_matches('%')
            .trim()
            .parse()
            .ok()?;
        Some((percent, stated.source))
    };
    by_mpn
        .or_else(by_field)
        .or_else(|| Some((value.tolerance?, value.source.clone()?)))
}

inventory::submit!(Registered(&Dec13));

#[cfg(test)]
mod tests {
    #[test]
    fn set_resistors() {
        // U2 has 10 kΩ for 8.06 kΩ, U4's 4.87 kΩ is ±5 % for ±1 %, U5 and U7 have no resistor, U8's 1 MΩ is above the
        // range. Right: U1, U3, U6 (two in series) and U9 (12 kΩ for 12.1 kΩ)
        let found = crate::testing::fingerprints(&super::Dec13, "dec-13_set_resistors");
        assert_eq!(
            found,
            [
                "DEC-13:part R2|pin U2.24",
                "DEC-13:part R4|pin U4.24",
                "DEC-13:part R7|pin U8.5",
                "DEC-13:pin U5.24",
                "DEC-13:pin U7.8",
            ],
            "{found:?}"
        );
    }
}
