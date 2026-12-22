//! `RATE-13` Diode current or reverse voltage

use super::diode_source::{
    Channels, Toward, Worst, about, behind, drops_nothing, is_tvs, no_active_part, rail_facts,
    rating, same_rail,
};
use super::rate_11_supply::part_number;
use crate::component::SAME_REL;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::SourceKind;
use erc_analysis::graph::net_pins;
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Rate13;

static META: CheckMeta = CheckMeta {
    id: "RATE-13",
    category: "RATE",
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
    ],
    overlaps: &[],
    params: &[Param {
        name: "side_current",
        default: 0.1,
        unit: "",
        doc: "the most a resistor beside the diode may take of a net's current, as a fraction, for the diode to count as carrying all of it",
        choices: &[],
    }],
};

/// The derating key of the reverse voltage rating
const DERATING: &str = "diode_vr";

impl Check for Rate13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each diode with ratings in the part database, LEDs, zeners and TVSs left out: the reverse voltage its rails put
    /// on it, times the derating factor, against its rating, and the current the project states for a net whose
    /// whole current goes through it, against its forward current rating
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut reverse = Worst::default();
        let mut forward = Worst::default();
        for diode in &cx.conduction().edges {
            let class = cx.classes().get(diode.part);
            if diode.element != Element::Diode || class.is_led() || is_tvs(cx, diode.part) {
                continue;
            }
            if let Some((share, finding)) = judge_reverse(cx, diode) {
                reverse.add(diode.part, share, finding);
            }
            if let Some((share, finding)) = judge_forward(cx, diode) {
                forward.add(diode.part, share, finding);
            }
        }
        let mut out = reverse.findings();
        out.extend(forward.findings());
        out
    }
}

/// The reverse voltage a diode has to hold
struct Blocked {
    volts: f64,
    /// The net the finding is on
    net: NetId,
    /// The rails it comes from
    rails: Vec<(NetId, Toward)>,
    how: String,
}

fn judge_reverse(cx: &Ctx, diode: &Edge) -> Option<(f64, Finding)> {
    let limit = rating(cx, diode.part, "reverse_voltage_max")?;
    let factor = cx
        .derating()
        .get(DERATING)
        .expect("diode_vr is a derating key");
    let blocked = [at_cathode(cx, diode), at_input(cx, diode)]
        .into_iter()
        .flatten()
        .max_by(|a, b| a.volts.total_cmp(&b.volts))?;
    if blocked.volts * factor <= limit.value * (1.0 + SAME_REL) {
        return None;
    }
    let volts = |v: f64| format_si(v, Unit::Volt);
    let reference = &cx.board().part(diode.part).designator;
    let head = format!(
        "{reference} ({}) blocks {} {}",
        part_number(cx, diode.part),
        about(blocked.volts, Unit::Volt),
        blocked.how
    );
    let message = if blocked.volts > limit.value * (1.0 + SAME_REL) {
        format!(
            "{head}, above its reverse voltage rating of {}",
            volts(limit.value)
        )
    } else {
        format!(
            "{head}: its reverse voltage rating of {} is below {factor} times that",
            volts(limit.value)
        )
    };
    let finding = cx
        .finding(&META)
        .part(diode.part)
        .net(blocked.net)
        .related_nets(blocked.rails.iter().map(|(n, _)| *n))
        .message(message);
    let finding = rail_facts(cx, finding, blocked.rails)
        .fact(
            "reverse voltage rating",
            format!("{} ({})", volts(limit.value), limit.doc),
            limit.source,
        )
        .fact("derating.diode_vr", factor, cx.derating().source(DERATING))
        .input(format!("{reference}.reverse_voltage_max"), limit.value)
        .input("derating.diode_vr", factor)
        .fix("a diode with a higher reverse voltage rating")
        .build();
    Some((blocked.volts / limit.value, finding))
}

/// What the cathode's rail puts on the diode while the anode is at 0 V, or at its own negative rail: a rail that is
/// off, a switch to ground, a signal that is low
fn at_cathode(cx: &Ctx, diode: &Edge) -> Option<Blocked> {
    let b = cx.board();
    if shares_with_another(cx, diode) {
        return None;
    }
    let (rail, high) = if let Some(input) = switched_input(cx, diode.b) {
        (input, cx.power_tree().volts_max(input)?)
    } else {
        highest_at(cx, diode)?
    };
    let anode = if cx.power().is_ground(diode.a) {
        0.0
    } else {
        cx.power_tree()
            .voltage(diode.a)
            .map_or(0.0, |v| v.value.0.min.min(0.0))
    };
    let volts = high - anode;
    if volts <= 0.0 {
        return None;
    }
    let mut rails = vec![(rail, Toward::High)];
    let mut how = format!("from {}", b.net(rail).name);
    if anode < 0.0 {
        rails.push((diode.a, Toward::Low));
        how = format!("between {} and {}", b.net(rail).name, b.net(diode.a).name);
    }
    Some(Blocked {
        volts,
        net: diode.b,
        rails,
        how,
    })
}

