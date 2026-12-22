//! `DRV-21` MOSFET gate held near its threshold in a steady state

use super::drv_1::too_low;
use super::drv_2::never_off;
use super::drv_21_rest::Network;
use super::drv_gate::{Fet, GateDrive, Rated, SAME_VOLTS, fet, gate_drives, rated, volts};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::Unit;
use erc_model::class::Channel;
use std::collections::BTreeSet;

pub struct Drv21;

static META: CheckMeta = CheckMeta {
    id: "DRV-21",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Mid,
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
        name: "threshold_margin",
        default: 0.1,
        unit: "V",
        doc: "how far below the minimum VGS(th) a gate has to rest to count as off, for the threshold's fall in the heat",
        choices: &[],
    }],
};

impl Check for Drv21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET with its source on a rail or ground whose gate is switched: the gate-source voltage that resistors
    /// alone leave it, with its buttons, switches and transistors open and with each of them closed, against the
    /// range of its threshold
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let drives = gate_drives(cx);
        let mut seen = BTreeSet::new();
        cx.conduction()
            .edges
            .iter()
            .filter_map(|e| fet(cx, e))
            .filter(|f| seen.insert((f.part, f.gate, f.source)))
            .filter(|f| !drives.iter().any(|d| reported(cx, f, d)))
            .filter_map(|f| judge(cx, &f))
            .collect()
    }
}

/// Whether `DRV-1` or `DRV-2` has a finding on the gate
fn reported(cx: &Ctx, fet: &Fet, drive: &GateDrive) -> bool {
    (drive.part, drive.gate, drive.source) == (fet.part, fet.gate, fet.source)
        && (too_low(cx, drive).is_some()
            || drive.channel == Channel::P && never_off(cx, drive).is_some())
}

/// A steady state that leaves the transistor between off and on
struct Held<'c> {
    /// The switch or transistor that is closed in it
    closed: Option<&'c Edge>,
    network: Network,
    /// Positive in the direction that turns the transistor on
    vgs: f64,
}

fn judge(cx: &Ctx, fet: &Fet) -> Option<Finding> {
    let rated = rated(cx, fet.part, "vgs_th")?;
    let (min, max) = (rated.figure.min?, rated.figure.max?);
    let source = volts(cx, fet.source)?.max;
    let open = Network::around(cx, fet.gate, None, |_| false)?;
    let controls = controls(cx, fet, &open);
    if controls.is_empty() && !driven(cx, &open) {
        return None;
    }
    let off = min - cx.param(&META, "threshold_margin");
    let held = std::iter::once(None)
        .chain(controls.into_iter().map(Some))
        .find_map(|closed| {
            let network = Network::around(cx, fet.gate, closed, |_| false)?;
            let above = network.rest(cx)?.volts - source;
            let vgs = match fet.channel {
                Channel::N => above,
                Channel::P => -above,
            };
            (vgs > SAME_VOLTS && vgs >= off && vgs < max).then_some(Held {
                closed,
                network,
                vgs,
            })
        })?;
    Some(finding(cx, fet, &held, &rated, (min, max)))
}

/// The switches and other transistors that change the gate's voltage
fn controls<'c>(cx: &'c Ctx, fet: &Fet, open: &Network) -> Vec<&'c Edge> {
    open.nets()
        .iter()
        .flat_map(|net| cx.conduction().edges_at(*net))
        .filter(|e| match e.element {
            Element::Switch => true,
            Element::Transistor { .. } => (e.part, e.a, e.b) != (fet.part, fet.drain, fet.source),
            _ => false,
        })
        .collect()
}

/// Whether an IC's output is on the network: the gate is there to be switched
fn driven(cx: &Ctx, open: &Network) -> bool {
    open.nets()
        .iter()
        .flat_map(|net| net_pins(cx.board(), *net))
        .any(|p| {
            let part = cx.board().pin(p).part;
            cx.fitted(part)
                && cx.classes().get(part).is_ic()
                && cx.pins().drive(p) != Some(Drive::Input)
        })
}

fn finding(cx: &Ctx, fet: &Fet, held: &Held, rated: &Rated, (min, max): (f64, f64)) -> Finding {
    let b = cx.board();
    let name = &b.part(fet.part).designator;
    let volt = |v: f64| format_si(v, Unit::Volt);
    let state = match held.closed {
        None => "with nothing driving its gate".to_owned(),
        Some(edge) => {
            let control = &b.part(edge.part).designator;
            let how = if edge.element == Element::Switch {
                "closed"
            } else {
                "on"
            };
            format!("with {control} {how}")
        }
    };
    let vgs = volt(held.vgs);
    let resistors: BTreeSet<_> = held.network.resistors().collect();
    let class = cx.classes().fact(fet.part);
    let mut f = cx
        .finding(&META)
        .part(fet.part)
        .net(fet.gate)
        .related_nets([fet.source, fet.drain])
        .related_parts(held.closed.map(|e| e.part))
        .related_parts(resistors.iter().copied())
        .message(format!(
            "{name} is neither off nor on {state}: its gate rests {vgs} from its source, and its threshold is {} to {}",
            volt(min),
            volt(max)
        ))
        .fact(
            format!("{name} type"),
            class.value.describe(),
            class.source.clone(),
        )
        .input(format!("{name}.vgs_rest"), &vgs);
    for part in resistors {
        let value = cx.values().get(part);
        if let (Some(ohms), Some(source)) = (value.value, &value.source) {
            f = f.fact(
                &b.part(part).designator,
                format_si(ohms, Unit::Ohm),
                source.clone(),
            );
        }
    }
    let mut rails = held.network.power_nets(cx);
    rails.insert(fet.source);
    for rail in rails {
        if let Some(v) = cx.power_tree().voltage(rail) {
            f = f.fact(
                format!("{} voltage", b.net(rail).name),
                volt(v.value.0.max),
                v.source.clone(),
            );
        }
    }
    let f = rated.fact(f, &format!("{name} VGS(th) min"), min);
    rated
        .fact(f, &format!("{name} VGS(th) max"), max)
        .fix("resistor values that leave the gate at its source, or well past the threshold, in every state")
        .build()
}

inventory::submit!(Registered(&Drv21));

#[cfg(test)]
mod tests {
    #[test]
    fn gates_near_the_threshold() {
        // SW1 leaves Q1 0.39 V through 10k against 75k, the divider R3 and R4 leaves Q2 0.89 V before the MCU
        // drives it. Right: Q3 (470k in place of 75k), Q4 (SW3 straight to ground), Q5 (pulled down), Q6 (a fixed
        // divider that nothing switches)
        let found = crate::testing::fingerprints(&super::Drv21, "drv-21_gate_near_threshold");
        assert_eq!(
            found,
            ["DRV-21:net /GATE1|part Q1", "DRV-21:net /GATE2|part Q2"],
            "{found:?}"
        );
    }
}
