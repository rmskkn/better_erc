//! `CONN-12` Connector voltage rating below the net it carries

use super::conn_12_rating::connector_voltage;
use super::contacts;
use crate::component::{SAME_REL, fitted_sorted};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{PartClass, Unit};

pub struct Conn12;

static META: CheckMeta = CheckMeta {
    id: "CONN-12",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[Param {
        name: "supply_tolerance",
        default: 1.05,
        unit: "",
        doc: "the highest voltage of a net over the rated voltage: the tolerance of a supply whose nominal voltage is \
              the rated one",
        choices: &[],
    }],
};

impl Check for Conn12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted connector whose rated voltage the project file or the parts snapshot states: the highest voltage of
    /// the nets on its contacts against it. One without a rating is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let tolerance = cx.param(&META, "supply_tolerance");
        let mut out = Vec::new();
        for part in fitted_sorted(cx) {
            let class = cx.classes().get(part);
            if !class.is_connector() && class != PartClass::Mated {
                continue;
            }
            let Some(rated) = connector_voltage(cx, part) else {
                continue;
            };
            let highest = contacts(cx, part)
                .into_iter()
                .filter_map(|(_, net)| {
                    let voltage = cx.power_tree().voltage(net)?;
                    let span = voltage.value.0;
                    Some((
                        net,
                        span.min.abs().max(span.max.abs()),
                        voltage.source.clone(),
                    ))
                })
                .max_by(|x, y| x.1.total_cmp(&y.1));
            let Some((net, volts, source)) = highest else {
                continue;
            };
            if volts <= rated.volts * tolerance * (1.0 + SAME_REL) {
                continue;
            }
            let reference = &b.part(part).designator;
            let name = &b.net(net).name;
            let shown = |v: f64| format_si(v, Unit::Volt);
            out.push(
                cx.finding(&META)
                    .part(part)
                    .net(net)
                    .message(format!(
                        "{reference} is rated for {} and carries {name}, which reaches {}",
                        shown(rated.volts),
                        shown(volts)
                    ))
                    .fact(
                        format!("{reference} {}", rated.name),
                        shown(rated.volts),
                        rated.source,
                    )
                    .fact(format!("{name} voltage"), shown(volts), source)
                    .fact(
                        "supply_tolerance",
                        tolerance,
                        cx.param_source(&META, "supply_tolerance"),
                    )
                    .input(format!("{reference}.{}", rated.name), rated.volts)
                    .input(format!("net {name}"), volts)
                    .input("supply_tolerance", tolerance)
                    .fix("a connector rated for the voltage, or the net on a connector of its own")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Conn12));

#[cfg(test)]
mod tests {
    use super::Conn12;
    use crate::testing::{fingerprints, fingerprints_with, with_lock, with_project};

    const SCH: &str = "conn-12_connector_voltage";

    #[test]
    fn rated_below_a_net() {
        // J1, 50 V in the project file, on a rail that reaches 57 V. Right or not judged: J2 (100 V), J3 (24 V on a
        // 24 V supply that reaches 25.2 V), J4 (its rating is in the snapshot), J5 (no rating)
        let found = fingerprints(&Conn12, SCH);
        assert_eq!(found, ["CONN-12:net +48V|part J1"], "{found:?}");
    }

    #[test]
    fn a_rating_from_the_snapshot() {
        let mut opts = with_project(SCH);
        opts.parts = with_lock(SCH).parts;
        let found = fingerprints_with(&Conn12, SCH, &opts);
        assert_eq!(
            found,
            ["CONN-12:net +48V|part J1", "CONN-12:net +48V|part J4"],
            "{found:?}"
        );
    }
}
