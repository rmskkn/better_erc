//! `PAS-15` Polarized capacitor between two nets that can swap order

use crate::conn::protect::{Below, Bus, goes_below};
use crate::dec::dec_12::terminals;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::power_in_on;
use erc_analysis::power_states::OffWhile;
use erc_analysis::power_tree::Span;
use erc_analysis::value::format_si;
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Pas15;

static META: CheckMeta = CheckMeta {
    id: "PAS-15",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PowerStates,
        Need::Conduction,
    ],
    overlaps: &["DEC-12"],
    params: &[Param {
        name: "max_reverse",
        default: 1.0,
        unit: "V",
        doc: "the reverse voltage a polarized capacitor is let off with; tantalum types allow 10 % of the rated voltage and 1 V at most, for short moments",
        choices: &[],
    }],
};

/// A polarized capacitor and the nets of its terminals
#[derive(Clone, Copy)]
struct Cap {
    part: PartId,
    plus: NetId,
    minus: NetId,
}

/// Why the voltage across a capacitor turns round
enum Turns {
    /// The voltage of the `-` side goes above that of the `+` side, both over their ranges
    Ranges(Voltage, Voltage),
    /// The supply of the `+` side is off while that of the `-` side, of this voltage, is on
    Off(Box<Fact<OffWhile>>, Voltage),
    /// The `+` side is the line of a bus that goes below ground
    Bus(Bus, PinId),
}

/// The range of voltages of a net, and where it is from
#[derive(Clone)]
struct Voltage {
    span: Span,
    source: Provenance,
}

impl Voltage {
    fn is_range(&self) -> bool {
        self.span.max > self.span.min
    }

    fn shown(&self) -> String {
        if self.is_range() {
            format!(
                "{} to {}",
                format_si(self.span.min, Unit::Volt),
                format_si(self.span.max, Unit::Volt)
            )
        } else {
            format_si(self.span.max, Unit::Volt)
        }
    }
}

impl Check for Pas15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each polarized capacitor whose `+` side can be more than `max_reverse` below its `-` side: over the ranges of
    /// voltage the project states, while the supply of a `+` side with loads is off and that of the `-` side on, or on
    /// the line of a CAN, RS-485 or RS-232 bus against ground. A diode that holds the reverse voltage off is right.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let polarized = PartClass::Capacitor { polarized: true };
        cx.view()
            .fitted_components()
            .filter(|p| cx.classes().get(*p) == polarized)
            .filter_map(|part| {
                let (plus, minus) = terminals(cx, part)?;
                let cap = Cap {
                    part,
                    plus: b.pin(plus).net?,
                    minus: b.pin(minus).net?,
                };
                if cap.plus == cap.minus || held(cx, cap) {
                    return None;
                }
                Some(finding(cx, cap, &turns(cx, cap)?))
            })
            .collect()
    }
}

/// Whether a diode from the `-` side to the `+` side keeps the reverse voltage to its drop
fn held(cx: &Ctx, cap: Cap) -> bool {
    cx.conduction()
        .edges_at(cap.minus)
        .any(|e| e.element == Element::Diode && e.a == cap.minus && e.b == cap.plus)
}

fn turns(cx: &Ctx, cap: Cap) -> Option<Turns> {
    let limit = cx.param(&META, "max_reverse");
    let (plus, minus) = (voltage(cx, cap.plus), voltage(cx, cap.minus));
    let power = cx.power();
    let fixed = power.volts(cap.plus).zip(power.volts(cap.minus));
    if fixed.is_some_and(|(plus, minus)| plus < minus) {
        // DEC-12 reports it
        return None;
    }
    if let (Some(plus), Some(minus)) = (&plus, &minus)
        && minus.span.max - plus.span.min > limit
    {
        return Some(Turns::Ranges(plus.clone(), minus.clone()));
    }
    if power.is_ground(cap.minus) {
        let line = BTreeMap::from([(cap.plus, 0.0)]);
        return match goes_below(cx, &line)? {
            Below::Bus(bus, pin) => Some(Turns::Bus(bus, pin)),
            // Its range is within the limit
            Below::Stated(..) => None,
        };
    }
    if power_in_on(cx.view(), cap.plus).is_empty() {
        // Nothing pulls the net down: without its supply it floats, and no current reverses the capacitor
        return None;
    }
    let minus = minus.filter(|v| v.span.max > limit)?;
    let why = cx
        .power_states()
        .off_while(cap.plus, cap.minus)
        .filter(|why| !why.source.is_estimate())?;
    Some(Turns::Off(Box::new(why), minus))
}

