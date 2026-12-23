//! `BOM-19` Odd one out within a circuit block

use super::bom_16::tolerance_max;
use super::bom_precision::{Circuit, Role, Tolerance, circuits, listed, tolerance};
use crate::component;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::package::{CaseSize, Package};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, SheetId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bom19;

static META: CheckMeta = CheckMeta {
    id: "BOM-19",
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
        Need::PassiveRoles,
    ],
    overlaps: &["BOM-3"],
    params: &[
        Param {
            name: "siblings_min",
            default: 2.0,
            unit: "",
            doc: "the fewest other parts of the same value and job, all alike, that make a different one odd",
            choices: &[],
        },
        Param {
            name: "tolerance_ratio_max",
            default: 3.0,
            unit: "",
            doc: "how many times wider than the tightest a tolerance in one divider or gain network may be",
            choices: &[],
        },
    ],
};

/// What a net is to a part on it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Ground,
    /// A rail at this voltage, in millivolts
    Level(i64),
    /// A rail whose voltage is not known
    Rail(NetId),
    /// A signal of this IC, the only one on the net
    Signal(PartId),
}

/// Parts of one value on one sheet that do the same thing, such as the 100 nF capacitors from 3.3 V to ground or the
/// pull-ups of one IC
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Job {
    sheet: SheetId,
    value: String,
    ends: [End; 2],
    /// The roles in which a part is chosen for its accuracy, its dielectric or its rating
    chosen_for: BTreeSet<PassiveRole>,
}

/// Whether a part of this role is chosen for what `BOM-19` compares: the 1 % leg of a divider says nothing about the
/// 5 % pull-downs beside it, nor a C0G timing capacitor about the X7R ones at the supply pins
fn sets_grade(role: PassiveRole) -> bool {
    use PassiveRole as R;
    matches!(
        role,
        R::RefDecoupling
            | R::Timing
            | R::CrystalLoad
            | R::Compensation
            | R::LoopFilter
            | R::FeedForward
            | R::FeedbackCap
            | R::Integrator
            | R::Coupling
            | R::Snubber
            | R::Hold
            | R::PeakDetector
            | R::FilterCorner
            | R::MainsX
            | R::BarrierY
            | R::Shunt
            | R::FeedbackDivider
            | R::AdcDivider
            | R::RefDivider
            | R::Divider
            | R::SetResistor
            | R::Gain
            | R::Hysteresis
            | R::TemperatureSense
    )
}

/// One way in which a part differs from its siblings
struct Difference {
    own: String,
    siblings: Vec<PartId>,
    theirs: String,
    /// What it costs
    effect: &'static str,
    /// The role of the network they are in and the IC that uses it; `None` for parts of one value and job
    network: Option<(Role, PartId)>,
}

impl Check for Bom19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two kinds of blocks. Resistors or capacitors of one value and job on one sheet: the only one with another case
    /// size, mount type, dielectric (capacitors) or tolerance (resistors) than all the others. A larger resistor is
    /// left out: it is chosen for its power or voltage. And the dividers and gain networks that set an accuracy: the
    /// only resistor with a tolerance several times wider, or tighter, than the others have.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut odd: BTreeMap<PartId, Vec<Difference>> = BTreeMap::new();
        for parts in jobs(cx).values() {
            for (part, difference) in differences(cx, parts) {
                odd.entry(part).or_default().push(difference);
            }
        }
        for circuit in circuits(cx) {
            if let Some((part, difference)) = mixed_grades(cx, &circuit) {
                odd.entry(part).or_default().push(difference);
            }
        }
        odd.iter()
            .map(|(part, differences)| finding(cx, *part, differences))
            .collect()
    }
}

/// The fitted two-pin resistors and capacitors by their job; a part on a net of several ICs or of none has no clear one
fn jobs(cx: &Ctx) -> BTreeMap<Job, Vec<PartId>> {
    let b = cx.board();
    let mut out: BTreeMap<Job, Vec<PartId>> = BTreeMap::new();
    for part in component::fitted_sorted(cx) {
        let class = cx.classes().get(part);
        let [one, two] = b.part(part).pins.as_slice() else {
            continue;
        };
        let value = cx.values().get(part);
        let (Some(amount), Some(unit)) = (value.value.filter(|v| *v > 0.0), value.unit) else {
            continue;
        };
        if !class.is_resistor() && !class.is_capacitor() {
            continue;
        }
        let end = |pin| b.pin(pin).net.and_then(|net| end(cx, net));
        let (Some(one), Some(two)) = (end(*one), end(*two)) else {
            continue;
        };
        let job = Job {
            sheet: b.part(part).sheet,
            value: format_si(amount, unit),
            ends: [one.min(two), one.max(two)],
            chosen_for: cx
                .passive_roles()
                .get(part)
                .iter()
                .map(|r| r.value.role)
                .filter(|r| sets_grade(*r))
                .collect(),
        };
        out.entry(job).or_default().push(part);
    }
    out
}

