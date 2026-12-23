//! `PAS-35` Ferrite bead feeding a low-ESR ceramic-only load: undamped resonance

use super::paspower_circuit::{joined, switches};
use crate::component::SAME_REL;
use crate::losses::{about, assumed};
use crate::meta::*;
use crate::rail::rail_switching::Frequency;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::value::format_si;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{NetId, PartId, Provenance, Subject, Unit};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

pub struct Pas35;

static META: CheckMeta = CheckMeta {
    id: "PAS-35",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &["DEC-4", "DEC-9"],
    params: &[
        Param {
            name: "gain",
            default: 2.0,
            unit: "",
            doc: "how many times the filter may amplify the converter's ripple",
            choices: &[],
        },
        Param {
            name: "inductance_left",
            default: 0.3,
            unit: "",
            doc: "the part of a bead's inductance that is left at a fifth of its rated current",
            choices: &[],
        },
        Param {
            name: "damping_max",
            default: 10.0,
            unit: "Ω",
            doc: "the largest resistor in series with a capacitor that counts as damping",
            choices: &[],
        },
    ],
};

/// The frequency that a bead's impedance is given at
const IMPEDANCE_AT: f64 = 100e6;

impl Check for Pas35 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each bead from the output of a switching converter to a rail with ceramic capacitors alone: the range of
    /// their resonance against the converter's frequency
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let beads: BTreeSet<PartId> = cx
            .passive_roles()
            .with_role(PassiveRole::RailFilter)
            .map(|(part, _)| part)
            .filter(|p| cx.classes().get(*p) == PartClass::FerriteBead)
            .collect();
        beads
            .into_iter()
            .filter_map(|bead| {
                let filter = Filter::of(cx, bead)?;
                let frequency = Frequency::of(cx, filter.converter)?;
                let resonance = Resonance::of(cx, &filter);
                (resonance.gain(frequency.hertz) >= cx.param(&META, "gain"))
                    .then(|| finding(cx, &filter, &resonance, &frequency))
            })
            .collect()
    }
}

/// A bead from a converter's output to a rail that only ceramic capacitors hold
struct Filter {
    converter: PartId,
    bead: PartId,
    source: NetId,
    load: NetId,
    caps: BTreeSet<PartId>,
    farads: f64,
    henries: f64,
    /// The impedance at 100 MHz the inductance is worked out from; `None` when a source states the inductance
    impedance: Option<f64>,
    /// Where the inductance or the impedance is stated
    stated: Provenance,
}

impl Filter {
    /// `None` when something damps the filter, or a capacitor on it is not known to be ceramic or has no value
    fn of(cx: &Ctx, bead: PartId) -> Option<Filter> {
        let edge = cx
            .conduction()
            .edges
            .iter()
            .find(|e| e.part == bead && e.element == Element::Ferrite)?;
        let made = |net: NetId| cx.power_tree().made_by(net);
        let (converter, source, load) = match (made(edge.a), made(edge.b)) {
            (Some(c), None) => (c, edge.a, edge.b),
            (None, Some(c)) => (c, edge.b, edge.a),
            _ => return None,
        };
        if !switches(converter) {
            return None;
        }
        let nets = joined(cx, load, 0.0, false);
        if nets.contains(&source) {
            return None;
        }
        let caps = grounded(cx, &nets);
        let mut farads = 0.0;
        for cap in &caps {
            if cx.passive_tech().get(*cap)?.technology() != Some(Technology::Mlcc) {
                return None;
            }
            farads += cx.values().get(*cap).value?;
        }
        if damped(cx, edge, &nets, farads) {
            return None;
        }
        let passive = cx.passive_tech().get(bead)?;
        let (stated, henries, impedance) = match passive.best(PassiveParam::Inductance) {
            Some(stated) => (stated, stated.value().number()?, None),
            None => {
                let stated = passive.best(PassiveParam::Impedance)?;
                let ohms = stated.value().number()?;
                (stated, ohms / (TAU * IMPEDANCE_AT), Some(ohms))
            }
        };
        (farads > 0.0 && henries > 0.0).then_some(Filter {
            converter: converter.part,
            bead,
            source,
            load,
            caps,
            farads,
            henries,
            impedance,
            stated: stated.fact.source.clone(),
        })
    }
}

/// The capacitors from any of the nets to ground
fn grounded(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    let mut out = BTreeSet::new();
    for net in nets {
        for edge in cx.conduction().edges_at(*net) {
            if matches!(edge.element, Element::Capacitor(_)) && cx.power().is_ground(edge.far(*net))
            {
                out.insert(edge.part);
            }
        }
    }
    out
}

/// Whether a resistor across the bead, or a small one in series with a capacitor on the load side, damps the filter. The
/// capacitor needs at least the `farads` of the others: through a smaller one the resistor sees little of the ringing.
fn damped(cx: &Ctx, bead: &Edge, load: &BTreeSet<NetId>, farads: f64) -> bool {
    let damping_max = cx.param(&META, "damping_max");
    load.iter().any(|net| {
        cx.conduction().edges_at(*net).any(|e| {
            let far = e.far(*net);
            let Element::Resistor(ohms) = e.element else {
                return false;
            };
            let across = far == bead.a || far == bead.b;
            let in_series = ohms.is_none_or(|r| r > 0.0 && r <= damping_max)
                && !cx.power().is_ground(far)
                && is_as_large(cx, &grounded(cx, &BTreeSet::from([far])), farads);
            across || in_series
        })
    })
}

