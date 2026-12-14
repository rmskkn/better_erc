//! `DRAW-57` The same circuit drawn twice: propose one sheet used twice

use super::repeat::{End, Graph, Match, STEPS_MAX, Search, Sources};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::{PartClass, PartId, Subject, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw57;

const PARTS_MIN: Param = Param {
    name: "parts_min",
    default: 6.0,
    unit: "",
    doc: "fewest parts in each copy on sheets of their own, test points and jumpers not counted",
    choices: &[],
};

const ROW_PARTS_MIN: Param = Param {
    name: "row_parts_min",
    default: 10.0,
    unit: "",
    doc: "fewest parts in each copy when the copies share a sheet: smaller ones side by side are a row of cells \
          (dividers, mux channels, level shifter channels), no sheet of their own",
    choices: &[],
};

const SAME_MIN: Param = Param {
    name: "same_min",
    default: 0.85,
    unit: "",
    doc: "smallest share of the larger copy that matches the other, parts and pins",
    choices: &[],
};

const PLACES_MAX: Param = Param {
    name: "places_max",
    default: 8.0,
    unit: "",
    doc: "most parts on a signal net that a copy reaches through; a net to more is a bus or a shared signal",
    choices: &[],
};

/// Differences a finding lists before it counts the rest
const SHOWN_MAX: usize = 8;

static META: CheckMeta = CheckMeta {
    id: "DRAW-57",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[PARTS_MIN, ROW_PARTS_MIN, SAME_MIN, PLACES_MAX],
};

impl Check for Draw57 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Compares the board's circuits with each other as graphs, net names and designators ignored, from seed pairs of
    /// parts alike in class, pins and surroundings. Copies of `parts_min` parts and more (`row_parts_min` on one
    /// sheet) that match by `same_min` and more are reported together, with their differences. The instances of one
    /// sheet file are one drawing: only the first is looked at.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let parts_min = cx.param(&META, PARTS_MIN.name) as usize;
        let row_parts_min = cx.param(&META, ROW_PARTS_MIN.name) as usize;
        let same_min = cx.param(&META, SAME_MIN.name);
        let g = Graph::of(&Sources {
            view: cx.view(),
            classes: cx.classes(),
            values: cx.values(),
            power: cx.power(),
            places_max: cx.param(&META, PLACES_MAX.name) as usize,
        });
        let mut steps = 0;
        let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut found = Vec::new();
        for (a, b) in g.seeds() {
            if steps > STEPS_MAX {
                break;
            }
            if seen.contains(&(a, b)) {
                continue;
            }
            let m = Search::run(&g, a, b, &mut steps);
            for (x, y) in &m.pairs {
                seen.insert((*x, *y));
                seen.insert((*y, *x));
            }
            let least = if g.nodes[a].sheet == g.nodes[b].sheet {
                row_parts_min
            } else {
                parts_min
            };
            if circuit_parts(cx, &g, &m) >= least && m.same() >= same_min && !lanes(cx, &g, &m) {
                found.push(m);
            }
        }
        clusters(&found)
            .into_iter()
            .map(|(copies, matches)| finding(cx, &g, &copies, &matches))
            .collect()
    }
}

/// The pairs that count toward the size of a copy: test points, jumpers and net ties are probes and options, not
/// circuit
fn circuit_parts(cx: &Ctx, g: &Graph, m: &Match) -> usize {
    m.pairs
        .iter()
        .filter(|(a, _)| {
            !matches!(
                cx.classes().get(g.nodes[*a].part),
                PartClass::TestPoint | PartClass::Jumper | PartClass::NetTie
            )
        })
        .count()
}

/// Whether the copies are lanes of one block rather than two blocks: a port of each copy meets the other's at one
/// part drawn on the copies' sheet (SCL and SDA through one dual translator, CC1 and CC2 at one USB-C receptacle).
/// Lanes woven through shared parts cannot become a sheet of their own.
fn lanes(cx: &Ctx, g: &Graph, m: &Match) -> bool {
    let b = cx.board();
    let sides = m.sides();
    let own = sides.each_ref().map(|side| {
        side.iter()
            .map(|i| g.nodes[*i].part)
            .collect::<BTreeSet<PartId>>()
    });
    let sheets = sides
        .each_ref()
        .map(|side| side.first().map(|i| g.nodes[*i].sheet));
    let beside = |net: usize, k: usize| -> BTreeSet<PartId> {
        b.net(g.nets[net].net)
            .pins
            .iter()
            .map(|p| b.pin(*p))
            .filter(|pin| !own[k].contains(&pin.part))
            .filter(|pin| Some(pin_sheet(b, pin)) == sheets[k])
            .map(|pin| pin.part)
            .collect()
    };
    m.ports.iter().any(|(x, y)| {
        x != y
            && g.nets[*x].end == End::Signal
            && g.nets[*y].end == End::Signal
            && !beside(*x, 0).is_disjoint(&beside(*y, 1))
    })
}

