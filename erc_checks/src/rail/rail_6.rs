//! `RAIL-6` Current-limit resistor against the datasheet's range, the current the project states and the contacts
//! that the limit protects

use crate::conn::conn_12_rating::connector_fact;
use crate::drv::drv_21_rest::Network;
use crate::finding::FindingBuilder;
use crate::losses::{Stated, about, datasheet, output_current, rail_of};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::Link;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{CurrentLimit, Figure, LimitSense, ResistorCurrent};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Rail6;

static META: CheckMeta = CheckMeta {
    id: "RAIL-6",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_shunt",
        default: 1.0,
        unit: "ohm",
        doc: "a resistor below this between the two sense inputs is the sense resistor",
        choices: &[],
    }],
};

/// Two values closer than this, relative, are the same
const SAME_REL: f64 = 1e-6;

impl Check for Rail6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts whose data gives the formula of a current limit, with a resistor of known value on the limit pin:
    /// first the setting against the datasheet's range, then the limit against the current stated for the output,
    /// then against the contacts of the connectors it feeds
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter_map(|part| {
                let formula = cx.part_data().get(part)?.data.current_limit.as_ref()?;
                let limit = Limit::of(cx, part, formula)?;
                limit
                    .out_of_range(cx)
                    .or_else(|| limit.trips(cx))
                    .or_else(|| limit.protects_nothing(cx))
            })
            .collect()
    }
}

/// The current limit that a resistor sets
struct Limit<'c> {
    part: PartId,
    formula: &'c CurrentLimit,
    pin: PinId,
    /// From the limit pin to ground
    ohms: f64,
    resistors: BTreeSet<PartId>,
    sense: Option<Shunt>,
    output: NetId,
}

/// The sense resistor on the board, several in parallel together
struct Shunt {
    parts: BTreeSet<PartId>,
    ohms: f64,
    /// How much lower it is than the one of the formula
    raises: f64,
}

