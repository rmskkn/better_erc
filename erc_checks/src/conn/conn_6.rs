//! `CONN-6` Connectors with spare pins: spread power over more of them

use super::conn_11::{Load, loads};
use super::conn_12_rating::connector_fact;
use super::conn_18_rows::own_pinout;
use super::connectors;
use crate::component::SAME_REL;
use crate::meta::*;
use crate::text::and_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::value::format_si;
use erc_model::{PartId, Unit};

pub struct Conn6;

static META: CheckMeta = CheckMeta {
    id: "CONN-6",
    category: "CONN",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::Project("nets.current"),
        Need::Project("connectors.contact_current"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_share",
        default: 0.7,
        unit: "",
        doc: "the part of its rating a power contact may carry before spare contacts should take over some of the current",
        choices: &[],
    }],
};

impl Check for Conn6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connectors whose pinout the designer chose, with `contact_current` in the project file and at least one
    /// contact left open: a supply or ground net that loads each of its contacts above `max_share` of the rating.
    /// Above the rating itself is `CONN-11`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        connectors(cx)
            .into_iter()
            .filter(|part| own_pinout(cx, *part))
            .filter_map(|part| {
                let facts = cx
                    .config()
                    .connectors
                    .get(&cx.board().part(part).designator)?;
                judge(cx, part, facts.contact_current?)
            })
            .collect()
    }
}

fn judge(cx: &Ctx, part: PartId, rated: f64) -> Option<Finding> {
    let b = cx.board();
    let spare = b
        .part(part)
        .pins
        .iter()
        .filter(|p| !is_shell_pin(b.pin(**p)) && connected(cx, **p).is_none())
        .count();
    if spare == 0 {
        return None;
    }
    let max_share = cx.param(&META, "max_share");
    let high: Vec<Load> = loads(cx, part)
        .into_iter()
        .filter(|l| {
            cx.power().is_power_net(l.net)
                && l.share() > rated * max_share
                && l.share() <= rated * (1.0 + SAME_REL)
        })
        .collect();
    if high.is_empty() {
        return None;
    }
    let reference = &b.part(part).designator;
    let amperes = |v: f64| format_si(format!("{v:.2e}").parse().unwrap_or(v), Unit::Ampere);
    let list: Vec<String> = high
        .iter()
        .map(|l| {
            let on = if l.contacts == 1 {
                "one contact".to_owned()
            } else {
                format!("each of {} contacts", l.contacts)
            };
            format!("{} puts {} on {on}", b.net(l.net).name, amperes(l.share()))
        })
        .collect();
    let mut finding = cx
        .finding(&META)
        .part(part)
        .nets(high.iter().map(|l| l.net))
        .related_nets(high.iter().filter_map(|l| l.supply))
        .message(format!(
            "{reference} has {spare} spare contact{} while {}, close to the rating of {}",
            if spare == 1 { "" } else { "s" },
            and_list(&list),
            amperes(rated)
        ))
        .fact(
            format!("{reference} contact rating"),
            amperes(rated),
            connector_fact(cx, part, "contact_current"),
        )
        .fact("max_share", max_share, cx.param_source(&META, "max_share"))
        .input(format!("{reference}.contact_current"), rated)
        .input(format!("{reference} spare contacts"), spare);
    for load in high {
        let name = &b.net(load.net).name;
        finding = finding
            .fact(
                format!("{name} current"),
                amperes(load.amperes),
                load.source,
            )
            .input(format!("{name} current"), load.amperes)
            .input(format!("{name} contacts"), load.contacts);
    }
    Some(
        finding
            .fix("connect the spare contacts to the supply and ground nets that carry the most current")
            .build(),
    )
}

inventory::submit!(Registered(&Conn6));

#[cfg(test)]
mod tests {
    #[test]
    fn spare_contacts_beside_loaded_ones() {
        // J1 800 mA in and back over one contact each at 1 A, with two contacts open. Right or not judged: J2 without
        // a spare contact, J3 with two contacts for each, J4 above its rating (CONN-11)
        let found = crate::testing::fingerprints(&super::Conn6, "conn-6_spare_contacts");
        assert_eq!(found, ["CONN-6:net +12V_A|net GND|part J1"], "{found:?}");
    }
}