/// The sheet a pin is drawn on: its unit's
fn pin_sheet(b: &erc_model::Board, pin: &erc_model::PinInst) -> erc_model::SheetId {
    let part = b.part(pin.part);
    part.units
        .iter()
        .find(|u| u.unit == pin.unit)
        .map_or(part.sheet, |u| u.sheet)
}

/// Matches grouped by the copies they share: a circuit drawn three times is one finding. Each group gives its copies
/// as node sets, and its matches.
fn clusters(found: &[Match]) -> Vec<(Vec<BTreeSet<usize>>, Vec<&Match>)> {
    let mut copies: Vec<BTreeSet<usize>> = Vec::new();
    let mut of_match: Vec<[usize; 2]> = Vec::new();
    for m in found {
        let ids = m.sides().map(|side| {
            let hit = copies
                .iter()
                .position(|c| 2 * c.intersection(&side).count() > c.len().min(side.len()));
            match hit {
                Some(i) => {
                    copies[i].extend(side);
                    i
                }
                None => {
                    copies.push(side);
                    copies.len() - 1
                }
            }
        });
        of_match.push(ids);
    }
    let mut root: Vec<usize> = (0..copies.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for [a, b] in &of_match {
        let (a, b) = (find(&mut root, *a), find(&mut root, *b));
        root[a.max(b)] = a.min(b);
    }
    let mut out: BTreeMap<usize, (Vec<usize>, Vec<&Match>)> = BTreeMap::new();
    for (m, [a, b]) in found.iter().zip(&of_match) {
        let r = find(&mut root, *a);
        let e = out.entry(r).or_default();
        for c in [a, b] {
            if !e.0.contains(c) {
                e.0.push(*c);
            }
        }
        e.1.push(m);
    }
    out.into_values()
        .map(|(ids, ms)| (ids.into_iter().map(|i| copies[i].clone()).collect(), ms))
        .collect()
}

/// `U401B`: the designator, with the unit letter for a part of several units
fn node_name(cx: &Ctx, g: &Graph, i: usize) -> String {
    let n = &g.nodes[i];
    let d = &cx.board().part(n.part).designator;
    match u8::try_from(n.unit) {
        Ok(u @ 1..=26) => format!("{d}{}", char::from(b'A' + u - 1)),
        _ => d.clone(),
    }
}

/// `C401, Q401, R401 to R406 and U401A`: names in natural order, runs of numbers joined
fn compact(mut names: Vec<String>) -> String {
    names.sort_by(|a, b| natural_cmp(a, b));
    names.dedup();
    let split = |s: &str| -> Option<(String, u64)> {
        let at = s.find(|c: char| c.is_ascii_digit())?;
        let (p, n) = s.split_at(at);
        Some((p.to_owned(), n.parse().ok()?))
    };
    let mut out: Vec<String> = Vec::new();
    let mut run: Option<(String, u64, u64, String, String)> = None;
    let close = |run: &mut Option<(String, u64, u64, String, String)>, out: &mut Vec<String>| {
        if let Some((_, lo, hi, first, last)) = run.take() {
            match hi - lo {
                0 => out.push(first),
                1 => out.extend([first, last]),
                _ => out.push(format!("{first} to {last}")),
            }
        }
    };
    for n in names {
        match (split(&n), &mut run) {
            (Some((p, k)), Some((rp, _, hi, _, last))) if *rp == p && k == *hi + 1 => {
                *hi = k;
                *last = n;
            }
            (Some((p, k)), _) => {
                close(&mut run, &mut out);
                run = Some((p, k, k, n.clone(), n));
            }
            (None, _) => {
                close(&mut run, &mut out);
                out.push(n);
            }
        }
    }
    close(&mut run, &mut out);
    crate::text::and_list(&out)
}

/// A copy in words: its parts and its sheets
fn copy_text(cx: &Ctx, g: &Graph, copy: &BTreeSet<usize>) -> String {
    let b = cx.board();
    let names = copy.iter().map(|i| node_name(cx, g, *i)).collect();
    let mut sheets: Vec<String> = copy
        .iter()
        .map(|i| b.sheet_path(g.nodes[*i].sheet))
        .collect();
    sheets.sort();
    sheets.dedup();
    format!("{} (sheet {})", compact(names), sheets.join(", "))
}

/// The short name of a net: its last path segment
fn net_name(cx: &Ctx, g: &Graph, net: usize) -> String {
    let full = &cx.board().net(g.nets[net].net).name;
    full.rsplit('/').next().unwrap_or(full).to_owned()
}

/// The differences of one match, each with what it could become in a sheet used twice; parts that differ the same
/// way in one line
fn differences(cx: &Ctx, g: &Graph, m: &Match) -> Vec<String> {
    let mut out = Vec::new();
    let value = |i: usize| {
        let t = &cx.values().get(g.nodes[i].part).text;
        if t.is_empty() {
            "no value".to_owned()
        } else {
            t.clone()
        }
    };
    let mut values: BTreeMap<(String, String), [Vec<String>; 2]> = BTreeMap::new();
    for (x, y) in &m.pairs {
        if !g.same_value(*x, *y) {
            let e = values.entry((value(*x), value(*y))).or_default();
            e[0].push(node_name(cx, g, *x));
            e[1].push(node_name(cx, g, *y));
        }
    }
    for ((vx, vy), [xs, ys]) in values {
        let verb = if xs.len() == 1 { "is" } else { "are" };
        out.push(format!(
            "{} {verb} {vx}, {} {verb} {vy} (a field of the sheet)",
            compact(xs),
            compact(ys)
        ));
    }
    for (x, y, role) in &m.moved {
        out.push(format!(
            "{} and {} pin {} on other nets (a port)",
            node_name(cx, g, *x),
            node_name(cx, g, *y),
            g.role(*role)
        ));
    }
    for (k, side) in m.extra.iter().enumerate() {
        if side.is_empty() {
            continue;
        }
        let names: Vec<String> = side.iter().map(|i| node_name(cx, g, *i)).collect();
        let what = if names.len() == 1 {
            "a part outside the sheet"
        } else {
            "parts outside the sheet"
        };
        out.push(format!(
            "{} only beside the {} copy ({what})",
            compact(names),
            ["first", "second"][k]
        ));
    }
    out
}

/// The ports whose names differ between the copies of a match: `LSET_A / LSET_B`
fn renamed_ports(cx: &Ctx, g: &Graph, m: &Match) -> Vec<String> {
    let mut out: Vec<String> = m
        .ports
        .iter()
        .filter(|(a, b)| a != b)
        .map(|(a, b)| {
            let (na, nb) = (net_name(cx, g, *a), net_name(cx, g, *b));
            let kind = match g.nets[*a].end {
                End::Ground | End::Rail => " (supply)",
                End::Hub | End::Signal => "",
            };
            (na, nb, kind)
        })
        .filter(|(na, nb, _)| na != nb)
        .map(|(na, nb, kind)| format!("{na} / {nb}{kind}"))
        .collect();
    out.sort_by(|a, b| natural_cmp(a, b));
    out.dedup();
    out
}

/// The part that names a copy in the fingerprint: the node with the most pins, then the first designator; a part
/// with a unit in another copy (the two halves of a dual op-amp) names neither
fn anchor(cx: &Ctx, g: &Graph, copy: &BTreeSet<usize>, all: &[BTreeSet<usize>]) -> Option<PartId> {
    let b = cx.board();
    let elsewhere = |p: PartId| {
        all.iter()
            .filter(|c| *c != copy)
            .flatten()
            .any(|i| g.nodes[*i].part == p)
    };
    copy.iter()
        .filter(|i| !elsewhere(g.nodes[**i].part))
        .min_by(|x, y| {
            g.pins(**y).cmp(&g.pins(**x)).then_with(|| {
                natural_cmp(
                    &b.part(g.nodes[**x].part).designator,
                    &b.part(g.nodes[**y].part).designator,
                )
            })
        })
        .map(|i| g.nodes[*i].part)
}

fn finding(cx: &Ctx, g: &Graph, copies: &[BTreeSet<usize>], matches: &[&Match]) -> Finding {
    let mut copies = copies.to_vec();
    let first = |c: &BTreeSet<usize>| {
        c.iter()
            .map(|i| node_name(cx, g, *i))
            .min_by(|a, b| natural_cmp(a, b))
            .unwrap_or_default()
    };
    copies.sort_by(|a, b| natural_cmp(&first(a), &first(b)));
    let listed: Vec<String> = copies.iter().map(|c| copy_text(cx, g, c)).collect();
    // Each match from the copy listed first, so that "the first copy" in its differences is the one listed first
    let rank = |side: &BTreeSet<usize>| copies.iter().position(|c| !c.is_disjoint(side));
    let matches: Vec<Match> = matches
        .iter()
        .map(|m| {
            let [a, b] = m.sides();
            if rank(&a) > rank(&b) {
                m.swapped()
            } else {
                (*m).clone()
            }
        })
        .collect();
    let mut diffs: Vec<String> = Vec::new();
    for d in matches.iter().flat_map(|m| differences(cx, g, m)) {
        if !diffs.contains(&d) {
            diffs.push(d);
        }
    }
    let mut ports: Vec<String> = matches
        .iter()
        .flat_map(|m| renamed_ports(cx, g, m))
        .collect();
    ports.sort_by(|a, b| natural_cmp(a, b));
    ports.dedup();
    let times = match copies.len() {
        2 => "twice".to_owned(),
        n => format!("{n} times"),
    };
    let same = matches.iter().map(|m| m.same()).fold(1.0, f64::min);
    let mut message = format!(
        "The same circuit is drawn {times}: {}",
        crate::text::and_list(&listed)
    );
    let fix = if diffs.is_empty() {
        message.push_str("; the copies are alike part for part");
        let mut fix =
            format!("draw the circuit once on a sheet of its own and place that sheet {times}");
        if !ports.is_empty() {
            fix += &format!("; its ports, named per copy: {}", shown(&ports));
        }
        fix
    } else {
        let alike = if same >= 1.0 {
            "wired alike part for part".to_owned()
        } else {
            format!("{:.0} % alike", 100.0 * same)
        };
        message += &format!("; {alike}, differences: {}", shown(&diffs));
        let mut fix = format!(
            "draw the circuit once as a sheet used {times}: a value that differs becomes a field, a net a port, and an extra part sits outside the sheet"
        );
        if !ports.is_empty() {
            fix += &format!("; ports named per copy: {}", shown(&ports));
        }
        fix
    };
    let anchors: BTreeSet<PartId> = copies
        .iter()
        .filter_map(|c| anchor(cx, g, c, &copies))
        .collect();
    // The copies' parts and the extra parts beside them, which the differences name
    let all: BTreeSet<PartId> = copies
        .iter()
        .flatten()
        .chain(matches.iter().flat_map(|m| m.extra.iter().flatten()))
        .map(|i| g.nodes[*i].part)
        .collect();
    let mut f = cx
        .finding(&META)
        .parts(anchors.iter().copied())
        .related_parts(all.into_iter().filter(|p| !anchors.contains(p)));
    for s in copies
        .iter()
        .flatten()
        .map(|i| g.nodes[*i].sheet)
        .collect::<BTreeSet<_>>()
    {
        f = f.related(Subject::Sheet(cx.board_id, s));
    }
    f.message(message)
        .input("DRAW-57.same", format!("{same:.3}"))
        .fix(fix)
        .build()
}

/// The first [`SHOWN_MAX`] items, then how many more
fn shown(items: &[String]) -> String {
    if items.len() <= SHOWN_MAX {
        return items.join("; ");
    }
    format!(
        "{}; and {} more",
        items[..SHOWN_MAX].join("; "),
        items.len() - SHOWN_MAX
    )
}

inventory::submit!(Registered(&Draw57));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, report_with};

    const CASE: &str = "draw-57_repeated_circuit";

    #[test]
    fn copies_on_sheets_of_their_own() {
        assert_eq!(
            fingerprints(&super::Draw57, CASE),
            ["DRAW-57:part C301|part C401", "DRAW-57:part Q101|part Q201"]
        );
    }

    #[test]
    fn near_copy_lists_its_differences() {
        let report = report_with(&super::Draw57, CASE, &crate::RunOptions::default());
        let near = report
            .findings
            .iter()
            .find(|f| f.message.contains("Q101"))
            .expect("the switches are near copies");
        let m = &near.message;
        assert!(m.contains("86 % alike"), "{m}");
        assert!(
            m.contains("R104 is 100R, R204 is 1k (a field of the sheet)"),
            "{m}"
        );
        assert!(
            m.contains("C202 only beside the second copy (a part outside the sheet)"),
            "{m}"
        );
        let exact = report
            .findings
            .iter()
            .find(|f| f.message.contains("C301"))
            .expect("the ladders are exact copies");
        assert!(
            exact.message.contains("alike part for part"),
            "{}",
            exact.message
        );
    }

    #[test]
    fn one_sheet_placed_twice_is_quiet() {
        let report = report_with(&super::Draw57, CASE, &crate::RunOptions::default());
        assert!(
            report.findings.iter().all(|f| !f.message.contains("D501")),
            "{:?}",
            report.findings
        );
    }

    #[test]
    fn row_of_cells_is_quiet() {
        assert!(fingerprints(&super::Draw57, "draw-57_cells_in_a_row").is_empty());
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-57.row_parts_min", 6.0).unwrap();
        assert_eq!(
            fingerprints_with(&super::Draw57, "draw-57_cells_in_a_row", &opts),
            ["DRAW-57:part Q11|part Q21|part Q31"]
        );
    }

    #[test]
    fn looser_match_is_kept_and_stricter_is_quiet() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-57.same_min", 0.9).unwrap();
        assert_eq!(
            fingerprints_with(&super::Draw57, CASE, &opts),
            ["DRAW-57:part C301|part C401"]
        );
    }
}
