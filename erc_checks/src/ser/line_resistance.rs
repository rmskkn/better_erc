//! The resistance that the parts of a board put between the two lines of a bus, all ways together: two 240 Ω in
//! parallel terminate a bus as one 120 Ω does, and two 120 Ω terminate it twice.

use crate::Ctx;
use crate::lvl::level_links::eliminate;
use erc_analysis::conduction::Element;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The resistance of a tie, a winding, a fuse and, for the edges of a signal, a capacitor
const SHORT_OHMS: f64 = 1e-3;
/// Most nets of the network: a bus with more between its lines is not a termination
const NETS_MAX: usize = 64;
/// The least share of the whole current that makes a part one of the termination
const SHARE_MIN: f64 = 1e-6;

/// What the current between the lines sees
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Current {
    /// Of a bus at rest
    Dc,
    /// Of an edge: a capacitor passes it
    Edge,
}

/// The resistance between two lines
pub(super) struct Between {
    pub ohms: f64,
    /// The parts that carry the current
    pub parts: BTreeSet<PartId>,
}

struct Branch {
    ends: [NetId; 2],
    part: PartId,
    ohms: f64,
}

/// The resistance between the lines over everything that nothing opens; rails and grounds end the way, and so does a
/// resistor whose value does not read. `None` when nothing joins them.
pub(super) fn between(cx: &Ctx, lines: &[BTreeSet<NetId>; 2], current: Current) -> Option<Between> {
    let [high, low] = lines;
    let mut free: Vec<NetId> = Vec::new();
    let mut branches: Vec<Branch> = Vec::new();
    let mut seen: BTreeSet<(PinId, PinId)> = BTreeSet::new();
    let mut open: Vec<NetId> = high.union(low).copied().collect();
    while let Some(net) = open.pop() {
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            let within = |line: &BTreeSet<NetId>| line.contains(&net) && line.contains(&far);
            let across = lines.iter().all(|l| l.contains(&net) || l.contains(&far));
            let ohms = match edge.element {
                Element::Resistor(Some(ohms)) => ohms.max(SHORT_OHMS),
                Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse
                    if cx.classes().get(edge.part) != PartClass::Jumper =>
                {
                    SHORT_OHMS
                }
                // One straight across the lines is a filter
                Element::Capacitor(_) if current == Current::Edge && !across => SHORT_OHMS,
                _ => continue,
            };
            if cx.power().is_power_net(far) || within(high) || within(low) {
                continue;
            }
            if !seen.insert(edge.pins) {
                continue;
            }
            branches.push(Branch {
                ends: [edge.a, edge.b],
                part: edge.part,
                ohms,
            });
            if !high.contains(&far) && !low.contains(&far) && !free.contains(&far) {
                free.push(far);
                open.push(far);
            }
        }
        if free.len() > NETS_MAX {
            return None;
        }
    }
    solve(lines, &free, &branches)
}

/// The network with 1 V on the high line and the low line at 0 V
fn solve(
    [high, low]: &[BTreeSet<NetId>; 2],
    free: &[NetId],
    branches: &[Branch],
) -> Option<Between> {
    let row_of: BTreeMap<NetId, usize> = free.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let n = free.len();
    let mut rows = vec![vec![0.0; n + 1]; n];
    for branch in branches {
        let siemens = 1.0 / branch.ohms;
        let [a, b] = branch.ends;
        for (own, far) in [(a, b), (b, a)] {
            let Some(&row) = row_of.get(&own) else {
                continue;
            };
            rows[row][row] += siemens;
            match row_of.get(&far) {
                Some(&column) => rows[row][column] -= siemens,
                None if high.contains(&far) => rows[row][n] += siemens,
                None => {}
            }
        }
    }
    let solved = eliminate(rows)?;
    let volts = |net: NetId| match row_of.get(&net) {
        Some(&row) => solved[row][n],
        None if low.contains(&net) => 0.0,
        None => 1.0,
    };
    let amps = |branch: &Branch| (volts(branch.ends[0]) - volts(branch.ends[1])) / branch.ohms;
    let total: f64 = branches
        .iter()
        .filter(|b| b.ends.iter().any(|net| high.contains(net)))
        .map(|b| amps(b).abs())
        .sum();
    // A way whose far end hangs carries a rounding error, no current
    (total > 1e-9).then(|| Between {
        ohms: 1.0 / total,
        parts: branches
            .iter()
            .filter(|b| amps(b).abs() > SHARE_MIN * total)
            .map(|b| b.part)
            .collect(),
    })
}
