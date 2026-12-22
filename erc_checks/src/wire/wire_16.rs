//! `WIRE-16` Bus mismatch: a net that is no member of the bus it joins, buses joined whose members differ

use super::bus_names::{BusName, Buses, NetName, buses, plain};
use super::pin_point::pins_at;
use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding, Location};
use erc_analysis::scene::Scene;
use erc_model::bus::{Bus, GroupMember};
use erc_model::{PinId, Pt, SheetId, Subject};
use std::collections::BTreeSet;

pub struct Wire16;

static META: CheckMeta = CheckMeta {
    id: "WIRE-16",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Drawing, Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// Members a message names before it only counts them
const SHOWN_MAX: usize = 4;

/// The tie that meets a point: a wire's end, a label, a pin or a sheet pin on it
fn tie_at(scene: &Scene, p: Pt) -> Option<usize> {
    let g = scene.geometry;
    scene.ties.iter().position(|t| {
        t.wires
            .iter()
            .any(|w| g.wires[*w].a == p || g.wires[*w].b == p)
            || t.labels.iter().any(|l| g.labels[*l].at == p)
            || t.pins
                .iter()
                .any(|r| g.symbols[r.symbol].pins[r.pin].at == p)
            || t.sheet_pins
                .iter()
                .any(|r| g.sheets[r.sheet].pins[r.pin].at == p)
    })
}

/// The names the labels and sheet pins on a tie give its net
fn names_of<'n>(scene: &Scene, tie: usize, names: &'n [NetName]) -> Vec<&'n NetName> {
    let (g, t) = (scene.geometry, &scene.ties[tie]);
    let labels = t.labels.iter().map(|l| g.labels[*l].at);
    let sheet_pins = t
        .sheet_pins
        .iter()
        .map(|r| g.sheets[r.sheet].pins[r.pin].at);
    let on: BTreeSet<Pt> = labels.chain(sheet_pins).collect();
    names.iter().filter(|n| on.contains(&n.at)).collect()
}

/// Whether a power symbol names the tie
fn has_power(scene: &Scene, tie: usize) -> bool {
    let pins = &scene.ties[tie].pins;
    pins.iter().any(|r| scene.geometry.symbols[r.symbol].power)
}

/// The placed parts' pins on a tie
fn part_pins(cx: &Ctx, scene: &Scene, sheet: SheetId, tie: usize) -> Vec<PinId> {
    let pins = scene.ties[tie].pins.iter();
    let points: BTreeSet<Pt> = pins
        .map(|r| scene.geometry.symbols[r.symbol].pins[r.pin].at)
        .collect();
    points
        .into_iter()
        .flat_map(|p| pins_at(cx.board(), scene, sheet, p))
        .collect()
}

/// `` `A[0..7]` and `A[8..15]` ``
fn quoted<'n>(names: impl IntoIterator<Item = &'n BusName>) -> String {
    let mut texts: Vec<String> = names.into_iter().map(|n| format!("`{}`", n.text)).collect();
    texts.sort_by(|a, b| erc_model::natural_cmp(a, b));
    texts.dedup();
    and_list(&texts)
}

/// A name at a bus that is none of its members, or a wire into the bus with no name at all
struct Stray<'n> {
    bus: usize,
    /// The label that names another net; `None` when nothing names it
    name: Option<&'n NetName>,
    pins: Vec<PinId>,
    at: Pt,
    /// The line of its bus entry in the file
    line: Option<u32>,
}

/// The nets drawn into each named bus that are not its members: through a bus entry, or a label on the bus itself.
/// One finding per tie and bus. A tie with a power symbol takes its name on purpose, and an entry on a wire with
/// no pin is unfinished drawing; both stay quiet.
fn strays<'n>(
    cx: &Ctx,
    scene: &Scene,
    sheet: SheetId,
    buses: &Buses,
    names: &'n [NetName],
) -> Vec<Stray<'n>> {
    let g = scene.geometry;
    let mut out = Vec::new();
    let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
    for e in &g.bus_entries {
        let (bus, wire_end) = match (buses.at(e.a), buses.at(e.b)) {
            (Some(b), None) => (b, e.b),
            (None, Some(b)) => (b, e.a),
            _ => continue,
        };
        let members = buses.members(bus);
        let Some(tie) = tie_at(scene, wire_end) else {
            continue;
        };
        if members.is_empty() || has_power(scene, tie) || !seen.insert((bus, tie)) {
            continue;
        }
        let own = names_of(scene, tie, names);
        if own.iter().any(|n| n.is_bus || members.contains(&n.text)) {
            continue;
        }
        let pins = part_pins(cx, scene, sheet, tie);
        let name = own.first().copied();
        if name.is_some() || !pins.is_empty() {
            out.push(Stray {
                bus,
                name,
                pins,
                at: wire_end,
                line: e.line,
            });
        }
    }
    for name in names.iter().filter(|n| !n.is_bus) {
        let Some(bus) = buses.at(name.at) else {
            continue;
        };
        let members = buses.members(bus);
        if !members.is_empty() && !members.contains(&name.text) {
            out.push(Stray {
                bus,
                name: Some(name),
                pins: Vec::new(),
                at: name.at,
                line: None,
            });
        }
    }
    out
}

