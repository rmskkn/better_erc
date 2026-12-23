//! `PIN-10` Polyfuse hold current below the load, or its resistance in an accurate supply

use crate::component::SAME_REL;
use crate::losses::{SeriesCurrent, about, assumed, datasheet, hottest_ambient, series_current};
use crate::meta::*;
use crate::rate::rate_11_supply::part_number;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::class::FuseKind;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::{PartClass, PartId, Provenance, Unit};

pub struct Pin10;

static META: CheckMeta = CheckMeta {
    id: "PIN-10",
    category: "PIN",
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
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_drop",
        default: 0.05,
        unit: "",
        doc: "the most of the supply's voltage a resettable fuse may drop once it has tripped, as a fraction",
        choices: &[],
    }],
};

/// The two temperatures the part database gives a hold current at, °C
const ROOM: f64 = 25.0;
const HOT: f64 = 85.0;

impl Check for Pin10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each resettable fuse with a hold current in the part data and a stated current through it: the current against
    /// what it holds at the hottest ambient, then the voltage it loses in its resistance after a trip
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let resettable = PartClass::Fuse {
            kind: Some(FuseKind::Resettable),
        };
        let fuses = cx
            .feeds()
            .links
            .iter()
            .map(|l| l.part)
            .filter(|p| cx.classes().get(*p) == resettable);
        fuses
            .filter_map(|p| {
                let entry = cx.part_data().get(p)?;
                let current = series_current(cx, p)?;
                trips(cx, p, entry, &current).or_else(|| drops(cx, p, entry, &current))
            })
            .collect()
    }
}

/// The current a fuse carries without tripping
struct Hold {
    amperes: f64,
    /// ` at 60 °C`, empty at room temperature
    at: String,
    source: Provenance,
}

/// The hold current at `celsius` on the straight line through the ones at [`ROOM`] and [`HOT`], and on past that
fn rerated(room: f64, hot: f64, celsius: f64) -> f64 {
    (room + (hot - room) * (celsius - ROOM) / (HOT - ROOM)).max(0.0)
}

/// The hold current at the hottest ambient: on a straight line through the two temperatures the datasheet's figures
/// are for, and the one at room temperature without an ambient or a second figure
fn hold(cx: &Ctx, entry: &PartEntry) -> Option<Hold> {
    let room: &Figure = entry.data.figures.get("hold_current")?;
    let cold = room.max?;
    let hot = entry.data.figures.get("hold_current_85");
    let ambient = hottest_ambient(cx).map(|(celsius, _)| celsius);
    let above_room = ambient
        .filter(|celsius| *celsius > ROOM)
        .zip(hot.and_then(|f| Some((f.max?, f))));
    let Some((celsius, (warm, figure))) = above_room else {
        return Some(Hold {
            amperes: cold,
            at: String::new(),
            source: datasheet(room),
        });
    };
    let source = if (celsius - HOT).abs() < f64::EPSILON {
        datasheet(figure)
    } else {
        Provenance::Assumed {
            rule: format!("on a line through {} and {}", room.doc, figure.doc),
        }
    };
    Some(Hold {
        amperes: rerated(cold, warm, celsius),
        at: format!(" at {celsius} °C"),
        source,
    })
}

fn trips(cx: &Ctx, part: PartId, entry: &PartEntry, current: &SeriesCurrent) -> Option<Finding> {
    let hold = hold(cx, entry)?;
    let stated = &current.stated;
    if stated.amperes <= hold.amperes * (1.0 + SAME_REL) {
        return None;
    }
    let who = &cx.board().part(part).designator;
    let holds = about(hold.amperes, Unit::Ampere);
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets([current.from, current.to])
        .message(format!(
            "{who} ({}) carries the {} and holds only {holds}{}: it can trip in normal use",
            part_number(cx, part),
            stated.describe(cx),
            hold.at
        ))
        .fact(
            format!("{who} hold current{}", hold.at),
            &holds,
            hold.source,
        )
        .input("hold", hold.amperes);
    if let Some((celsius, source)) = hottest_ambient(cx) {
        f = f
            .fact("ambient", format!("{celsius} °C"), source)
            .input("ambient", celsius);
    }
    Some(
        stated
            .state(cx, f)
            .fix("a fuse that holds the load's current at the hottest ambient, or an eFuse with a set current limit")
            .build(),
    )
}

