//! `DRAW-59` Bus broken out into net labels on a sheet where wires would join the parts

use super::{MM, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding, Location};
use erc_analysis::scene::Scene;
use erc_model::geometry::{Dir, DrawnWire, Segment};
use erc_model::{LabelKind, PinId, Pt};

pub struct Draw59;

const MEMBERS_MIN: Param = Param {
    name: "members_min",
    default: 2.0,
    unit: "",
    doc: "fewest labels a breakout must have to be reported",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-59",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[MEMBERS_MIN],
};

/// One member of a breakout: its label on the stub and the tie its name reaches on the sheet
struct Member {
    label: usize,
    place: Option<usize>,
}

/// The bus segments joined into buses, by index of the bus each segment is in
fn buses(segments: &[DrawnWire]) -> Vec<usize> {
    let mut of: Vec<usize> = (0..segments.len()).collect();
    let touch = |a: &DrawnWire, b: &DrawnWire| a.segment().touches(b.segment());
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..segments.len() {
            for j in 0..i {
                if of[i] != of[j] && touch(&segments[i], &segments[j]) {
                    let (keep, drop) = (of[i].min(of[j]), of[i].max(of[j]));
                    of.iter_mut()
                        .filter(|o| **o == drop)
                        .for_each(|o| *o = keep);
                    changed = true;
                }
            }
        }
    }
    of
}

/// The tie whose wire ends or label anchor is at `p`
fn tie_at(scene: &Scene, p: Pt) -> Option<usize> {
    let g = scene.geometry;
    scene.ties.iter().position(|t| {
        let wire = t
            .wires
            .iter()
            .any(|w| g.wires[*w].a == p || g.wires[*w].b == p);
        wire || t.labels.iter().any(|l| g.labels[*l].at == p)
    })
}

/// A breakout stub: no pins, no sheet pins, a local label naming the member
fn stub_label(scene: &Scene, tie: usize) -> Option<usize> {
    let t = &scene.ties[tie];
    if !t.pins.is_empty() || !t.sheet_pins.is_empty() {
        return None;
    }
    let labels = scene.geometry.labels.iter().enumerate();
    let mut own = labels.filter(|(i, l)| t.labels.contains(i) && l.kind == LabelKind::Local);
    own.next().map(|(i, _)| i)
}

/// The breakouts of each bus: the stub ties at the wire end of its entries, with their labels
fn breakouts(scene: &Scene) -> Vec<(usize, Vec<(usize, usize)>)> {
    let g = scene.geometry;
    let of = buses(&g.buses);
    let mut out: Vec<(usize, Vec<(usize, usize)>)> = Vec::new();
    for e in &g.bus_entries {
        let on_bus = |p: Pt| g.buses.iter().position(|b| b.segment().contains(p));
        let (bus, wire_end) = match (on_bus(e.a), on_bus(e.b)) {
            (Some(b), None) => (of[b], e.b),
            (None, Some(b)) => (of[b], e.a),
            _ => continue,
        };
        let Some(tie) = tie_at(scene, wire_end) else {
            continue;
        };
        let Some(label) = stub_label(scene, tie) else {
            continue;
        };
        match out.iter_mut().find(|(b, _)| *b == bus) {
            Some((_, stubs)) if !stubs.iter().any(|(t, _)| *t == tie) => stubs.push((tie, label)),
            Some(_) => {}
            None => out.push((bus, vec![(tie, label)])),
        }
    }
    out
}

/// The one tie other than the stubs that carries a local label of this name, when it has pins
fn place(scene: &Scene, stubs: &[usize], name: &str) -> Option<usize> {
    let g = scene.geometry;
    let named = |t: &erc_analysis::scene::Tie| {
        t.labels.iter().any(|l| {
            let l = &g.labels[*l];
            l.kind == LabelKind::Local && l.text.text == name
        })
    };
    let mut ties = (0..scene.ties.len()).filter(|t| !stubs.contains(t) && named(&scene.ties[*t]));
    let one = ties.next()?;
    let pinned = !scene.ties[one].pins.is_empty();
    (ties.next().is_none() && pinned).then_some(one)
}

