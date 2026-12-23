//! The paths of the `BKF` findings. A finding names its items and says in words how they hang together: which rail
//! feeds which is worked out here from the feeds and the power states.

use super::query::{At, PowerMap};
use better_erc::model::{PartClass, Subject};
use better_erc::workspace::query::{FindingFilter, FindingRow, GroupBy, Named};
use better_erc::workspace::{Circuit, Item, ItemRef, Selection, Snapshot};

/// A way for power to get where it should not
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Backfeed {
    /// The rail that feeds
    pub(super) from: Option<At>,
    /// The part it goes through
    pub(super) via: Option<Named>,
    /// What is fed; empty when the finding does not say, and then [`Self::about`] gets the sign
    pub(super) to: Vec<Fed>,
    /// Whether it is known which end feeds the other
    pub(super) is_directed: bool,
    /// What the finding is about
    pub(super) about: Vec<ItemRef>,
    /// `BKF-4`
    pub(super) check: String,
    pub(super) message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Fed {
    Rail(At),
    Part(Named),
}

/// The backfeed findings of the selected boards; none when the checks could not run
pub(super) fn findings(on: &Selection) -> Vec<FindingRow> {
    let filter = FindingFilter {
        checks: vec!["BKF".to_owned()],
        ..FindingFilter::default()
    };
    let groups = on.findings(&filter, GroupBy::Check);
    groups.into_iter().flat_map(|g| g.findings).collect()
}

/// The paths of the findings on one circuit
pub(super) fn paths(
    map: &PowerMap,
    circuit: &Circuit,
    snapshot: &Snapshot,
    findings: &[FindingRow],
) -> Vec<Backfeed> {
    let here = |f: &&FindingRow| {
        f.project == map.project
            && f.subjects.first().is_some_and(|s| {
                let board = snapshot.board_of(&s.item);
                board.is_some_and(|b| circuit.has(b))
            })
    };
    let paths = Paths {
        map,
        circuit,
        snapshot,
    };
    let findings = findings.iter().filter(here);
    findings.map(|f| paths.path(f)).collect()
}

struct Paths<'a> {
    map: &'a PowerMap,
    circuit: &'a Circuit,
    snapshot: &'a Snapshot,
}

impl Paths<'_> {
    fn path(&self, finding: &FindingRow) -> Backfeed {
        let subjects = self.rails(&finding.subjects);
        let mut related = self.rails(&finding.related);
        related.retain(|at| !subjects.contains(at));
        let parts: Vec<&Named> = finding
            .subjects
            .iter()
            .filter(|s| matches!(s.item.item, Item::Part(_)))
            .collect();
        let mut path = Backfeed {
            from: None,
            via: parts.first().map(|p| (*p).clone()),
            to: Vec::new(),
            is_directed: true,
            about: finding.subjects.iter().map(|s| s.item.clone()).collect(),
            check: finding.check.clone(),
            message: finding.message.clone(),
        };
        match (subjects.as_slice(), parts.as_slice()) {
            ([a, b, ..], _) => {
                let way = path
                    .via
                    .as_ref()
                    .and_then(|via| self.against(via, *a, *b))
                    .or_else(|| self.toward_off(*a, *b));
                path.is_directed = way.is_some();
                let (from, to) = way.unwrap_or((*a, *b));
                path.from = Some(from);
                path.to = vec![Fed::Rail(to)];
            }
            // Each of the connectors can feed the rail
            ([rail], [_, _, ..]) if related.is_empty() => path.to = vec![Fed::Rail(*rail)],
            ([rail], [_, ..]) => {
                path.from = related.first().copied();
                path.to = vec![Fed::Rail(*rail)];
            }
            // A part with pull-ups of its own feeds what is plugged into the connector
            ([], [_, _, ..]) => {
                let (plugs, others): (Vec<&Named>, Vec<&Named>) =
                    parts.iter().copied().partition(|p| self.is_connector(p));
                if let ([plug, ..], [part, ..]) = (plugs.as_slice(), others.as_slice()) {
                    path.from = related.first().copied();
                    path.via = Some((*part).clone());
                    path.to = vec![Fed::Part((*plug).clone())];
                }
            }
            // What is plugged in feeds the rails
            ([], [_]) => path.to = related.into_iter().map(Fed::Rail).collect(),
            _ => {}
        }
        path
    }

    fn rails(&self, items: &[Named]) -> Vec<At> {
        let mut rails = Vec::new();
        for item in items {
            let at = self.map.find_rail(&item.item);
            rails.extend(at.filter(|at| !rails.contains(at)));
        }
        rails
    }

    /// Against the way a part feeds
    fn against(&self, via: &Named, a: At, b: At) -> Option<(At, At)> {
        let part = self.map.parts.iter().find(|p| p.part.item == via.item)?;
        let feed = part.outputs.iter().find(|o| {
            let rails = (o.from.0, o.to.0);
            rails == (a.0, b.0) || rails == (b.0, a.0)
        })?;
        Some((feed.to, feed.from))
    }

    /// Into the one that can be off while the other is on
    fn toward_off(&self, a: At, b: At) -> Option<(At, At)> {
        let net = |at: At| {
            let member = self.map.rail(at).members.first()?;
            match self.snapshot.resolve(member)? {
                Subject::Net(board, net) => self.circuit.net(board, net),
                _ => None,
            }
        };
        let (net_a, net_b) = (net(a)?, net(b)?);
        let mut states = self.circuit.states().iter();
        let a_off = states.clone().any(|s| s.is_off(net_a) && s.is_on(net_b));
        let b_off = states.any(|s| s.is_off(net_b) && s.is_on(net_a));
        match (a_off, b_off) {
            (true, false) => Some((b, a)),
            (false, true) => Some((a, b)),
            _ => None,
        }
    }

    fn is_connector(&self, part: &Named) -> bool {
        let Some(Subject::Part(board, id)) = self.snapshot.resolve(&part.item) else {
            return false;
        };
        let id = self.circuit.part(board, id);
        id.is_some_and(|id| {
            let class = self.circuit.analyses.classes.get(id);
            matches!(class, PartClass::Connector { .. })
        })
    }
}
