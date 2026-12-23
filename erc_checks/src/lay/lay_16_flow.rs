//! How much current the copper of a net can carry from its supply to its loads (`LAY-16`): the most that flows through
//! the graph of the net when each piece of a track carries no more than its width allows

use super::copper::Groups;
use super::lay_16_copper::{NetCopper, Node, Run};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Less current than this left on a way counts as none, A
const LEAST_AMPERES: f64 = 1e-6;

/// The question: from which nodes to which, and how much
pub(super) struct Network<'c, 'l> {
    pub copper: &'c NetCopper<'l>,
    pub from: &'c BTreeSet<usize>,
    pub to: &'c BTreeSet<usize>,
    /// A
    pub needed: f64,
    /// Narrow stretches shorter than this carry anything, nm
    pub neck: f64,
}

/// The pieces of tracks that limit the current
pub(super) struct Cut {
    /// What they carry together, A
    pub amperes: f64,
    /// By index in the net's links
    pub links: Vec<usize>,
    /// The nodes on the supply's side
    pub near: BTreeSet<usize>,
}

/// The tracks that keep the needed current from the loads; `None` when it gets there
pub(super) fn carry(network: &Network, amperes: &dyn Fn(&Run) -> f64) -> Option<Cut> {
    let capacity = capacities(network, amperes);
    let at = network.copper.by_node();
    let links = &network.copper.links;
    // By link, positive towards its second end
    let mut flow = vec![0.0_f64; links.len()];
    let mut total = 0.0;
    // Each round fills up at least one link in one direction
    for _ in 0..=2 * links.len() {
        let came = ways(network, &at, &capacity, &flow);
        let Some(end) = network.to.iter().find(|n| came.contains_key(*n)) else {
            let near: BTreeSet<usize> = came.into_keys().collect();
            let limiting = (0..links.len())
                .filter(|i| capacity[*i] > 0.0)
                .filter(|i| {
                    let [a, b] = links[*i].ends;
                    near.contains(&a) != near.contains(&b)
                })
                .collect();
            return Some(Cut {
                amperes: total,
                links: limiting,
                near,
            });
        };
        let mut way = Vec::new();
        let mut node = *end;
        while let Some(Some(link)) = came.get(&node) {
            let forward = links[*link].ends[1] == node;
            way.push((*link, if forward { 1.0 } else { -1.0 }));
            node = links[*link].far(node);
        }
        let more = way
            .iter()
            .map(|(i, sign)| capacity[*i] - sign * flow[*i])
            .fold(f64::INFINITY, f64::min);
        total += more;
        if total >= network.needed {
            return None;
        }
        for (i, sign) in way {
            flow[i] += sign * more;
        }
    }
    None
}

/// The nodes that more current gets to, each with the link it came by; the supply's own have none
fn ways(
    network: &Network,
    at: &[Vec<usize>],
    capacity: &[f64],
    flow: &[f64],
) -> BTreeMap<usize, Option<usize>> {
    let links = &network.copper.links;
    let mut came: BTreeMap<usize, Option<usize>> =
        network.from.iter().map(|n| (*n, None)).collect();
    let mut open: VecDeque<usize> = network.from.iter().copied().collect();
    while let Some(node) = open.pop_front() {
        for i in &at[node] {
            let far = links[*i].far(node);
            let used = if links[*i].ends[0] == node {
                flow[*i]
            } else {
                -flow[*i]
            };
            if capacity[*i] - used > LEAST_AMPERES && !came.contains_key(&far) {
                came.insert(far, Some(*i));
                if network.to.contains(&far) {
                    return came;
                }
                open.push_back(far);
            }
        }
    }
    came
}

/// What each link carries, A: nothing where it leads nowhere, anything where no track limits it or the narrow stretch
/// is a neck
fn capacities(network: &Network, amperes: &dyn Fn(&Run) -> f64) -> Vec<f64> {
    let copper = network.copper;
    let live = through(network);
    let mut out: Vec<f64> = copper
        .links
        .iter()
        .zip(&live)
        .map(|(link, live)| match &link.run {
            _ if !live => 0.0,
            Some(run) => amperes(run),
            None => f64::INFINITY,
        })
        .collect();
    let narrow: Vec<usize> = (0..out.len())
        .filter(|i| out[*i] > 0.0 && out[*i] < network.needed)
        .collect();
    let is_spot = |node: usize| copper.nodes[node] == Node::Spot;
    // The narrow tracks that go on in one another make up one stretch
    let mut stretches = Groups::new(copper.nodes.len());
    let bare = (0..out.len()).filter(|i| live[*i] && copper.links[*i].run.is_none());
    for i in narrow.iter().copied().chain(bare) {
        let [a, b] = copper.links[i].ends;
        if is_spot(a) && is_spot(b) {
            stretches.join(a, b);
        }
    }
    let mut lengths: BTreeMap<usize, f64> = BTreeMap::new();
    let mut of_link = Vec::new();
    for i in narrow {
        let link = &copper.links[i];
        let length = link.run.map_or(0.0, |r| r.length);
        // One between two pads, vias or pours is a stretch of its own
        let stretch = link
            .ends
            .into_iter()
            .find(|n| is_spot(*n))
            .map_or_else(|| copper.nodes.len() + i, |spot| stretches.of(spot));
        *lengths.entry(stretch).or_default() += length;
        of_link.push((i, stretch));
    }
    for (i, stretch) in of_link {
        if lengths[&stretch] < network.neck {
            out[i] = f64::INFINITY;
        }
    }
    out
}

/// Which links are on a way through the net, and not on a branch that ends at a pad without a load or at nothing
fn through(network: &Network) -> Vec<bool> {
    let copper = network.copper;
    let at = copper.by_node();
    let mut live = vec![true; copper.links.len()];
    let mut left: Vec<usize> = at.iter().map(Vec::len).collect();
    let mut open: Vec<usize> = (0..left.len()).collect();
    while let Some(node) = open.pop() {
        if left[node] != 1 || network.from.contains(&node) || network.to.contains(&node) {
            continue;
        }
        let Some(link) = at[node].iter().copied().find(|i| live[*i]) else {
            continue;
        };
        live[link] = false;
        let far = copper.links[link].far(node);
        left[node] -= 1;
        left[far] -= 1;
        open.push(far);
    }
    live
}