/// The members of a group by the name KiCad matches them with, without the group's prefix
fn local_names(members: &[GroupMember]) -> Vec<String> {
    members
        .iter()
        .flat_map(|m| match m {
            GroupMember::Net(n) => vec![plain(n)],
            GroupMember::Vector { members, .. } => members.iter().map(|n| plain(n)).collect(),
        })
        .collect()
}

/// What two bus names joined on one bus make of each other's members
enum Match {
    /// Which members of the first the second carries on, in member order
    Carried(Vec<bool>),
    /// Two ranges of one name that start at different indices: KiCad joins them by position, not by name
    Shifted,
    /// A vector and a group, or groups that share no name but hold ranges: not judged
    Unknown,
}

fn matched(a: &Bus, b: &Bus) -> Match {
    match (a, b) {
        (
            Bus::Vector {
                prefix: pa,
                members: ma,
            },
            Bus::Vector {
                prefix: pb,
                members: mb,
            },
        ) => {
            if pa == pb && ma.first() != mb.first() {
                Match::Shifted
            } else {
                Match::Carried((0..ma.len()).map(|i| i < mb.len()).collect())
            }
        }
        (Bus::Group { members: ma, .. }, Bus::Group { members: mb, .. }) => {
            let (la, lb) = (local_names(ma), local_names(mb));
            let carried: Vec<bool> = la.iter().map(|n| lb.contains(n)).collect();
            let vector = |m: &GroupMember| matches!(m, GroupMember::Vector { .. });
            // Ranges of different names inside groups can still join by position
            if !carried.contains(&true) && ma.iter().chain(mb).any(vector) {
                Match::Unknown
            } else {
                Match::Carried(carried)
            }
        }
        _ => Match::Unknown,
    }
}

/// What is wrong between the names of one bus
struct Conflict {
    text: String,
    fix: &'static str,
}

/// The first pair of ranges that KiCad joins shifted. Two local labels only name the wires of their sheet; the join
/// by position happens where one of them is a sheet pin or a hierarchical label.
fn shifted(names: &[BusName]) -> Option<Conflict> {
    for (i, a) in names.iter().enumerate() {
        for b in &names[i + 1..] {
            if !(a.is_port() || b.is_port()) || !matches!(matched(&a.bus, &b.bus), Match::Shifted) {
                continue;
            }
            let (ma, mb) = (a.bus.member_names(), b.bus.member_names());
            let (Some(first), Some(other)) = (ma.first(), mb.first()) else {
                continue;
            };
            return Some(Conflict {
                text: format!(
                    "{} are one bus here, and KiCad joins their members by position across the sheet pin: `{}` \
                     meets `{}`",
                    quoted([a, b]),
                    plain(first),
                    plain(other)
                ),
                fix: "give the sheet pin and the bus one range, and take the members a sheet needs off with bus entries",
            });
        }
    }
    None
}

/// The members of one name that no other name on the bus carries on and no label on the sheet picks up
fn open_members(names: &[BusName], labels: &[NetName]) -> Option<Conflict> {
    if names.len() < 2 {
        return None;
    }
    let mut parts = Vec::new();
    for a in names {
        let others = names.iter().filter(|b| b.label != a.label);
        let mut carried = vec![false; a.bus.member_names().len()];
        for b in others {
            match matched(&a.bus, &b.bus) {
                Match::Carried(by) => carried.iter_mut().zip(by).for_each(|(c, by)| *c |= by),
                Match::Shifted | Match::Unknown => return None,
            }
        }
        let open: Vec<String> = a
            .bus
            .member_names()
            .iter()
            .map(|m| plain(m))
            .zip(carried)
            .filter(|(m, carried)| !carried && !labels.iter().any(|l| l.text == *m))
            .map(|(m, _)| m)
            .collect();
        if !open.is_empty() {
            let quoted = open.iter().take(SHOWN_MAX).map(|m| format!("`{m}`"));
            let mut shown: Vec<String> = quoted.collect();
            if open.len() > SHOWN_MAX {
                shown.push(format!("{} more", open.len() - SHOWN_MAX));
            }
            parts.push(format!("{} of `{}`", and_list(&shown), a.text));
        }
    }
    if parts.is_empty() {
        return None;
    }
    parts.dedup();
    Some(Conflict {
        text: format!(
            "{} are one bus here, but their members differ: nothing on it takes {}",
            quoted(names),
            and_list(&parts)
        ),
        fix: "define the bus with the same members at both ends",
    })
}