/// Whether there are capacitors and they add up to `farads`; one of unknown value may
fn is_as_large(cx: &Ctx, caps: &BTreeSet<PartId>, farads: f64) -> bool {
    let sum: Option<f64> = caps.iter().map(|c| cx.values().get(*c).value).sum();
    !caps.is_empty() && sum.is_none_or(|sum| sum >= farads * (1.0 - SAME_REL))
}

/// Where the bead and the capacitors resonate: from its full inductance to what a DC current leaves of it
struct Resonance {
    low: f64,
    high: f64,
}

impl Resonance {
    fn of(cx: &Ctx, filter: &Filter) -> Resonance {
        let at = |henries: f64| 1.0 / (TAU * (henries * filter.farads).sqrt());
        let left = cx
            .param(&META, "inductance_left")
            .clamp(f64::MIN_POSITIVE, 1.0);
        Resonance {
            low: at(filter.henries),
            high: at(filter.henries * left),
        }
    }

    /// The most that the filter amplifies a frequency, wherever in its range the resonance is
    fn gain(&self, hertz: f64) -> f64 {
        if (self.low..=self.high).contains(&hertz) {
            return f64::INFINITY;
        }
        let with = |resonance: f64| 1.0 / (1.0 - (hertz / resonance).powi(2)).abs();
        with(self.low).max(with(self.high))
    }
}

fn finding(cx: &Ctx, filter: &Filter, resonance: &Resonance, frequency: &Frequency) -> Finding {
    let b = cx.board();
    let name = &b.part(filter.bead).designator;
    let who = &b.part(filter.converter).designator;
    let load = &b.net(filter.load).name;
    let hertz = |f: f64| about(f, Unit::Hertz);
    let caps = designators(cx, filter.caps.iter().copied());
    let left = cx.param(&META, "inductance_left");
    let mut f = cx
        .finding(&META)
        .part(filter.bead)
        .net(filter.load)
        .related_parts(filter.caps.iter().copied())
        .related_parts([filter.converter])
        .related_nets([filter.source])
        // DEC-4 names both rails
        .covers([
            Subject::Part(cx.board_id, filter.bead),
            Subject::Net(cx.board_id, filter.source),
            Subject::Net(cx.board_id, filter.load),
        ])
        .message(format!(
            "{name} resonates with the ceramic {caps} on {load} between {} and {}, by its DC current, and nothing damps it: the ripple of {who} at {} gets larger on {load} than on {}",
            hertz(resonance.low),
            hertz(resonance.high),
            hertz(frequency.hertz),
            b.net(filter.source).name,
        ));
    f = match filter.impedance {
        Some(ohms) => f
            .fact(
                format!("{name} impedance at 100 MHz"),
                format_si(ohms, Unit::Ohm),
                filter.stated.clone(),
            )
            .fact(
                format!("{name} inductance"),
                about(filter.henries, Unit::Henry),
                Provenance::Assumed {
                    rule: "the impedance at 100 MHz is all inductive".to_owned(),
                },
            ),
        None => f.fact(
            format!("{name} inductance"),
            about(filter.henries, Unit::Henry),
            filter.stated.clone(),
        ),
    };
    f = f
        .fact(
            "inductance left with a DC current",
            format!("{left}×"),
            assumed(cx, &META, "inductance_left"),
        )
        .fact(
            format!("capacitance on {load}"),
            format_si(filter.farads, Unit::Farad),
            Provenance::Derived {
                rule: format!("{caps} together"),
            },
        )
        .input("inductance", filter.henries)
        .input("capacitance", filter.farads)
        .input("inductance_left", left);
    frequency
        .state(cx, filter.converter, f)
        .fix("a capacitor with some series resistance beside the ceramic ones (or a small resistor in series with one of several times their value), or so much more capacitance that the resonance is far below the converter's frequency")
        .build()
}

inventory::submit!(Registered(&Pas35));

#[cfg(test)]
mod tests {
    #[test]
    fn undamped_beads() {
        // FB1 resonates with 100 nF at the converter's 2.2 MHz, FB7 too: 1 Ω in series with 1 nF damps nothing. Right: FB2 (10 µF beside it: far below), FB3 (a
        // tantalum), FB4 (1 Ω in series with 10 µF), FB5 (a resistor across the bead), FB6 (nothing says what the
        // capacitor is)
        let found = crate::testing::fingerprints(&super::Pas35, "pas-35_undamped_beads");
        assert_eq!(
            found,
            ["PAS-35:net +3V3_A|part FB1", "PAS-35:net +3V3_G|part FB7"],
            "{found:?}"
        );
    }

    /// One bead, one finding: DEC-4's caution about FB1 and FB7 goes into this check's
    #[test]
    fn folds_in_dec_4() {
        let schematic = "pas-35_undamped_beads";
        let opts = crate::RunOptions {
            only: vec!["PAS-35".to_owned(), "DEC-4".to_owned()],
            ..crate::testing::with_project(schematic)
        };
        let report = crate::run(&crate::testing::design(schematic), &opts).unwrap();
        for bead in ["FB1", "FB7"] {
            let on: Vec<_> = report
                .findings
                .iter()
                .filter(|f| f.subjects.iter().any(|s| s.name == bead))
                .map(|f| (f.check.as_str(), &f.also[..]))
                .collect();
            assert_eq!(on, [("PAS-35", &["DEC-4".to_owned()][..])], "{bead}");
        }
    }
}
