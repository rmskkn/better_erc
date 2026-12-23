//! `ANA-19` DAC output into a load it cannot drive

use super::analog_path::{joined, series_ohms};
use super::connected;
use crate::lvl::level_links::Network;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ana19;

static META: CheckMeta = CheckMeta {
    id: "ANA-19",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "unbuffered_error",
        default: 0.05,
        unit: "",
        doc: "the share of its level that a DAC may lose into the load with its output buffer off, before the buffer is needed",
        choices: &[],
    }],
};

/// What is on a DAC's output
struct Load {
    /// The resistance to the rails and grounds; `None` with none
    ohms: Option<f64>,
    /// The resistors on the net
    resistors: Vec<PartId>,
    /// The capacitors from the net to a rail or ground, with their values
    capacitors: BTreeMap<PartId, f64>,
}

impl Check for Ana19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The DAC outputs of the parts with drive limits in the part data, against the resistance and the capacitance on
    /// them. A capacitance above the limit counts only with a load that needs the output buffer: without one the DAC
    /// runs with the buffer off, and any capacitor is fine.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let limited = ["dac_load_ohms", "dac_load_cap"]
                .iter()
                .any(|key| entry.data.figures.contains_key(*key));
            if !limited {
                continue;
            }
            for pin in &b.part(*part).pins {
                if let Some(used) = dac_output(cx, *pin) {
                    out.extend(overloaded(cx, *part, *pin, entry, used));
                }
            }
        }
        out
    }
}

/// What says that a pin is used as a DAC's output: its name or the function chosen in the schematic, else a net named
/// for a DAC on an MCU's pin that has one
fn dac_output(cx: &Ctx, pin: PinId) -> Option<Provenance> {
    if let Some(what) = cx.pins().get(pin).and_then(|p| p.what.as_ref())
        && what.value == PinUse::AnalogOutput
    {
        return Some(what.source.clone());
    }
    let has_dac = cx
        .mcu_pins()
        .pins
        .get(&pin)?
        .signals
        .iter()
        .any(|s| s.peripheral.starts_with("DAC") && s.signal.starts_with("OUT"));
    let b = cx.board();
    let name = &b.net(b.pin(pin).net?).name;
    let own_name = name.rsplit('/').next().unwrap_or(name);
    let named = own_name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| {
            word.trim_end_matches(|c: char| c.is_ascii_digit())
                .eq_ignore_ascii_case("DAC")
        });
    (has_dac && named).then(|| Provenance::Assumed {
        rule: "the DAC drives a net named for one".to_owned(),
    })
}

fn overloaded(
    cx: &Ctx,
    part: PartId,
    pin: PinId,
    entry: &PartEntry,
    used: Provenance,
) -> Option<Finding> {
    let b = cx.board();
    let net = connected(cx, Some(pin))?;
    let load = load(cx, net)?;
    let figures = &entry.data.figures;
    let too_low = figures.get("dac_load_ohms").and_then(|figure| {
        let (least, ohms) = (figure.min?, load.ohms?);
        (ohms < least).then_some((figure, least, ohms))
    });
    let total: f64 = load.capacitors.values().sum();
    let too_much = figures.get("dac_load_cap").and_then(|figure| {
        let most = figure.max?;
        (total > most && needs_buffer(cx, figures.get("dac_out_ohms"), load.ohms))
            .then_some((figure, most))
    });
    let ohms = |v: f64| format_si(v, Unit::Ohm);
    let farads = |v: f64| format_si(v, Unit::Farad);
    let mut says = Vec::new();
    if let Some((_, least, value)) = too_low {
        says.push(format!(
            "{} through {}, below the {} it drives at least",
            ohms(value),
            designators(cx, load.resistors.iter().copied()),
            ohms(least)
        ));
    }
    if let Some((_, most)) = too_much {
        says.push(format!(
            "{} of {}, above the {} its output is stable with",
            farads(total),
            designators(cx, load.capacitors.keys().copied()),
            farads(most)
        ));
    }
    if says.is_empty() {
        return None;
    }
    let who = &b.part(part).designator;
    let mut f = cx
        .finding(&META)
        .part(part)
        .pin(pin)
        .related_nets([net])
        .related_parts(load.resistors.iter().copied())
        .related_parts(load.capacitors.keys().copied())
        .message(format!(
            "the DAC output {} on {} drives {}",
            pin_list(cx, &[pin]),
            b.net(net).name,
            says.join(", and ")
        ))
        .fact(format!("{} use", b.pin_name(pin)), "DAC output", used)
        .input("load capacitance", total);
    if let Some((figure, least, value)) = too_low {
        f = f
            .fact(format!("{who} least DAC load"), ohms(least), read(figure))
            .input("load", value)
            .input("dac_load_ohms", least);
    }
    if let Some((figure, most)) = too_much {
        f = f
            .fact(
                format!("{who} most DAC load capacitance"),
                farads(most),
                read(figure),
            )
            .input("dac_load_cap", most);
    }
    Some(
        f.fix("an op-amp follower after the DAC, or a load of a higher resistance")
            .build(),
    )
}

fn read(figure: &Figure) -> Provenance {
    Provenance::Datasheet {
        doc: figure.doc.clone(),
    }
}

/// Whether the DAC has to run with its output buffer on: it has no other mode, or the load would take more than
/// `unbuffered_error` of the level behind the output resistance `unbuffered`
fn needs_buffer(cx: &Ctx, unbuffered: Option<&Figure>, load: Option<f64>) -> bool {
    let Some(resistance) = unbuffered.and_then(|f| f.max.or(f.typ)) else {
        return true;
    };
    load.is_some_and(|ohms| resistance / (resistance + ohms) > cx.param(&META, "unbuffered_error"))
}

/// The load on a net; `None` when the net is a rail or joined to one
fn load(cx: &Ctx, net: NetId) -> Option<Load> {
    let region = joined(cx, net, 0.0, true, &series_ohms);
    if region.keys().any(|n| cx.power().is_power_net(*n)) {
        return None;
    }
    let network = Network::around(cx, net)?;
    let ohms = network
        .level_with(cx, None, net, &|_| Some(0.0))
        .map(|(_, ohms)| ohms);
    let mut resistors = Vec::new();
    let mut capacitors = BTreeMap::new();
    for n in region.keys() {
        for edge in cx.conduction().edges_at(*n) {
            let far = edge.far(*n);
            match edge.element {
                Element::Resistor(_) if !region.contains_key(&far) => resistors.push(edge.part),
                Element::Capacitor(Some(farads)) if cx.power().is_power_net(far) => {
                    *capacitors.entry(edge.part).or_insert(0.0) += farads;
                }
                _ => {}
            }
        }
    }
    Some(Load {
        ohms,
        resistors,
        capacitors,
    })
}

inventory::submit!(Registered(&Ana19));

#[cfg(test)]
mod tests {
    #[test]
    fn loads_on_dac_outputs() {
        // U1 into 2 kΩ; U2 into 10 kΩ with 100 nF; U5 into 1 kΩ, known as a DAC by its net's name. Right: U3 into an
        // op-amp with 100 nF, U4 into 100 nF behind 10 kΩ, U6 with an LED's resistor on a pin used as a GPIO
        let found = crate::testing::fingerprints(&super::Ana19, "ana-19_dac_load");
        assert_eq!(
            found,
            [
                "ANA-19:part U1|pin U1.14",
                "ANA-19:part U2|pin U2.14",
                "ANA-19:part U5|pin U5.14"
            ],
            "{found:?}"
        );
    }
}