/// The bus's name: a label anchored on it, else where it starts
fn bus_name(scene: &Scene, bus: usize) -> (String, Pt) {
    let g = scene.geometry;
    let of = buses(&g.buses);
    let segments: Vec<Segment> = (0..g.buses.len())
        .filter(|i| of[*i] == bus)
        .map(|i| g.buses[i].segment())
        .collect();
    let named = g
        .labels
        .iter()
        .find(|l| segments.iter().any(|s| s.contains(l.at)));
    match named {
        Some(l) => (l.text.text.clone(), l.at),
        None => {
            let a = segments.first().map_or(Pt::new(0, 0), |s| s.a);
            (format!("at {}", erc_analysis::scene::place(a)), a)
        }
    }
}

/// The side each member's pin leaves its part, by part: a part reached on opposite sides (an IC's left and right
/// pins, a header's two rows) needs a breakout on each side, which labels serve better
fn opposite_sides(scene: &Scene, places: &[usize]) -> bool {
    let g = scene.geometry;
    let mut sides: Vec<(usize, Dir)> = Vec::new();
    for t in places {
        for p in &scene.ties[*t].pins {
            let out = g.symbols[p.symbol].pins[p.pin].outward;
            if sides
                .iter()
                .any(|(s, d)| *s == p.symbol && *d == out.opposite())
            {
                return true;
            }
            sides.push((p.symbol, out));
        }
    }
    false
}

/// The first pin of a tie on a placed part, power symbols left out, as the board's pin and its name `U601.3`
fn first_pin(cx: &Ctx, scene: &Scene, tie: usize) -> Option<(PinId, String)> {
    let (g, b) = (scene.geometry, cx.board());
    scene.ties[tie].pins.iter().find_map(|p| {
        let s = &g.symbols[p.symbol];
        if s.power {
            return None;
        }
        let number = &s.pins[p.pin].number;
        let part = b.part_by_designator(&s.reference)?;
        let pin = b
            .part(part)
            .pins
            .iter()
            .copied()
            .find(|q| b.pin(*q).number == *number)?;
        Some((pin, format!("{}.{number}", s.reference)))
    })
}

impl Check for Draw59 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the bus entries whose wire side is a stub with a local label and nothing else. A bus breakout is
    /// reported when it has `members_min` such labels or more and each label's name is picked up at exactly one other
    /// place on the sheet, a wire, pin or label group with pins on it. Members that reach one part on opposite sides
    /// keep their labels.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let members_min = cx.param(&META, MEMBERS_MIN.name).max(1.0) as usize;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            for (bus, stubs) in breakouts(scene) {
                let ties: Vec<usize> = stubs.iter().map(|(t, _)| *t).collect();
                let members: Vec<Member> = stubs
                    .iter()
                    .map(|(_, l)| Member {
                        label: *l,
                        place: place(scene, &ties, &g.labels[*l].text.text),
                    })
                    .collect();
                let places: Option<Vec<usize>> = members.iter().map(|m| m.place).collect();
                let Some(places) = places.filter(|_| members.len() >= members_min) else {
                    continue;
                };
                if opposite_sides(scene, &places) {
                    continue;
                }
                let (name, at) = bus_name(scene, bus);
                let mut pins: Vec<PinId> = Vec::new();
                let mut reached: Vec<String> = Vec::new();
                for (m, place) in members.iter().zip(&places) {
                    let label = &g.labels[m.label].text.text;
                    match first_pin(cx, scene, *place) {
                        Some((pin, name)) => {
                            reached.push(format!("{label} at {name}"));
                            pins.push(pin);
                        }
                        None => reached.push(label.clone()),
                    }
                }
                let sheet = sheet_subject(cx, scene);
                out.push(
                    cx.finding(&META)
                        .subject(sheet)
                        .item(sheet, format!("bus {name}"))
                        .related_pins(pins)
                        .location(Location {
                            file: g.file.clone(),
                            what: format!("bus {name}"),
                            line: None,
                            at: Some((at.x as f64 / MM, at.y as f64 / MM)),
                            related: None,
                        })
                        .message(format!(
                            "bus {name} breaks out into {} labels, each picked up at one place on the sheet: {}",
                            members.len(),
                            reached.join(", ")
                        ))
                        .fix(
                            "wire each member from its bus entry to the pin it reaches, with the breakout beside \
                             the parts; keep the bus between sheets",
                        )
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw59));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw59, "draw-59_bus_breakout_labels"),
            ["DRAW-59:item bus C[0..2]|sheet /"]
        );
    }
}