fn drops(cx: &Ctx, part: PartId, entry: &PartEntry, current: &SeriesCurrent) -> Option<Finding> {
    let figure = entry.data.figures.get("tripped_ohms")?;
    let ohms = figure.max?;
    let (net, rail) = [current.from, current.to]
        .into_iter()
        .find_map(|n| Some((n, cx.power_tree().voltage(n)?)))?;
    let nominal = rail.value.0.nominal;
    let stated = &current.stated;
    let lost = stated.amperes * ohms;
    let max_drop = cx.param(&META, "max_drop");
    if lost <= max_drop * nominal.abs() * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let who = &b.part(part).designator;
    let name = &b.net(net).name;
    let volts = format_si(nominal, Unit::Volt);
    let f = cx
        .finding(&META)
        .part(part)
        .nets([current.from, current.to])
        .message(format!(
            "{who} ({}) has up to {} once it has tripped: the {} then lose {} of {name} ({volts}) in it",
            part_number(cx, part),
            format_si(ohms, Unit::Ohm),
            stated.describe(cx),
            about(lost, Unit::Volt),
        ))
        .fact(
            format!("{who} resistance after a trip"),
            format_si(ohms, Unit::Ohm),
            datasheet(figure),
        )
        .fact(format!("{name} voltage"), &volts, rail.source.clone())
        .fact(
            "largest drop",
            format!("{} % of the supply", 100.0 * max_drop),
            assumed(cx, &META, "max_drop"),
        )
        .input("tripped_ohms", ohms)
        .input("supply", nominal)
        .input("max_drop", max_drop);
    Some(
        stated
            .state(cx, f)
            .fix("a fuse with a higher hold current, which has less resistance, or an eFuse")
            .build(),
    )
}

inventory::submit!(Registered(&Pin10));

#[cfg(test)]
mod tests {
    use super::{Pin10, rerated};
    use crate::testing::{fingerprints_with, with_project};

    const SCH: &str = "pin-10_polyfuse_hold";

    #[test]
    fn hold_current_and_drop() {
        // F1 holds 100 mA and carries 120 mA; F2 holds 1.1 A at room temperature and 0.81 A at 60 °C, and carries 0.9 A; F4
        // drops 0.6 V of 3.3 V after a trip. Right or not judged: F3 (as F2, at 0.7 A), F5 (no stated current), F6 (its
        // rail has a regulator of its own), F7 (an ordinary fuse)
        let found = fingerprints_with(&Pin10, SCH, &with_project(SCH));
        assert_eq!(
            found,
            [
                "PIN-10:net +3V3|net +3V3_A|part F1",
                "PIN-10:net +3V3|net +3V3_D|part F4",
                "PIN-10:net +5V|net +5V_B|part F2",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn hold_current_falls_past_the_last_figure() {
        for (celsius, amperes) in [(25.0, 1.1), (55.0, 0.86), (85.0, 0.62), (105.0, 0.46)] {
            assert!((rerated(1.1, 0.62, celsius) - amperes).abs() < 1e-9);
        }
        assert!(rerated(0.1, 0.03, 125.0).abs() < 1e-9);
    }

    #[test]
    fn room_temperature_without_an_ambient() {
        let mut opts = with_project(SCH);
        opts.config.intent.ambient = None;
        let found = fingerprints_with(&Pin10, SCH, &opts);
        assert!(!found.iter().any(|f| f.contains("part F2")), "{found:?}");
    }
}
