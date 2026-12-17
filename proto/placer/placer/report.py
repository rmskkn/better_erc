"""Score and report: every part with the rule that placed it, each cluster's escape result, and the hand placement
measured the same way."""

from __future__ import annotations

import math
from dataclasses import asdict, dataclass, field

from .cluster import Cluster
from .model import Board, rects_overlap
from .roles import Netlist
from .route import RouteResult

Placement = dict[str, tuple[float, float, float]]


def snapshot(board: Board) -> Placement:
    return {r: (p.x, p.y, p.rot) for r, p in board.parts.items()}


def restore(board: Board, pl: Placement) -> None:
    for r, (x, y, rot) in pl.items():
        p = board.parts[r]
        p.x, p.y, p.rot = x, y, rot


def relation_dist(board: Board, c: Cluster, ref: str) -> float | None:
    """Distance from the part's pad to the target pad its primary pull names, mm."""
    rel = c.relations.get(ref)
    if rel is None or not rel.pulls:
        return None
    pl = rel.pulls[0]
    part = board.parts[ref]
    tref, tpad = pl.target
    t = board.parts[tref]
    if tpad:
        tx, ty = _mean([t.pad_pos(p) for p in t.pads if p.number == tpad])
    else:
        tx, ty = t.x, t.y
    pads = [p for p in part.pads if p.number == pl.pad]
    if not pads:
        return None
    return min(math.hypot(x - tx, y - ty) for x, y in (part.pad_pos(p) for p in pads))


def _mean(pts: list[tuple[float, float]]) -> tuple[float, float]:
    return sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts)


def hpwl(board: Board, refs: list[str]) -> float:
    """Half-perimeter wire length of the nets inside a set of parts, rails left out."""
    nl_nets: dict[str, list[tuple[float, float]]] = {}
    for r in refs:
        part = board.parts[r]
        for p in part.pads:
            if p.net:
                nl_nets.setdefault(p.net, []).append(part.pad_pos(p))
    total = 0.0
    for pts in nl_nets.values():
        if len(pts) > 1:
            xs = [x for x, _ in pts]
            ys = [y for _, y in pts]
            total += max(xs) - min(xs) + max(ys) - min(ys)
    return total


@dataclass
class PartLine:
    ref: str
    rule: str
    rank: int
    target: str
    text: str
    dist: float | None
    hand_dist: float | None
    violation: bool
    hand_violation: bool


@dataclass
class ClusterScore:
    name: str
    sheet: str
    anchor: str
    size: tuple[float, float]
    hand_size: tuple[float, float]
    parts: list[PartLine] = field(default_factory=list)
    escape: dict[int, dict] = field(default_factory=dict)
    hand_escape: dict[int, dict] = field(default_factory=dict)
    unplaced: list[str] = field(default_factory=list)
    walls: dict[str, list[str]] = field(default_factory=dict)
    hpwl: float = 0.0
    hand_hpwl: float = 0.0


def escape_summary(res: RouteResult, nl: Netlist) -> dict:
    rails = [n for n in res.failed if nl.power(n) or nl.ground(n)]
    signals = [n for n in res.failed if n not in rails]
    return {
        "nets": len(res.nets),
        "routed": res.routed,
        "failed_signals": signals,
        "failed_rails": rails,
        "vias": res.vias,
        "length": round(res.length, 1),
    }


def score_cluster(board: Board, c: Cluster, hand: Placement, placed: Placement) -> ClusterScore:
    bb = c.bbox(board)
    restore(board, hand)
    hb = c.bbox(board)
    hand_d = {r: relation_dist(board, c, r) for r in c.relations}
    hand_h = hpwl(board, c.members)
    restore(board, placed)
    s = ClusterScore(
        name=c.name,
        sheet=c.sheet,
        anchor=c.anchor,
        size=(round(bb[2] - bb[0], 1), round(bb[3] - bb[1], 1)),
        hand_size=(round(hb[2] - hb[0], 1), round(hb[3] - hb[1], 1)),
        unplaced=list(c.unplaced),
        walls=dict(c.walls),
        hpwl=round(hpwl(board, c.members), 1),
        hand_hpwl=round(hand_h, 1),
    )
    s.parts.append(
        PartLine(
            c.anchor, "anchor" if not c.rest else "rest", 1, "", f"{c.anchor}: cluster anchor", None, None, False, False
        )
    )
    for ref, rel in sorted(c.relations.items(), key=lambda kv: (kv[1].rule.rank, kv[1].rule.order, kv[0])):
        d = relation_dist(board, c, ref)
        hd = hand_d[ref]
        lim = rel.rule.max_dist
        text = rel.explain()
        if ref in c.unplaced:
            text += ", not placed"
        elif ref in c.walls:
            text += ", walls off " + ", ".join(c.walls[ref])
        s.parts.append(
            PartLine(
                ref=ref,
                rule=rel.rule.key,
                rank=rel.rule.rank,
                target=f"{rel.target[0]}.{rel.target[1]}",
                text=text,
                dist=None if d is None else round(d, 2),
                hand_dist=None if hd is None else round(hd, 2),
                violation=d is not None and d > lim,
                hand_violation=hd is not None and hd > lim,
            )
        )
    return s


@dataclass
class Score:
    clusters: int
    parts: int
    placed: int
    unplaced: int
    overlaps: int
    violations: int
    hand_violations: int
    walls: int
    hpwl: float
    hand_hpwl: float
    block_area: float
    hand_area: float
    escape: dict[int, dict]
    hand_escape: dict[int, dict]
    median_dist: float | None
    hand_median_dist: float | None


