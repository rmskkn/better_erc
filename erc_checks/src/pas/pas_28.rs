//! `PAS-28` NTC thermistor biased so its self-heating exceeds the measurement's accuracy

use super::pasres_volts::volts;
use crate::losses::{about, assumed};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::calc::drift::{ROOM, divided_power, ntc_celsius, ntc_ohms, self_heating};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::package::{CaseSize, Package};
use erc_analysis::value::format_si;
use erc_model::class::ThermistorKind;
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};

pub struct Pas28;

static META: CheckMeta = CheckMeta {
    id: "PAS-28",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "error_max",
            default: 0.5,
            unit: "K",
            doc: "how much warmer than its surroundings a thermistor may make itself",
            choices: &[],
        },
        Param {
            name: "chip_dissipation",
            default: 1e-3,
            unit: "W/K",
            doc: "the dissipation constant of a chip thermistor up to case 0805 for which no source states one",
            choices: &[],
        },
    ],
};

/// The largest chip that `chip_dissipation` is for
const CHIP_CASE_MAX: &str = "0805";

/// A thermistor and the resistor it divides a known voltage with
struct Biased {
    part: PartId,
    /// At 25 °C
    ohms: f64,
    partner: PartId,
    partner_ohms: f64,
    volts: f64,
    /// The net the voltage is of
    supply: NetId,
    source: Provenance,
}

/// The dissipation constant of an order code, W/K
struct Cooling {
    constant: f64,
    source: Provenance,
}

/// The temperature at which the thermistor warms itself most
struct Warmest {
    celsius: f64,
    watts: f64,
    /// The B value and where it is from, when the temperature is not the 25 °C that the value is for
    b: Option<(f64, Provenance)>,
}

impl Check for Pas28 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each NTC thermistor between a rail or ground and a resistor to another one, with a known voltage across both: the
    /// power in it at 25 °C divided by its dissipation constant. With the ambient temperatures in the project file and
    /// a known B value, the temperature in that range counts at which the power is highest.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|p| {
                cx.classes().get(*p)
                    == PartClass::Thermistor {
                        kind: Some(ThermistorKind::Ntc),
                    }
            })
            .filter_map(|p| judge(cx, &biased(cx, p)?))
            .collect()
    }
}

/// The one resistor of known value from `tap` to a rail or a ground, other than `own`, with its far net
fn partner(cx: &Ctx, tap: NetId, own: &Edge) -> Option<(PartId, f64, NetId)> {
    let mut found = cx
        .conduction()
        .edges_at(tap)
        .filter(|e| e.part != own.part && matches!(e.element, Element::Resistor(_)))
        .filter(|e| cx.power().is_power_net(e.far(tap)));
    let (edge, None) = (found.next()?, found.next()) else {
        return None;
    };
    match edge.element {
        Element::Resistor(Some(ohms)) if ohms > 0.0 => Some((edge.part, ohms, edge.far(tap))),
        _ => None,
    }
}

fn biased(cx: &Ctx, part: PartId) -> Option<Biased> {
    let ohms = cx.values().get(part).value.filter(|v| *v > 0.0)?;
    let mut own = cx.conduction().edges.iter().filter(|e| e.part == part);
    let (edge, None) = (own.next()?, own.next()) else {
        return None;
    };
    let power = cx.power();
    let (end, tap) = match (power.is_power_net(edge.a), power.is_power_net(edge.b)) {
        (true, false) => (edge.a, edge.b),
        (false, true) => (edge.b, edge.a),
        _ => return None,
    };
    let (partner, partner_ohms, far) = partner(cx, tap, edge)?;
    let ((here, one), (there, two)) = (volts(cx, end)?, volts(cx, far)?);
    let (supply, source) = if power.is_ground(end) {
        (far, two)
    } else {
        (end, one)
    };
    Some(Biased {
        part,
        ohms,
        partner,
        partner_ohms,
        volts: (here - there).abs(),
        supply,
        source,
    })
}

