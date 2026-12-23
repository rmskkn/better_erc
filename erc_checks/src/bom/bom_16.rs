//! `BOM-16` Tolerance missing or loose on a part in a precision role

use super::bom_precision::{Circuit, Role, Tolerance, circuits, listed, tolerance};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::{PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bom16;

static META: CheckMeta = CheckMeta {
    id: "BOM-16",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "tolerance_max",
        default: 1.0,
        unit: "%",
        doc: "the widest tolerance of a resistor that sets an output voltage, a gain or a measurement",
        choices: &[],
    }],
};

/// The project's `tolerance_max`, percent
pub(super) fn tolerance_max(cx: &Ctx) -> f64 {
    cx.param(&META, "tolerance_max")
}

/// Resistors with one fault
#[derive(Default)]
struct Group {
    resistors: BTreeSet<PartId>,
    readers: BTreeSet<PartId>,
    circuits: usize,
    assumed: Option<Provenance>,
}

impl Group {
    fn add(&mut self, circuit: &Circuit, resistors: &[PartId]) {
        self.resistors.extend(resistors);
        self.readers.insert(circuit.reader);
        self.circuits += 1;
        if self.assumed.is_none() {
            self.assumed.clone_from(&circuit.assumed);
        }
    }
}

impl Check for Bom16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The resistors of every precision circuit: those that state no tolerance, one finding per role on the board, as
    /// one habit leaves them all out; and those wider than `tolerance_max`, one finding per role and IC. A part number
    /// without a tolerance in the parts snapshot is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let max = tolerance_max(cx);
        let mut missing: BTreeMap<Role, Group> = BTreeMap::new();
        let mut loose: BTreeMap<(Role, PartId), Group> = BTreeMap::new();
        for circuit in circuits(cx) {
            let (mut none, mut wide) = (Vec::new(), Vec::new());
            for r in &circuit.resistors {
                match tolerance(cx, *r) {
                    Tolerance::Nothing => none.push(*r),
                    Tolerance::Percent(t, _) if t > max => wide.push(*r),
                    Tolerance::Percent(..) | Tolerance::InPartNumber => {}
                }
            }
            if !none.is_empty() {
                missing
                    .entry(circuit.role)
                    .or_default()
                    .add(&circuit, &none);
            }
            if !wide.is_empty() {
                loose
                    .entry((circuit.role, circuit.reader))
                    .or_default()
                    .add(&circuit, &wide);
            }
        }
        let missing = missing
            .iter()
            .map(|(role, g)| missing_finding(cx, *role, g));
        let loose = loose
            .iter()
            .map(|((role, _), g)| loose_finding(cx, *role, g));
        missing.chain(loose).collect()
    }
}

/// `the feedback divider of U1`, `the ADC input dividers of U1 and U2`
fn place(cx: &Ctx, role: Role, group: &Group) -> String {
    format!(
        "the {} of {}",
        role.name(group.circuits > 1),
        designators(cx, group.readers.iter().copied())
    )
}

fn missing_finding(cx: &Ctx, role: Role, group: &Group) -> Finding {
    let b = cx.board();
    let names = listed(cx, group.resistors.iter().copied(), |p| {
        b.part(p).designator.clone()
    });
    let mut f = cx
        .finding(&META)
        .parts(group.resistors.iter().copied())
        .related_parts(group.readers.iter().copied())
        .message(format!(
            "no tolerance is stated for {names} in {}: not in the value, a Tolerance field or a part number",
            place(cx, role, group)
        ))
        .input("tolerance", "none");
    if let Some(source) = &group.assumed {
        f = f.fact("use of the divider", "ADC input", source.clone());
    }
    f.fix(format!(
        "state ±{} % or better in the value, the Tolerance field or the part number",
        tolerance_max(cx)
    ))
    .build()
}

fn loose_finding(cx: &Ctx, role: Role, group: &Group) -> Finding {
    let b = cx.board();
    let max = tolerance_max(cx);
    let stated = |p: PartId| match tolerance(cx, p) {
        Tolerance::Percent(t, source) => Some((t, source)),
        Tolerance::InPartNumber | Tolerance::Nothing => None,
    };
    let names = listed(cx, group.resistors.iter().copied(), |p| {
        let name = &b.part(p).designator;
        stated(p).map_or_else(|| name.clone(), |(t, _)| format!("{name} (±{t} %)"))
    });
    let mut f = cx
        .finding(&META)
        .parts(group.resistors.iter().copied())
        .related_parts(group.readers.iter().copied())
        .message(format!(
            "{names} in {}: wider than ±{max} %, which goes straight into its accuracy",
            place(cx, role, group)
        ));
    for p in &group.resistors {
        if let Some((t, source)) = stated(*p) {
            let name = format!("{} tolerance", b.part(*p).designator);
            f = f.fact(&name, format!("±{t} %"), source).input(name, t);
        }
    }
    if let Some(source) = &group.assumed {
        f = f.fact("use of the divider", "ADC input", source.clone());
    }
    f.fact(
        "tolerance_max",
        format!("{max} %"),
        cx.param_source(&META, "tolerance_max"),
    )
    .input("tolerance_max", max)
    .fix(format!("resistors of ±{max} % or better"))
    .build()
}

inventory::submit!(Registered(&Bom16));

#[cfg(test)]
mod tests {
    #[test]
    fn precision_roles() {
        // No tolerance: the ADC divider R1 and R2, the gain network R11 and R12, the feedback divider R13 and R14, the
        // shunt R15. Loose: R5 at the ADC, R17 in a feedback divider. Right or not judged: R3 and R4 at 1 %
        // by a Tolerance field of `F` and `+/-1%`, the
        // strap R7 and R8 from the ADC's supply, R9 and R10 with part numbers
        let found = crate::testing::fingerprints(&super::Bom16, "bom-16_precision_tolerance");
        assert_eq!(
            found,
            [
                "BOM-16:part R11|part R12",
                "BOM-16:part R13|part R14",
                "BOM-16:part R15",
                "BOM-16:part R17",
                "BOM-16:part R1|part R2",
                "BOM-16:part R5"
            ],
            "{found:?}"
        );
    }
}
