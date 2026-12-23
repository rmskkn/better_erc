//! `CONN-11` Connector pin current rating below the current on that pin

use super::conn_12_rating::connector_fact;
use super::contacts;
use crate::component::{SAME_REL, fitted_sorted};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Conn11;

static META: CheckMeta = CheckMeta {
    id: "CONN-11",
    category: "CONN",
    severity: Severity::Warning,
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
    params: &[],
};

impl Check for Conn11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted connector with `contact_current` in the project file: the stated current of each of its nets whose
    /// whole current goes through it, shared by the contacts on that net, against the rating. The current of the
    /// supplies it brings in comes back through its ground contacts.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        fitted_sorted(cx)
            .into_iter()
            .filter(|p| is_connector(cx, *p))
            .filter_map(|p| {
                let facts = cx.config().connectors.get(&cx.board().part(p).designator)?;
                judge(cx, p, facts.contact_current?)
            })
            .collect()
    }
}

fn is_connector(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_connector() || class == PartClass::Mated
}

/// A net through a connector with its whole current
pub(super) struct Load {
    pub net: NetId,
    pub amperes: f64,
    pub contacts: usize,
    pub source: Provenance,
    /// The supply whose return a ground carries
    pub supply: Option<NetId>,
}

impl Load {
    /// The current of one contact, amperes
    pub(super) fn share(&self) -> f64 {
        self.amperes / self.contacts as f64
    }
}

fn judge(cx: &Ctx, part: PartId, rated: f64) -> Option<Finding> {
    let b = cx.board();
    let over: Vec<Load> = loads(cx, part)
        .into_iter()
        .filter(|l| l.share() > rated * (1.0 + SAME_REL))
        .collect();
    if over.is_empty() {
        return None;
    }
    let reference = &b.part(part).designator;
    let amperes = |v: f64| format_si(format!("{v:.2e}").parse().unwrap_or(v), Unit::Ampere);
    let list: Vec<String> = over
        .iter()
        .map(|l| {
            let on = if l.contacts == 1 {
                "its one contact".to_owned()
            } else {
                format!("each of its {} contacts", l.contacts)
            };
            format!("{} puts {} on {on}", b.net(l.net).name, amperes(l.share()))
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(over.iter().map(|l| l.net))
        .related_nets(over.iter().filter_map(|l| l.supply))
        .message(format!(
            "{reference} is rated {} per contact: {}",
            amperes(rated),
            and_list(&list)
        ))
        .fact(
            format!("{reference} contact rating"),
            amperes(rated),
            connector_fact(cx, part, "contact_current"),
        )
        .input(format!("{reference}.contact_current"), rated);
    for load in over {
        let name = &b.net(load.net).name;
        f = f
            .fact(
                format!("{name} current"),
                amperes(load.amperes),
                load.source,
            )
            .input(format!("{name} current"), load.amperes)
            .input(format!("{name} contacts"), load.contacts);
    }
    Some(
        f.fix(
            "more contacts in parallel, a connector with higher-rated contacts, or a power connector of its own",
        )
        .build(),
    )
}

/// The nets of a connector with a known current, the ground last
pub(super) fn loads(cx: &Ctx, part: PartId) -> Vec<Load> {
    let b = cx.board();
    let mut contacts_on: BTreeMap<NetId, usize> = BTreeMap::new();
    for (_, net) in contacts(cx, part) {
        *contacts_on.entry(net).or_default() += 1;
    }
    let (grounds, nets): (Vec<_>, Vec<_>) = contacts_on
        .into_iter()
        .partition(|(n, _)| cx.power().is_ground(*n));
    let mut out = Vec::new();
    let mut returned: Option<(NetId, f64)> = None;
    for (net, contacts) in nets {
        let Some(amperes) = cx.project_net(net).and_then(|facts| facts.current) else {
            continue;
        };
        let brought_in = brings_in(cx, part, net);
        if !brought_in && !only_two_ends(cx, part, net) {
            continue;
        }
        if brought_in && returned.is_none_or(|(_, highest)| highest < amperes) {
            returned = Some((net, amperes));
        }
        out.push(Load {
            net,
            amperes,
            contacts,
            source: Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.current", toml_key(&b.net(net).name)),
            },
            supply: None,
        });
    }
    if let ([(ground, contacts)], Some((supply, amperes))) = (&grounds[..], returned) {
        out.push(Load {
            net: *ground,
            amperes,
            contacts: *contacts,
            source: Provenance::Derived {
                rule: format!(
                    "the current of {} comes back through the connector's ground",
                    b.net(supply).name
                ),
            },
            supply: Some(supply),
        });
    }
    out
}

/// Whether the net is a rail that the connector alone brings power onto: no other source on it, or behind a part that
/// passes power
fn brings_in(cx: &Ctx, part: PartId, net: NetId) -> bool {
    if !cx.power().is_rail(net) || cx.power_tree().made_by(net).is_some() {
        return false;
    }
    let pass =
        |l: &Link| l.kind != LinkKind::Resistor || l.ohms.is_some_and(|o| o <= MAX_FEED_OHMS);
    cx.feeds()
        .region([net], &pass)
        .into_keys()
        .flat_map(|n| cx.feeds().sources_on(n))
        .all(|s| s.part == part)
}

/// Whether one part besides the connector takes or gives the net's current, so that all of it goes through both.
/// Capacitors, test points, clamps and resistors too large to feed anything do not count; another connector may
/// share the current.
fn only_two_ends(cx: &Ctx, part: PartId, net: NetId) -> bool {
    let b = cx.board();
    let ends: BTreeSet<PartId> = net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| *p != part && cx.fitted(*p) && !bystander(cx, *p, net))
        .collect();
    ends.len() == 1 && !ends.iter().any(|p| is_connector(cx, *p))
}

/// Whether a part takes no steady current worth counting from the net
fn bystander(cx: &Ctx, part: PartId, net: NetId) -> bool {
    let class = cx.classes().get(part);
    if class.is_capacitor() || class == PartClass::TestPoint {
        return true;
    }
    let mut edges = cx
        .conduction()
        .edges_at(net)
        .filter(|e| e.part == part)
        .peekable();
    edges.peek().is_some()
        && edges.all(|e| match e.element {
            Element::Zener | Element::Clamp | Element::Capacitor(_) => true,
            Element::Resistor(ohms) => ohms.is_some_and(|o| o > MAX_FEED_OHMS),
            // A flyback or ESD diode, reverse biased or into a rail
            Element::Diode => cx.power().is_power_net(e.far(net)),
            _ => false,
        })
}

inventory::submit!(Registered(&Conn11));

#[cfg(test)]
mod tests {
    #[test]
    fn contacts_above_their_rating() {
        // J1 2 A in and back over one contact each at 1 A; J3 1.5 A from a motor driver over one contact. Right or not
        // judged: J2 (2 A over two contacts each), J4 (the regulator's 2 A also feed U4), J5 (no rating)
        let found = crate::testing::fingerprints(&super::Conn11, "conn-11_contact_current");
        assert_eq!(
            found,
            [
                "CONN-11:net +12V_A|net GND|part J1",
                "CONN-11:net /MOT_A|part J3"
            ],
            "{found:?}"
        );
    }
}