/// The lowest dissipation constant of the order codes; `None` when one is not known and the part is no small chip
fn cooling(cx: &Ctx, part: PartId) -> Option<Cooling> {
    let small = || {
        let size = CaseSize::parse(Package::of(cx.board(), part)?.size?)?;
        (size <= CaseSize::parse(CHIP_CASE_MAX)?).then(|| Cooling {
            constant: cx.param(&META, "chip_dissipation"),
            source: assumed(cx, &META, "chip_dissipation"),
        })
    };
    cx.passive_tech()
        .get(part)?
        .each(PassiveParam::DissipationConstant)
        .into_iter()
        .map(|stated| {
            let known = stated.and_then(|s| {
                Some(Cooling {
                    constant: s.value().number()?,
                    source: s.fact.source.clone(),
                })
            });
            known.or_else(small)
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .min_by(|a, b| a.constant.total_cmp(&b.constant))
}

/// Where in the board's temperatures the power in the thermistor is highest: at an end of the range, or where its
/// resistance equals its partner's
fn warmest(cx: &Ctx, bias: &Biased) -> Warmest {
    let watts = |ohms: f64| divided_power(bias.volts, ohms, bias.partner_ohms);
    let room = Warmest {
        celsius: ROOM,
        watts: watts(bias.ohms),
        b: None,
    };
    let stated = cx
        .passive_tech()
        .get(bias.part)
        .and_then(|p| p.best(PassiveParam::NtcB))
        .and_then(|s| Some((s.value().number()?, &s.fact.source)));
    let (Some((b, source)), Some((low, high))) = (stated, cx.config().intent.ambient) else {
        return room;
    };
    if b <= 0.0 {
        return room;
    }
    let matched = ntc_celsius(bias.ohms, b, bias.partner_ohms).clamp(low, high);
    [low, high, matched]
        .into_iter()
        .map(|t| Warmest {
            celsius: t,
            watts: watts(ntc_ohms(bias.ohms, b, t)),
            b: Some((b, source.clone())),
        })
        .fold(
            room,
            |most, next| {
                if next.watts > most.watts { next } else { most }
            },
        )
}

fn judge(cx: &Ctx, bias: &Biased) -> Option<Finding> {
    let b = cx.board();
    let cooling = cooling(cx, bias.part)?;
    let at = warmest(cx, bias);
    let kelvin = self_heating(at.watts, cooling.constant)?;
    let max = cx.param(&META, "error_max");
    if kelvin <= max {
        return None;
    }
    let name = |p: PartId| &b.part(p).designator;
    let supply = &b.net(bias.supply).name;
    let constant = format!("{}/K", about(cooling.constant, Unit::Watt));
    let mut f = cx.finding(&META);
    if let Some((value, source)) = &at.b {
        let ambient = Provenance::ProjectFile {
            file: cx.config().file.clone().unwrap_or_default(),
            key: "intent.ambient".to_owned(),
        };
        f = f
            .fact("B value", format!("{value} K"), source.clone())
            .fact("ambient", format!("{:.0} °C", at.celsius), ambient)
            .input("celsius", at.celsius);
    }
    Some(
        f.part(bias.part)
            .related_parts([bias.partner])
            .related_nets([bias.supply])
            .message(format!(
                "{} ({}) divides {} of {supply} with {} ({}): at {:.0} °C it turns {} into heat, which at {constant} makes it {kelvin:.1} K warmer than what it measures, more than {max} K",
                name(bias.part),
                format_si(bias.ohms, Unit::Ohm),
                about(bias.volts, Unit::Volt),
                name(bias.partner),
                format_si(bias.partner_ohms, Unit::Ohm),
                at.celsius,
                about(at.watts, Unit::Watt),
            ))
            .fact(
                format!("{supply} voltage"),
                format_si(bias.volts, Unit::Volt),
                bias.source.clone(),
            )
            .fact("dissipation constant", &constant, cooling.source)
            .fact(
                "error_max",
                format!("{max} K"),
                cx.param_source(&META, "error_max"),
            )
            .input("volts", bias.volts)
            .input("thermistor", bias.ohms)
            .input("partner", bias.partner_ohms)
            .input("dissipation constant", cooling.constant)
            .fix("a thermistor and partner of higher resistance, a lower bias voltage, or bias only while measuring")
            .build(),
    )
}

inventory::submit!(Registered(&Pas28));

#[cfg(test)]
mod tests {
    #[test]
    fn a_thermistor_that_warms_itself() {
        // TH1 is 1 kΩ with 1 kΩ from 5 V: 6.25 mW. TH2 is 2.2 kΩ on the rail with 2.2 kΩ to ground. Right: TH3 with
        // 10 kΩ and 10 kΩ from 3.3 V, 0.27 K; TH4, a leaded part whose dissipation constant is not known; TH5 biased
        // by a net of unknown voltage
        let found = crate::testing::fingerprints(&super::Pas28, "pas-28_ntc_self_heating");
        assert_eq!(found, ["PAS-28:part TH1", "PAS-28:part TH2"], "{found:?}");
    }
}