fn end(cx: &Ctx, net: NetId) -> Option<End> {
    let b = cx.board();
    if cx.power().is_ground(net) {
        return Some(End::Ground);
    }
    if let Some(volts) = cx.power_tree().volts(net) {
        return Some(End::Level((volts * 1e3).round() as i64));
    }
    if cx.power().is_rail(net) {
        return Some(End::Rail(net));
    }
    let ics: BTreeSet<PartId> = net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_ic())
        .collect();
    let mut ics = ics.into_iter();
    match (ics.next(), ics.next()) {
        (Some(ic), None) => Some(End::Signal(ic)),
        _ => None,
    }
}

/// The only part whose property differs from that of all others, with its own and theirs. Parts whose property is not
/// known are left out.
fn odd_one<T: PartialEq + Clone>(
    cx: &Ctx,
    known: &[(PartId, T)],
) -> Option<(PartId, T, Vec<PartId>, T)> {
    let siblings_min = cx.param(&META, "siblings_min").max(2.0);
    if (known.len() as f64) < siblings_min + 1.0 {
        return None;
    }
    known.iter().find_map(|(part, own)| {
        let mut others = known.iter().filter(|(p, _)| p != part);
        let theirs = &others.next()?.1;
        (own != theirs && others.all(|(_, t)| t == theirs)).then(|| {
            let siblings = known.iter().map(|(p, _)| *p).filter(|p| p != part);
            (*part, own.clone(), siblings.collect(), theirs.clone())
        })
    })
}

/// How the odd ones among the parts of one job differ
fn differences(cx: &Ctx, parts: &[PartId]) -> Vec<(PartId, Difference)> {
    let b = cx.board();
    let mut out = Vec::new();
    let Some(capacitors) = parts.first().map(|p| cx.classes().get(*p).is_capacitor()) else {
        return out;
    };
    let packages: Vec<(PartId, Package)> = parts
        .iter()
        .filter_map(|p| Some((*p, Package::of(b, *p)?)))
        .collect();
    let sizes: Vec<(PartId, CaseSize)> = packages
        .iter()
        .filter_map(|(p, k)| Some((*p, CaseSize::parse(k.size?)?)))
        .collect();
    if let Some((part, own, siblings, theirs)) = odd_one(cx, &sizes)
        && (capacitors || own < theirs)
    {
        let effect = match (capacitors, own < theirs) {
            (true, true) => "less capacitance is left under DC bias",
            (true, false) => "a second line in the BOM and more area",
            (false, _) => "less power and voltage allowed",
        };
        let difference = Difference::new(siblings, own.code(), theirs.code(), effect);
        out.push((part, difference));
    }
    let mounts: Vec<_> = packages
        .iter()
        .filter_map(|(p, k)| Some((*p, k.mount?)))
        .collect();
    if let Some((part, own, siblings, theirs)) = odd_one(cx, &mounts) {
        let effect = "an extra soldering step";
        let difference = Difference::new(siblings, own.name(), theirs.name(), effect);
        out.push((part, difference));
    }
    if capacitors {
        let codes: Vec<(PartId, String)> = parts
            .iter()
            .filter_map(|p| Some((*p, dielectric(cx, *p)?)))
            .collect();
        if let Some((part, own, siblings, theirs)) = odd_one(cx, &codes) {
            let effect = "another change over temperature";
            out.push((part, Difference::new(siblings, &own, &theirs, effect)));
        }
    } else {
        let grades: Vec<(PartId, f64)> = parts
            .iter()
            .filter_map(|p| Some((*p, percent(cx, *p)?)))
            .collect();
        if let Some((part, own, siblings, theirs)) = odd_one(cx, &grades) {
            let effect = if own < theirs {
                "a tighter tolerance than the others need"
            } else {
                "a wider tolerance than the others have"
            };
            let (own, theirs) = (format!("±{own} %"), format!("±{theirs} %"));
            out.push((part, Difference::new(siblings, &own, &theirs, effect)));
        }
    }
    out
}

impl Difference {
    fn new(siblings: Vec<PartId>, own: &str, theirs: &str, effect: &'static str) -> Difference {
        Difference {
            own: own.to_owned(),
            siblings,
            theirs: theirs.to_owned(),
            effect,
            network: None,
        }
    }
}