fn entry_location(scene: &Scene, at: Pt, line: Option<u32>) -> Location {
    Location {
        file: scene.geometry.file.clone(),
        what: "bus entry".to_owned(),
        line,
        at: Some((at.x as f64 / 1e6, at.y as f64 / 1e6)),
        related: None,
    }
}

/// The finding on a net drawn into a bus it is no member of
fn stray_finding(cx: &Ctx, scene: &Scene, sheet: Subject, buses: &Buses, s: &Stray) -> Finding {
    let bus = quoted(buses.names(s.bus));
    let f = cx
        .finding(&META)
        .subject(sheet)
        .key(format!("{} {}", s.at.x, s.at.y));
    match s.name {
        Some(n) => f
            .subject(Subject::Label(cx.board_id, n.label))
            .related_nets(cx.board().label(n.label).net)
            .message(format!(
                "`{}` is drawn into bus {bus} at {} and is no member of it: it does not connect through the bus",
                n.text,
                cx.units().xy(s.at.x, s.at.y)
            ))
            .fix("name the wire as a member of the bus, or add the member to the bus")
            .build(),
        None => f
            .pins(s.pins.iter().copied())
            .location(entry_location(scene, s.at, s.line))
            .message(format!(
                "the wire of {} enters bus {bus} at {} with no label: it is joined to no member",
                pin_list(cx, &s.pins),
                cx.units().xy(s.at.x, s.at.y)
            ))
            .fix("label the wire with the member it carries, or remove the bus entry")
            .build(),
    }
}

impl Check for Wire16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet file: every net drawn into a bus against the members of the bus's names, then the names on one bus
    /// against each other. A bus without a name has no members to compare with.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let Some(id) = scene.sheet else { continue };
            if scene.geometry.buses.is_empty() {
                continue;
            }
            let sheet = Subject::Sheet(cx.board_id, id);
            let (buses, names) = buses(cx.board(), scene.geometry, id);
            for s in strays(cx, scene, id, &buses, &names) {
                out.push(stray_finding(cx, scene, sheet, &buses, &s));
            }
            for bus in buses.named() {
                let on = buses.names(bus);
                let Some(c) = shifted(on).or_else(|| open_members(on, &names)) else {
                    continue;
                };
                let f = cx
                    .finding(&META)
                    .subject(sheet)
                    .key(scene.geometry.buses[bus].uuid.clone());
                let f = on
                    .iter()
                    .fold(f, |f, n| f.subject(Subject::Label(cx.board_id, n.label)));
                out.push(f.message(c.text).fix(c.fix).build());
            }
        }
        out
    }
}

inventory::submit!(Registered(&Wire16));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_members() {
        // D8 at an entry of D[0..7], R3's entry without a label, the memory's extra address line and the sheet pin
        // that takes the upper byte. The renamed bus, the split group and a power symbol at an entry stay quiet
        assert_eq!(
            crate::testing::fingerprints(&Wire16, "wire-16_bus_members"),
            [
                "WIRE-16:label A[0..3]|label A[0..4]|sheet /",
                "WIRE-16:label D8|sheet /",
                "WIRE-16:label Q[0..7]|label Q[4..7]|sheet /",
                "WIRE-16:pin R3.1|sheet /",
            ]
        );
    }

    #[test]
    fn members_match_by_position_or_by_local_name() {
        let bus = |t: &str| Bus::parse(t).expect("a bus name");
        let carried = |a: &str, b: &str| match matched(&bus(a), &bus(b)) {
            Match::Carried(c) => Some(c.iter().filter(|c| **c).count()),
            Match::Shifted | Match::Unknown => None,
        };
        assert_eq!(carried("D[0..7]", "DATA[0..7]"), Some(8));
        assert_eq!(carried("A[0..4]", "A[0..3]"), Some(4));
        assert_eq!(carried("USB1{DP DM}", "USB2{DP DM ID}"), Some(2));
        assert_eq!(carried("D[0..1]", "X{D0 D1}"), None);
        assert!(matches!(
            matched(&bus("D[8..15]"), &bus("D[0..15]")),
            Match::Shifted
        ));
    }
}