/// The voltage of a net over its range; a ground is 0 V
fn voltage(cx: &Ctx, net: NetId) -> Option<Voltage> {
    if cx.power().is_ground(net) {
        return Some(Voltage {
            span: Span {
                min: 0.0,
                nominal: 0.0,
                max: 0.0,
            },
            source: Provenance::Derived {
                rule: "a ground is 0 V".into(),
            },
        });
    }
    let fact = cx.power_tree().voltage(net)?;
    Some(Voltage {
        span: fact.value.0,
        source: fact.source.clone(),
    })
}

fn finding(cx: &Ctx, cap: Cap, turns: &Turns) -> Finding {
    let b = cx.board();
    let name = &b.part(cap.part).designator;
    let (plus, minus) = (&b.net(cap.plus).name, &b.net(cap.minus).name);
    let f = cx
        .finding(&META)
        .part(cap.part)
        .related_nets([cap.plus, cap.minus]);
    let f = match turns {
        Turns::Ranges(on_plus, on_minus) => f
            .message(format!(
                "{name} is polarized and its voltage can turn round: + on {plus} ({}), - on {minus} ({}), up to {} in reverse",
                on_plus.shown(),
                on_minus.shown(),
                format_si(on_minus.span.max - on_plus.span.min, Unit::Volt),
            ))
            .fact("+ side", on_plus.shown(), on_plus.source.clone())
            .fact("- side", on_minus.shown(), on_minus.source.clone())
            .input("plus", on_plus.shown())
            .input("minus", on_minus.shown()),
        Turns::Off(why, on_minus) => f
            .message(format!(
                "{name} is polarized and takes {} in reverse while {plus} (+) is off and {minus} (-) is on: {plus} is off when {}",
                on_minus.shown(),
                why.value.reason(b),
            ))
            .related_parts(why.value.parts(b))
            .related_pins(why.value.pins())
            .fact("- side", on_minus.shown(), on_minus.source.clone())
            .fact(format!("{plus} off"), &why.value.state, why.source.clone())
            .input("minus", on_minus.shown()),
        Turns::Bus(bus, pin) => f
            .message(format!(
                "{name} is polarized and stands from {plus}, a line of {}, to ground: the line goes below ground, which reverses it",
                bus.name(),
            ))
            .related_pins([*pin])
            .input("bus", bus.name()),
    };
    f.fix("a ceramic, film or bipolar electrolytic capacitor, or two polarized ones back to back")
        .build()
}

inventory::submit!(Registered(&Pas15));

#[cfg(test)]
mod tests {
    #[test]
    fn capacitors_that_reverse() {
        // C1: a range on both sides of ground; C2: between two rails, the + one switched; C3: from a CAN line to
        // ground. Right: C4 (its - side is the switched one), C5 (a range above the other rail, and nothing that
        // pulls it down while J2 is unplugged), C6 (a ceramic one), C7 (a diode across it), C8 (fixed and reversed:
        // DEC-12)
        let found = crate::testing::fingerprints(&super::Pas15, "pas-15_capacitors_that_reverse");
        assert_eq!(
            found,
            ["PAS-15:part C1", "PAS-15:part C2", "PAS-15:part C3"],
            "{found:?}"
        );
    }
}