/// The dielectric a capacitor states, else the one all its part numbers have; codes that mean the same read the same
fn dielectric(cx: &Ctx, part: PartId) -> Option<String> {
    let stated = component::field(cx, part, "Dielectric")
        .map(|s| s.text)
        .or_else(|| cx.values().get(part).dielectric.clone());
    let code = stated.or_else(|| {
        let candidates = component::candidates(cx, part);
        let first = candidates.first()?.text("dielectric")?;
        candidates
            .iter()
            .all(|c| {
                c.text("dielectric")
                    .is_some_and(|d| component::same_dielectric(d, first))
            })
            .then(|| first.to_owned())
    })?;
    Some(if component::same_dielectric(&code, "C0G") {
        "C0G".to_owned()
    } else {
        code.to_uppercase()
    })
}

fn percent(cx: &Ctx, part: PartId) -> Option<f64> {
    match tolerance(cx, part) {
        Tolerance::Percent(t, _) => Some(t),
        Tolerance::InPartNumber | Tolerance::Nothing => None,
    }
}

/// The one resistor of a network whose tolerance is far from the others'. A network with one that is too wide for its
/// role is `BOM-16`'s.
fn mixed_grades(cx: &Ctx, circuit: &Circuit) -> Option<(PartId, Difference)> {
    if circuit.role == Role::Shunt {
        return None;
    }
    let grades: Vec<(PartId, f64)> = circuit
        .resistors
        .iter()
        .map(|p| Some((*p, percent(cx, *p)?)))
        .collect::<Option<_>>()?;
    let tightest = grades.iter().map(|g| g.1).fold(f64::INFINITY, f64::min);
    let widest = grades.iter().map(|g| g.1).fold(0.0, f64::max);
    let ratio = cx.param(&META, "tolerance_ratio_max");
    if widest > tolerance_max(cx) || widest <= ratio * tightest {
        return None;
    }
    let (tight, wide) = grades
        .into_iter()
        .partition::<Vec<(PartId, f64)>, _>(|g| g.1 * ratio < widest);
    let (odd, others, effect) = match (tight.as_slice(), wide.as_slice()) {
        (others, [odd]) => (*odd, others, "the widest tolerance sets the accuracy"),
        ([odd], others) => (
            *odd,
            others,
            "a tighter tolerance than the others let count",
        ),
        _ => return None,
    };
    let theirs = others.iter().map(|g| g.1).fold(0.0, f64::max);
    let mut difference = Difference::new(
        others.iter().map(|g| g.0).collect(),
        &format!("±{} %", odd.1),
        &format!("±{theirs} %"),
        effect,
    );
    difference.network = Some((circuit.role, circuit.reader));
    Some((odd.0, difference))
}

fn finding(cx: &Ctx, part: PartId, differences: &[Difference]) -> Finding {
    let b = cx.board();
    let name = |p: PartId| b.part(p).designator.clone();
    let mut f = cx.finding(&META).part(part);
    let mut texts = Vec::new();
    for d in differences {
        let siblings = listed(cx, d.siblings.iter().copied(), name);
        let verb = if d.siblings.len() > 1 { "are" } else { "is" };
        let relation = match d.network {
            Some((role, reader)) => {
                f = f.related_parts([reader]);
                format!("in the {} of {}", role.name(false), name(reader))
            }
            None => "of the same value and job".to_owned(),
        };
        texts.push(format!(
            "{} where {siblings} {relation} {verb} {}: {}",
            d.own, d.theirs, d.effect
        ));
        f = f
            .related_parts(d.siblings.iter().copied())
            .input("own", &d.own)
            .input("siblings", &d.theirs);
    }
    f.message(format!("{} is {}", name(part), texts.join("; ")))
        .fix("the same kind of part as its siblings, or a note on the sheet that says why it differs")
        .build()
}

inventory::submit!(Registered(&Bom19));

#[cfg(test)]
mod tests {
    #[test]
    fn odd_ones() {
        // C4 is smaller and X5R among the 10 µF on 3.3 V, C13 through-hole; R4 is the only 0402 pull-up, R11 the only
        // 0.1 % one, R13 the 1 % resistor below a 0.1 % one. Right: C5 to C7 alike, C8 alone on 12 V, C9 and C10 only
        // two, R8 larger than its siblings, R14 and R15 of one grade, R20 (the 1 % leg of a divider beside 5 % pull-downs)
        let found = crate::testing::fingerprints(&super::Bom19, "bom-19_odd_one_out");
        assert_eq!(
            found,
            [
                "BOM-19:part C13",
                "BOM-19:part C4",
                "BOM-19:part R11",
                "BOM-19:part R13",
                "BOM-19:part R4"
            ],
            "{found:?}"
        );
    }
}
