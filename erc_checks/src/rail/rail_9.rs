//! `RAIL-9` LDO headroom below its dropout at load

use super::rail_input::{USB_PARAMS, low_end};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::system::primary_name;
use erc_model::{NetId, Provenance, Unit};

pub struct Rail9;

static META: CheckMeta = CheckMeta {
    id: "RAIL-9",
    category: "RAIL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: USB_PARAMS,
};

/// Differences below this are rounding, volts
const ROUNDING: f64 = 1e-9;

impl Check for Rail9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The linear regulators with a dropout in the part data: the low end of the input less the output, against the
    /// dropout at the load
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear)
            .filter_map(|c| no_headroom(cx, c))
            .collect()
    }
}

/// A dropout with the load current it holds at
struct Dropout {
    volts: f64,
    /// `at 300 mA`, `at full load`
    at: String,
    source: Provenance,
    /// What says the load: its value and its source
    load: (String, Provenance),
}

/// The dropout at the current the project file states for the output, in proportion to the datasheet's at the rated
/// current; without a stated current, or with one above the rating, the datasheet's own
fn dropout(cx: &Ctx, entry: &PartEntry, output: NetId) -> Option<Dropout> {
    let figures = &entry.data.figures;
    let full: &Figure = figures.get("dropout")?;
    let full_volts = full.max.or(full.typ).or(full.min)?;
    let rated = figures.get("iout_max").and_then(|f| f.max);
    let name = primary_name(&cx.board().net(output).name);
    let stated = cx
        .project_net(output)
        .and_then(|n| n.current)
        .filter(|i| *i > 0.0);
    let amps = |i: f64| format_si(i, Unit::Ampere);
    let datasheet = Provenance::Datasheet {
        doc: full.doc.clone(),
    };
    if let Some(load) = stated {
        let from_project = Provenance::ProjectFile {
            file: cx.config().file.clone().unwrap_or_default(),
            key: format!("nets.{}.current", toml_key(name)),
        };
        if let Some(rated) = rated.filter(|r| load < *r) {
            return Some(Dropout {
                volts: full_volts * load / rated,
                at: format!("at {}", amps(load)),
                source: Provenance::Assumed {
                    rule: format!(
                        "in proportion to the load, from {} at {} ({})",
                        format_si(full_volts, Unit::Volt),
                        amps(rated),
                        full.doc
                    ),
                },
                load: (amps(load), from_project),
            });
        }
    }
    let at = rated.map_or_else(|| "full load".to_owned(), amps);
    Some(Dropout {
        volts: full_volts,
        at: format!("at {at}"),
        source: datasheet,
        load: (
            at,
            Provenance::Assumed {
                rule: format!("full load, no smaller current stated for {name}"),
            },
        ),
    })
}

/// The finding on a linear regulator whose input falls closer to its output than its dropout. An input that falls to
/// the output or below it is short at any load, so the load is then no fact of the verdict.
fn no_headroom(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let (input, output) = (c.power_input?, c.output?);
    let dropout = dropout(cx, cx.part_data().get(c.part)?, output)?;
    let made = cx.power_tree().voltage(output)?;
    let volts = made.value.0.nominal;
    if volts <= 0.0 {
        return None;
    }
    let low = low_end(cx, &META, input)?;
    let headroom = low.volts - volts;
    if headroom + ROUNDING >= dropout.volts {
        return None;
    }
    let who = &cx.board().part(c.part).designator;
    let drop = format_si(dropout.volts, Unit::Volt);
    let left = if headroom > ROUNDING {
        format!("leaves {}", format_si(headroom, Unit::Volt))
    } else {
        "leaves nothing".to_owned()
    };
    let f = cx
        .finding(&META)
        .part(c.part)
        .nets([input, output])
        .message(format!(
            "{who} makes {} from {}: that {left} for its dropout of {drop} {}",
            format_si(volts, Unit::Volt),
            low.describe(cx),
            dropout.at
        ));
    let mut f = low
        .state(cx, f)
        .fact(
            format!("{} voltage", cx.board().net(output).name),
            format_si(volts, Unit::Volt),
            made.source.clone(),
        )
        .input("output", volts)
        .input("dropout", dropout.volts);
    let any_load = headroom <= ROUNDING;
    if !any_load || matches!(dropout.source, Provenance::Datasheet { .. }) {
        let name = format!("{who} dropout {}", dropout.at);
        f = f.fact(name, &drop, dropout.source);
    }
    if !any_load {
        let (load, source) = dropout.load;
        f = f.fact(format!("{who} load"), load, source);
    }
    Some(
        f.fix("a higher input rail, a regulator with less dropout, a lower output voltage, or a buck-boost")
            .build(),
    )
}

inventory::submit!(Registered(&Rail9));

#[cfg(test)]
mod tests {
    #[test]
    fn headroom_below_the_dropout() {
        // U1 from a battery down to 3 V; U2 from +3V5 at full load; U3 from +3V9 behind a diode. Right or not
        // judged: U4 from +3V5 with 50 mA stated, U5 from +5V, U6 without a dropout in its part data
        let found = crate::testing::fingerprints(&super::Rail9, "rail-9_no_headroom");
        assert_eq!(
            found,
            [
                "RAIL-9:net +3V3_A|net VBAT|part U1",
                "RAIL-9:net +3V3_B|net +3V5|part U2",
                "RAIL-9:net +3V3_C|net VIN_C|part U3"
            ],
            "{found:?}"
        );
    }

    /// U2 on a Micro-B port. Right: U1 on a Type-C port, at least 1.2 V of headroom
    #[test]
    fn usb_minimum_by_the_connector() {
        let found = crate::testing::fingerprints(&super::Rail9, "rail-9_usb_ports");
        assert_eq!(
            found,
            ["RAIL-9:net +3V3_B|net /VBUS_B|part U2"],
            "{found:?}"
        );
    }
}
