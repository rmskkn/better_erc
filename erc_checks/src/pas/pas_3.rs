//! `PAS-3` Capacitor leakage comparable to the charge current of a soft-start, tracking or timing pin

use super::pas_leak::{Leaking, Node, capacitors, nodes};
use crate::losses::about;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Pas3;

static META: CheckMeta = CheckMeta {
    id: "PAS-3",
    category: "PAS",
    severity: Severity::Error,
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
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "stall_share",
            default: 0.5,
            unit: "",
            doc: "leakage as a share of the charge current from which the ramp may stall, an error",
            choices: &[],
        },
        Param {
            name: "slow_share",
            default: 0.1,
            unit: "",
            doc: "leakage as a share of the charge current from which the ramp is too slow, a warning",
            choices: &[],
        },
    ],
};

impl Check for Pas3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins that charge a capacitor with a current of their own up to a voltage the part data gives: what the
    /// capacitor may leak at that voltage and the hottest ambient, against the current
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        nodes(cx)
            .iter()
            .filter(|node| !node.is_driven(cx))
            .filter_map(|node| judge(cx, node, node.ramp_end?))
            .collect()
    }
}

fn judge(cx: &Ctx, node: &Node, end: f64) -> Option<Finding> {
    let amps = node.amps()?;
    let leaking = Leaking::of(cx, &capacitors(cx, &node.nets), end)?;
    let share = leaking.amps / amps;
    if share < cx.param(&META, "slow_share") {
        return None;
    }
    let to = format_si(end, Unit::Volt);
    let effect = if share >= 1.0 {
        format!("the ramp may never reach {to}")
    } else {
        format!(
            "the ramp to {to} may take {:.1} times as long",
            1.0 / (1.0 - share)
        )
    };
    let f = leaking.finding(cx, &META).pins(node.pins.iter().copied());
    let f = node.with_currents(cx, f).message(format!(
        "{}, and {} charge it: {effect}",
        leaking.text(cx, &pin_list(cx, &node.pins)),
        about(amps, Unit::Ampere),
    ));
    let f = if share < cx.param(&META, "stall_share") {
        f.severity(Severity::Warning)
    } else {
        f
    };
    Some(
        f.fix("a ceramic capacitor, X7R or C0G; for a longer ramp another way to delay the start, such as an RC at the enable pin")
            .build(),
    )
}

inventory::submit!(Registered(&Pas3));

#[cfg(test)]
mod tests {
    use crate::Severity;

    #[test]
    fn soft_start_pins() {
        // A wet aluminium capacitor on an ADP7118 (U1, 3 µA against 1.15 µA) and a tantalum one (U2, 0.5 µA). Right:
        // X7R on both parts (U3, U4), and an SS pin tied to a tracking input from a connector (U5)
        let name = "pas-3_soft_start_leakage";
        let opts = crate::testing::with_project(name);
        let report = crate::testing::report_with(&super::Pas3, name, &opts);
        let mut found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.severity))
            .collect();
        found.sort_by_key(|(name, _)| *name);
        assert_eq!(
            found,
            [
                ("PAS-3:part C1|pin U1.5", Severity::Error),
                ("PAS-3:part C2|pin U2.5", Severity::Warning),
            ],
            "{found:?}"
        );
    }
}