impl<'c> Limit<'c> {
    /// `None` when the resistor or the sense resistor is missing, has no value or is switched
    fn of(cx: &Ctx, part: PartId, formula: &'c CurrentLimit) -> Option<Limit<'c>> {
        let b = cx.board();
        let [pin] = named_pins(cx.view(), part, std::slice::from_ref(&formula.pin))[..] else {
            return None;
        };
        let (ohms, resistors) = to_ground(cx, pin)?;
        let sense = match &formula.sense {
            Some(sense) => Some(Shunt::of(cx, part, sense)?),
            None => None,
        };
        let outputs: BTreeSet<NetId> =
            named_pins(cx.view(), part, std::slice::from_ref(&formula.output))
                .into_iter()
                .filter_map(|p| b.pin(p).net)
                .collect();
        let mut outputs = outputs.into_iter();
        let (Some(output), None) = (outputs.next(), outputs.next()) else {
            return None;
        };
        Some(Limit {
            part,
            formula,
            pin,
            ohms,
            resistors,
            sense,
            output,
        })
    }

    /// What a formula gives with the resistors on the board
    fn amps(&self, formula: &ResistorCurrent) -> f64 {
        formula.amps(self.ohms) * self.sense.as_ref().map_or(1.0, |s| s.raises)
    }

    fn typical(&self) -> f64 {
        self.amps(&self.formula.typ)
    }

    /// The resistor, or the limit it sets with the sense resistor of the formula, outside what the datasheet allows
    fn out_of_range(&self, cx: &Ctx) -> Option<Finding> {
        let setting = self.formula.typ.amps(self.ohms);
        let (what, value, unit, figure) = [
            ("a resistor", self.ohms, Unit::Ohm, &self.formula.resistor),
            ("a limit", setting, Unit::Ampere, &self.formula.range),
        ]
        .into_iter()
        .find_map(|(what, value, unit, figure)| {
            let figure = figure.as_ref()?;
            outside(value, figure).then_some((what, value, unit, figure))
        })?;
        let asked = match (figure.min, figure.max) {
            (Some(min), Some(max)) => format!("from {} to {}", about(min, unit), about(max, unit)),
            (Some(min), None) => format!("of {} or more", about(min, unit)),
            (None, Some(max)) => format!("of {} or less", about(max, unit)),
            (None, None) => return None,
        };
        let who = &cx.board().part(self.part).designator;
        let gives = if unit == Unit::Ohm {
            format!("is {}", about(value, unit))
        } else {
            let at = self.formula.sense.as_ref().map_or_else(String::new, |s| {
                format!(" with a sense resistor of {}", about(s.ohms, Unit::Ohm))
            });
            format!("sets {}{at}", about(value, unit))
        };
        Some(
            self.start(cx)
                .message(format!(
                    "{} at {} of {who} {gives}: the datasheet allows {what} {asked}",
                    designators(cx, self.resistors.iter().copied()),
                    cx.board().pin(self.pin).name,
                ))
                .fact(
                    format!("{who} allowed range"),
                    asked.clone(),
                    datasheet(figure),
                )
                .input("allowed", &asked)
                .fix("a resistor within the range; for a limit outside it, another sense resistor or another part")
                .build(),
        )
    }

    /// The lowest limit below the current that the project states for the output
    fn trips(&self, cx: &Ctx) -> Option<Finding> {
        let stated: Stated = output_current(cx, self.part, self.output)?;
        let (word, least) = match &self.formula.min {
            Some(min) => ("as little as", self.amps(min)),
            None => ("typically", self.typical()),
        };
        if least >= stated.amperes * (1.0 - SAME_REL) {
            return None;
        }
        let who = &cx.board().part(self.part).designator;
        let f = self.start(cx).message(format!(
            "{} at {} of {who} limits the current to {word} {}, less than the {}: the switch limits or turns off under its normal load",
            designators(cx, self.resistors.iter().copied()),
            cx.board().pin(self.pin).name,
            about(least, Unit::Ampere),
            stated.describe(cx),
        ));
        Some(
            stated
                .state(cx, f)
                .fix("a smaller resistor on the limit pin, by the formula of the datasheet")
                .build(),
        )
    }

    /// The highest limit above what the contacts of a connector behind the switch carry together
    fn protects_nothing(&self, cx: &Ctx) -> Option<Finding> {
        let b = cx.board();
        let rail = rail_of(cx, self.output, None);
        let (word, most) = match &self.formula.max {
            Some(max) => ("up to", self.amps(max)),
            None => ("typically", self.typical()),
        };
        let connectors: BTreeSet<PartId> = rail
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .map(|pin| b.pin(pin).part)
            .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_connector())
            .collect();
        let (connector, contacts, each) = connectors.into_iter().find_map(|part| {
            let facts = cx.config().connectors.get(&b.part(part).designator)?;
            let each = facts.contact_current?;
            let on_rail = |pin: &&PinId| b.pin(**pin).net.is_some_and(|n| rail.contains(&n));
            let contacts = b.part(part).pins.iter().filter(on_rail).count();
            let carries = each * contacts as f64;
            (most > carries * (1.0 + SAME_REL)).then_some((part, contacts, each))
        })?;
        let who = &b.part(self.part).designator;
        let plug = &b.part(connector).designator;
        let rated = about(each, Unit::Ampere);
        let share = if contacts == 1 {
            format!("the one contact of {plug} on this supply is rated for {rated}")
        } else {
            format!("the {contacts} contacts of {plug} on this supply are rated for {rated} each")
        };
        Some(
            self.start(cx)
                .related_parts([connector])
                .message(format!(
                    "{} at {} of {who} limits the current to {word} {}, and {share}: an overload that the switch allows overheats them",
                    designators(cx, self.resistors.iter().copied()),
                    b.pin(self.pin).name,
                    about(most, Unit::Ampere),
                ))
                .fact(
                    format!("{plug} contact rating"),
                    rated,
                    connector_fact(cx, connector, "contact_current"),
                )
                .input(format!("{plug}.contact_current"), each)
                .input(format!("{plug} contacts"), contacts)
                .fix("a larger resistor on the limit pin, by the formula of the datasheet, or more contacts for the supply")
                .build(),
        )
    }