/// The highest rail behind the cathode, through resistors or through another diode into it, with the voltage it puts
/// there
fn highest_at(cx: &Ctx, diode: &Edge) -> Option<(NetId, f64)> {
    if let Some(network) = behind(cx, diode, diode.b, Toward::High, Channels::Open) {
        let rail = network
            .rails
            .iter()
            .copied()
            .max_by(|a, b| highest(cx, *a).total_cmp(&highest(cx, *b)))?;
        return Some((rail, network.volts));
    }
    if cx.power().is_power_net(diode.b) && !cx.feeds().sources_on(diode.b).is_empty() {
        return None;
    }
    cx.conduction()
        .edges_at(diode.b)
        .filter(|e| *e != diode && e.element == Element::Diode && e.b == diode.b)
        .filter_map(|e| Some((e.a, cx.power_tree().volts_max(e.a)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The highest voltage of a rail, 0 V for a ground
fn highest(cx: &Ctx, rail: NetId) -> f64 {
    cx.power_tree().volts_max(rail).unwrap_or(0.0)
}

/// The input rail of the converter that switches `net` between that rail and ground
fn switched_input(cx: &Ctx, net: NetId) -> Option<NetId> {
    cx.power_tree()
        .converters
        .iter()
        .find(|c| {
            c.switch_node == Some(net)
                && matches!(
                    c.kind,
                    ConverterKind::Buck | ConverterKind::BuckBoost | ConverterKind::Switching
                )
        })?
        .power_input
}

/// Whether the anode is on the cathode of another diode and on nothing else that could hold it, so that the two share
/// the reverse voltage
fn shares_with_another(cx: &Ctx, diode: &Edge) -> bool {
    let b = cx.board();
    if cx.power().is_power_net(diode.a) {
        return false;
    }
    let in_series: BTreeSet<_> = cx
        .conduction()
        .edges_at(diode.a)
        .filter(|e| *e != diode && e.element == Element::Diode && e.b == diode.a)
        .map(|e| e.part)
        .collect();
    !in_series.is_empty()
        && net_pins(b, diode.a)
            .map(|p| b.pin(p).part)
            .filter(|p| cx.fitted(*p) && *p != diode.part && !in_series.contains(p))
            .all(|p| {
                let class = cx.classes().get(p);
                class.is_capacitor() || class == PartClass::TestPoint
            })
}

/// What a diode in series with power from outside the board blocks when that power is connected the wrong way round
fn at_input(cx: &Ctx, diode: &Edge) -> Option<Blocked> {
    let volts = cx
        .power_tree()
        .volts_max(diode.a)
        .filter(|v| *v > 0.0 && !cx.power().is_ground(diode.a))?;
    let kinds: BTreeSet<bool> = same_rail(cx, diode.a)
        .iter()
        .flat_map(|n| cx.feeds().sources_on(*n))
        .map(|s| matches!(s.kind, SourceKind::Connector | SourceKind::Battery))
        .collect();
    // Only sources from outside: a rail made on the board is handed out, never reversed
    if kinds != BTreeSet::from([true]) || cx.power_tree().volts(diode.b).is_some() {
        return None;
    }
    Some(Blocked {
        volts,
        net: diode.a,
        rails: vec![(diode.a, Toward::High)],
        how: format!(
            "when {} is connected the wrong way round",
            cx.board().net(diode.a).name
        ),
    })
}

fn judge_forward(cx: &Ctx, diode: &Edge) -> Option<(f64, Finding)> {
    let limit = rating(cx, diode.part, "forward_current_max")?;
    let (net, amperes, source) = [into_diode(cx, diode), out_of_diode(cx, diode)]
        .into_iter()
        .flatten()
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if amperes <= limit.value * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let reference = &b.part(diode.part).designator;
    let name = &b.net(net).name;
    let shown = |v: f64| format_si(v, Unit::Ampere);
    let finding = cx
        .finding(&META)
        .part(diode.part)
        .net(net)
        // Beside a finding on the reverse voltage of the same diode and net
        .key("current")
        .message(format!(
            "{reference} ({}) carries the whole {} of {name}, above its forward current rating of {}",
            part_number(cx, diode.part),
            shown(amperes),
            shown(limit.value)
        ))
        .fact(format!("{name} current"), shown(amperes), source)
        .fact(
            "forward current rating",
            format!("{} ({})", shown(limit.value), limit.doc),
            limit.source,
        )
        .input(format!("{name} current"), amperes)
        .input(format!("{reference}.forward_current_max"), limit.value)
        .fix("a diode rated for the current, or an ideal-diode controller with a MOSFET")
        .build();
    Some((amperes / limit.value, finding))
}

/// The largest current the project states for one of `nets`
fn stated_current(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<(NetId, f64, Provenance)> {
    let (net, amperes) = nets
        .iter()
        .filter_map(|n| Some((*n, cx.project_net(*n)?.current?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let source = Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: format!("nets.{}.current", toml_key(&cx.board().net(net).name)),
    };
    Some((net, amperes, source))
}

/// The current of the net at the anode, when all of it leaves through the diode: nothing else on the net takes any
fn into_diode(cx: &Ctx, diode: &Edge) -> Option<(NetId, f64, Provenance)> {
    let nets = same_rail(cx, diode.a);
    let stated = stated_current(cx, &nets)?;
    // A second connector may take the current on
    let outside: BTreeSet<_> = nets
        .iter()
        .flat_map(|n| cx.feeds().sources_on(*n))
        .map(|s| s.part)
        .collect();
    if outside.len() > 1 {
        return None;
    }
    let only_way = nets.iter().all(|n| {
        no_active_part(cx, *n)
            && ways(cx, *n, diode, &nets).all(|e| takes_little(cx, e, *n, stated.1))
    });
    only_way.then_some(stated)
}

/// The current of the net at the cathode, when every way into it is a diode of its own: with the other supplies off,
/// this one carries it all
fn out_of_diode(cx: &Ctx, diode: &Edge) -> Option<(NetId, f64, Provenance)> {
    if cx.power().is_ground(diode.b) {
        return None;
    }
    let nets = same_rail(cx, diode.b);
    let stated = stated_current(cx, &nets)?;
    let anode = same_rail(cx, diode.a);
    let only_diodes = nets.iter().all(|n| {
        cx.feeds().sources_on(*n).is_empty()
            && ways(cx, *n, diode, &nets).all(|e| match e.element {
                Element::Diode if e.b == *n => !anode.contains(&e.a),
                Element::Diode | Element::Zener => true,
                // Feeds the net from a rail only
                Element::Resistor(_) if !cx.power().is_rail(e.far(*n)) => true,
                _ => takes_little(cx, e, *n, stated.1),
            })
    });
    only_diodes.then_some(stated)
}

/// The channels at `net` other than the diode's, those inside its rail and those that pass no steady current
fn ways<'c>(
    cx: &'c Ctx,
    net: NetId,
    diode: &'c Edge,
    rail: &'c BTreeSet<NetId>,
) -> impl Iterator<Item = &'c Edge> {
    cx.conduction().edges_at(net).filter(move |e| {
        *e != diode
            && !(drops_nothing(e) && rail.contains(&e.far(net)))
            && !matches!(e.element, Element::Capacitor(_) | Element::Clamp)
    })
}

/// Whether a channel is a zener or TVS to ground, or a resistor too large to matter beside `amperes`
fn takes_little(cx: &Ctx, edge: &Edge, net: NetId, amperes: f64) -> bool {
    match edge.element {
        Element::Zener => cx.power().is_ground(edge.a),
        Element::Resistor(Some(ohms)) => cx
            .power_tree()
            .volts_max(net)
            .is_some_and(|volts| volts <= cx.param(&META, "side_current") * amperes * ohms),
        _ => false,
    }
}

inventory::submit!(Registered(&Rate13));

#[cfg(test)]
mod tests {
    use super::Rate13;
    use crate::testing::{fingerprints_with, with_project};

    #[test]
    fn diodes_beyond_their_ratings() {
        // D1 30 V across an inductive load on +28V; D3 30 V in series with a 36 V input; D5 and D6 30 mA into +VSYS, 500 mA
        // in the project file; D9 carries the 400 mA of +5V_AUX. Right or not judged: D2 (60 V), D4 (30 V on +5V), D7 (no
        // part data), D8 (+5V_IO also feeds an IC)
        let name = "rate-13_diode_ratings";
        let found = fingerprints_with(&Rate13, name, &with_project(name));
        assert_eq!(
            found,
            [
                "RATE-13:net +28V|part D1",
                "RATE-13:net +36V_IN|part D3",
                "RATE-13:net +5V_AUX|part D9",
                "RATE-13:net +VSYS|part D5",
                "RATE-13:net +VSYS|part D6"
            ],
            "{found:?}"
        );
    }
}