def total(scores: list[ClusterScore], overlaps: int) -> Score:
    lines = [p for s in scores for p in s.parts if p.rule not in ("anchor", "rest")]

    def esc(key: str) -> dict[int, dict]:
        out: dict[int, dict] = {}
        for s in scores:
            for layers, e in getattr(s, key).items():
                t = out.setdefault(
                    layers,
                    {"nets": 0, "routed": 0, "failed_signals": 0, "failed_rails": 0, "vias": 0, "clean_clusters": 0},
                )
                t["nets"] += e["nets"]
                t["routed"] += e["routed"]
                t["failed_signals"] += len(e["failed_signals"])
                t["failed_rails"] += len(e["failed_rails"])
                t["vias"] += e["vias"]
                t["clean_clusters"] += not e["failed_signals"]
        return out

    def median(xs: list[float]) -> float | None:
        xs = sorted(xs)
        return round(xs[len(xs) // 2], 2) if xs else None

    return Score(
        clusters=len(scores),
        parts=sum(len(s.parts) for s in scores),
        placed=sum(len(s.parts) - len(s.unplaced) for s in scores),
        unplaced=sum(len(s.unplaced) for s in scores),
        overlaps=overlaps,
        violations=sum(p.violation for p in lines),
        hand_violations=sum(p.hand_violation for p in lines),
        walls=sum(len(s.walls) for s in scores),
        hpwl=round(sum(s.hpwl for s in scores), 1),
        hand_hpwl=round(sum(s.hand_hpwl for s in scores), 1),
        block_area=round(sum(s.size[0] * s.size[1] for s in scores), 1),
        hand_area=round(sum(s.hand_size[0] * s.hand_size[1] for s in scores), 1),
        escape=esc("escape"),
        hand_escape=esc("hand_escape"),
        median_dist=median([p.dist for p in lines if p.dist is not None]),
        hand_median_dist=median([p.hand_dist for p in lines if p.hand_dist is not None]),
    )


def overlaps(board: Board, clusters: list[Cluster]) -> list[tuple[str, str]]:
    """Pairs of placed parts whose courtyards overlap, across all blocks and the board's fixed parts."""
    refs = [r for c in clusters for r in c.members if r not in c.unplaced]
    refs += [r for r, p in board.parts.items() if p.locked]
    rs = [(r, board.parts[r].court_world()) for r in refs]
    rs.sort(key=lambda t: t[1][0])
    out = []
    for i, (a, ra) in enumerate(rs):
        for b, rb in rs[i + 1 :]:
            if rb[0] >= ra[2]:
                break
            if rects_overlap(ra, rb) and not (board.parts[a].locked and board.parts[b].locked):
                out.append((a, b))
    return out


def _esc_line(e: dict) -> str:
    if not e:
        return "not run"
    out = f"{e['routed']}/{e['nets']} nets, {e['vias']} vias"
    if e["failed_signals"]:
        out += "; signals failing: " + ", ".join(e["failed_signals"])
    if e["failed_rails"]:
        out += "; rails failing: " + ", ".join(e["failed_rails"])
    return out


def markdown(score: Score, scores: list[ClusterScore], source: str, hand_placed: bool) -> str:
    lines = [
        f"# Placer report: {source}",
        "",
        "Mode 1, cluster pass: one block per anchor, laid out beyond the board's right edge.",
        "",
    ]
    if not hand_placed:
        lines += [
            "The input is not placed by hand: most free parts sit outside the outline. The hand column measures that spread.",
            "",
        ]
    lines += ["| Measure | Placer | Hand |", "|---|---|---|"]
    lines.append(f"| Clusters | {score.clusters} | |")
    lines.append(f"| Parts placed | {score.placed}/{score.parts} | |")
    lines.append(f"| Courtyard overlaps | {score.overlaps} | |")
    lines.append(f"| Rule distance violations | {score.violations} | {score.hand_violations} |")
    lines.append(f"| Median part-to-target distance, mm | {score.median_dist} | {score.hand_median_dist} |")
    lines.append(f"| Parts that wall off a net | {score.walls} | |")
    lines.append(f"| In-cluster HPWL, mm | {score.hpwl} | {score.hand_hpwl} |")
    lines.append(f"| Cluster bounding-box area, mm2 | {score.block_area} | {score.hand_area} |")
    for layers in sorted(score.escape):
        e = score.escape[layers]
        h = score.hand_escape.get(layers)
        hand = (
            f"{h['routed']}/{h['nets']}, {h['failed_signals']} signals failing, {h['clean_clusters']} clean"
            if h
            else ""
        )
        lines.append(
            f"| Escape {layers}L: routed nets | {e['routed']}/{e['nets']}, {e['failed_signals']} signals failing, "
            f"{e['clean_clusters']} clean clusters, {e['vias']} vias | {hand} |"
        )
    lines.append("")
    for s in scores:
        lines.append(f"## {s.name} ({s.sheet})")
        lines.append("")
        lines.append(
            f"{s.size[0]} x {s.size[1]} mm (hand: spread over {s.hand_size[0]} x {s.hand_size[1]} mm), {len(s.parts)} part{'s' if len(s.parts) != 1 else ''}."
        )
        for layers in sorted(s.escape):
            hand = f" Hand: {_esc_line(s.hand_escape[layers])}." if layers in s.hand_escape else ""
            lines.append(f"Escape {layers}L: {_esc_line(s.escape[layers])}.{hand}")
        lines.append("")
        for p in s.parts:
            d = "" if p.dist is None else f", {p.dist} mm"
            h = "" if p.hand_dist is None else f" (hand {p.hand_dist} mm)"
            flag = " VIOLATION" if p.violation else ""
            lines.append(f"- {p.text}{d}{h}{flag}")
        lines.append("")
    return "\n".join(lines)


def as_json(score: Score, scores: list[ClusterScore]) -> dict:
    return {"score": asdict(score), "clusters": [asdict(s) for s in scores]}