    /// A finding with the limit and what sets it
    fn start<'b, 'a>(&self, cx: &'b Ctx<'a>) -> FindingBuilder<'b, 'a> {
        let who = &cx.board().part(self.part).designator;
        let mut f = cx
            .finding(&META)
            .part(self.part)
            .parts(self.resistors.iter().copied())
            .related_pins([self.pin])
            .related_nets([self.output])
            .fact(
                format!("{who} current limit"),
                format!(
                    "{} typical with {}",
                    about(self.typical(), Unit::Ampere),
                    about(self.ohms, Unit::Ohm)
                ),
                Provenance::Datasheet {
                    doc: self.formula.doc.clone(),
                },
            )
            .input("limit resistor", self.ohms)
            .input("limit", format!("{:.4}", self.typical()));
        if let Some(sense) = &self.sense {
            f = f
                .related_parts(sense.parts.iter().copied())
                .fact(
                    format!("{who} sense resistor"),
                    about(sense.ohms, Unit::Ohm),
                    Provenance::Derived {
                        rule: "the resistor between the two sense inputs".to_owned(),
                    },
                )
                .input("sense resistor", sense.ohms);
        }
        f
    }
}

fn outside(value: f64, figure: &Figure) -> bool {
    figure.min.is_some_and(|min| value < min * (1.0 - SAME_REL))
        || figure.max.is_some_and(|max| value > max * (1.0 + SAME_REL))
}

/// The resistance from a limit pin to ground with its resistors. `None` when anything but resistors, capacitors and
/// test points is on the way, such as a switch between two limits.
fn to_ground(cx: &Ctx, pin: PinId) -> Option<(f64, BTreeSet<PartId>)> {
    let b = cx.board();
    let network = Network::around(cx, b.pin(pin).net?, None, |p| p == pin)?;
    let fixed = network.nets().iter().all(|net| {
        net_pins(b, *net).filter(|p| *p != pin).all(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            !cx.fitted(part)
                || class.is_resistor()
                || class.is_capacitor()
                || matches!(class, PartClass::TestPoint | PartClass::NetTie)
        })
    });
    let ends = network.power_nets(cx);
    let grounded = !ends.is_empty() && ends.iter().all(|net| cx.power().is_ground(*net));
    let resistors: BTreeSet<PartId> = network.resistors().collect();
    if !fixed || !grounded || resistors.is_empty() {
        return None;
    }
    let ohms = network.rest(cx)?.ohms;
    (ohms > 0.0).then_some((ohms, resistors))
}

impl Shunt {
    /// The resistors between the two sense inputs; `None` without one, as when both inputs are tied together to turn
    /// the limit off
    fn of(cx: &Ctx, part: PartId, sense: &LimitSense) -> Option<Shunt> {
        let ends = sense.pins.each_ref().map(|name| {
            let pins = named_pins(cx.view(), part, std::slice::from_ref(name));
            let nets = pins.into_iter().filter_map(|p| cx.board().pin(p).net);
            let joined = cx.feeds().region(nets, &|l: &Link| l.transparent());
            joined.into_keys().collect::<BTreeSet<NetId>>()
        });
        if !ends[0].is_disjoint(&ends[1]) {
            return None;
        }
        let most = cx.param(&META, "max_shunt");
        let mut parts = BTreeSet::new();
        let mut siemens = 0.0;
        for net in &ends[0] {
            for edge in cx.conduction().edges_at(*net) {
                if !ends[1].contains(&edge.far(*net)) {
                    continue;
                }
                if let Element::Resistor(value) = edge.element {
                    let ohms = value.filter(|r| *r > 0.0)?;
                    if ohms < most && parts.insert(edge.part) {
                        siemens += 1.0 / ohms;
                    }
                }
            }
        }
        let ohms = 1.0 / siemens;
        (!parts.is_empty()).then(|| Shunt {
            parts,
            ohms,
            raises: sense.ohms / ohms,
        })
    }
}

inventory::submit!(Registered(&Rail6));

#[cfg(test)]
mod tests {
    #[test]
    fn current_limit_resistors() {
        // U2 0.43 A at least for 600 mA; U3 8.2 kΩ, below 10 kΩ; U4 1.9 A at most into one contact for 1 A; U6 11 A by
        // the formula, above 6 A. Right or not judged: U1 (33.2 kΩ, 500 mA), U5 (3.4 A for 3 A), U7 (6.8 A for 6 A
        // with half the sense resistor), U8 (a switch between two limits)
        let found = crate::testing::fingerprints(&super::Rail6, "rail-6_current_limit");
        assert_eq!(
            found,
            [
                "RAIL-6:part R2|part U2",
                "RAIL-6:part R3|part U3",
                "RAIL-6:part R4|part U4",
                "RAIL-6:part R6|part U6",
            ],
            "{found:?}"
        );
    }
}
