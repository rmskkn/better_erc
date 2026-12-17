"""Mode 1, the cluster pass: one block per anchor, built in cascade order around the anchor's pins.

Every satellite goes to the cluster of the anchor its strongest relation names. Parts with no relation join a
cluster through a short net (rule `attached`); the rest form small clusters per sheet (rule `rest`). Each block
is built in its own frame: the anchor sits at the origin, each satellite takes the cheapest legal spot found on a
grid around its targets. Legal means no courtyard overlap and no part over another pin's escape channel.
"""

from __future__ import annotations

import math
from dataclasses import dataclass, field

from .model import Board, Part, Rect, rect_union, rects_overlap
from .reach import ReachMap
from .roles import RULES, Cascade, Netlist, Pull, Relation, parse_value

STEP = 0.25
"""Search grid of satellite positions, mm."""
ESCAPE_DEPTH = 1.0
"""Depth of the escape channel kept free in front of each anchor pin, beyond the courtyard, mm."""
SEARCH_MAX = 32.0
"""Largest search radius around a satellite's target before it is reported unplaced, mm."""
ATTACH_DEGREE_MAX = 4
"""A part with no relation joins a cluster only through a net of at most this many pads."""
ROTATIONS = (0.0, 90.0, 180.0, 270.0)
REACH_CHECKS_MAX = 40
"""Spots tried for escape room per satellite before it takes the cheapest spot and reports what it walls off."""


@dataclass
class Channel:
    rect: Rect
    net: str
    pin: str


@dataclass
class Cluster:
    name: str
    anchor: str
    sheet: str
    members: list[str]
    relations: dict[str, Relation] = field(default_factory=dict)
    rest: bool = False
    unplaced: list[str] = field(default_factory=list)
    walls: dict[str, list[str]] = field(default_factory=dict)
    channels: list[Channel] = field(default_factory=list)

    def bbox(self, board: Board) -> Rect:
        r = None
        for ref in self.members:
            r = rect_union(r, board.parts[ref].court_world())
        assert r is not None, "a cluster has at least its anchor"
        return r


def build_clusters(board: Board) -> list[Cluster]:
    """Assigns every free part to a cluster; placement is left to `place_cluster`."""
    cas = Cascade(board)
    rels = cas.run()
    nl = cas.nl
    clusters: dict[str, Cluster] = {}
    for a in sorted(nl.anchors):
        p = board.parts[a]
        clusters[a] = Cluster(name=a, anchor=a, sheet=p.sheet, members=[a])
    of: dict[str, str] = {a: a for a in nl.anchors}
    for ref in sorted(rels):
        rel = rels[ref]
        clusters[rel.anchor].members.append(ref)
        clusters[rel.anchor].relations[ref] = rel
        of[ref] = rel.anchor
    attach(nl, clusters, of)
    rest = [r for r in sorted(nl.free) if r not in of]
    for c in rest_clusters(nl, rest):
        clusters[c.name] = c
    return list(clusters.values())


def attach(nl: Netlist, clusters: dict[str, Cluster], of: dict[str, str]) -> None:
    """Parts with no relation join the cluster they share short nets with, in rounds, so chains follow."""
    for _ in range(3):
        added = {}
        for ref in sorted(nl.free):
            if ref in of:
                continue
            part = nl.board.parts[ref]
            votes: dict[str, list[Pull]] = {}
            for p in part.pads:
                if not p.net or nl.power(p.net) or nl.ground(p.net) or nl.degree(p.net) > ATTACH_DEGREE_MAX:
                    continue
                for r, n in nl.nets[p.net]:
                    if r != ref and r in of:
                        votes.setdefault(of[r], []).append(Pull(p.number, (r, n), 1.0))
            if not votes:
                continue
            best = max(sorted(votes), key=lambda c: (len(votes[c]), clusters[c].sheet == part.sheet))
            pulls = votes[best]
            added[ref] = (
                best,
                Relation(ref, RULES["attached"], clusters[best].anchor, pulls[0].target, pulls, strength=len(pulls)),
            )
        if not added:
            return
        for ref, (c, rel) in added.items():
            clusters[c].members.append(ref)
            clusters[c].relations[ref] = rel
            of[ref] = c


def rest_clusters(nl: Netlist, refs: list[str]) -> list[Cluster]:
    """Leftovers per sheet, split into connected groups by their signal nets; lone parts of a sheet share one."""
    by_sheet: dict[str, list[str]] = {}
    for r in refs:
        by_sheet.setdefault(nl.board.parts[r].sheet, []).append(r)
    out = []
    for sheet, members in sorted(by_sheet.items()):
        parent = {r: r for r in members}

        def find(r: str, parent: dict[str, str] = parent) -> str:
            while parent[r] != r:
                parent[r] = parent[parent[r]]
                r = parent[r]
            return r

        by_net: dict[str, list[str]] = {}
        for r in members:
            for n in nl.board.parts[r].nets:
                if not nl.power(n) and not nl.ground(n) and nl.degree(n) <= 8:
                    by_net.setdefault(n, []).append(r)
        for rs in by_net.values():
            for r in rs[1:]:
                parent[find(r)] = find(rs[0])
        groups: dict[str, list[str]] = {}
        for r in members:
            groups.setdefault(find(r), []).append(r)
        lone = [g[0] for g in groups.values() if len(g) == 1]
        multi = [g for g in groups.values() if len(g) > 1]
        if lone:
            multi.append(lone)
        leaf = sheet.strip("/") or "root"
        for i, g in enumerate(sorted(multi, key=lambda g: -len(g))):
            g.sort(key=lambda r: -area(nl.board.parts[r]))
            c = Cluster(name=f"{leaf} rest {i + 1}", anchor=g[0], sheet=sheet, members=list(g), rest=True)
            for r in g[1:]:
                pulls = [
                    Pull(p.number, (o, n), 0.2 if nl.power(p.net) or nl.ground(p.net) else 1.0)
                    for p in nl.board.parts[r].pads
                    if p.net
                    for o, n in nl.nets[p.net]
                    if o in g and o != r
                ][:12]
                c.relations[r] = Relation(r, RULES["rest"], g[0], (g[0], ""), pulls)
            out.append(c)
    return out


def area(part: Part) -> float:
    c = part.court
    return (c[2] - c[0]) * (c[3] - c[1])


def channels(board: Board, ref: str) -> list[Channel]:
    """Escape channels in front of each connected pad near the courtyard edge, in board coordinates."""
    part = board.parts[ref]
    c = part.court_world()
    out = []
    for pad in part.pads:
        if not pad.net:
            continue
        x0, y0, x1, y1 = part.pad_rect(pad)
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        side = min(
            (cx - c[0], "w"),
            (c[2] - cx, "e"),
            (cy - c[1], "n"),
            (c[3] - cy, "s"),
        )
        if side[0] > 1.5:
            continue
        d = ESCAPE_DEPTH
        rect = {
            "w": (c[0] - d, y0, x0, y1),
            "e": (x1, y0, c[2] + d, y1),
            "n": (x0, c[1] - d, x1, y0),
            "s": (x0, y1, x1, c[3] + d),
        }[side[1]]
        out.append(Channel(rect, pad.net, pad.number))
    return out


def order_key(c: Cluster, board: Board, ref: str) -> tuple:
    rel = c.relations[ref]
    value = parse_value(board.parts[ref].value) or 0.0
    small_first = value if rel.rule.key in ("decoupling", "sw_input") else 0.0
    return (rel.rule.rank, rel.rule.order, small_first, ref)


def mating_dir(part: Part) -> tuple[float, float] | None:
    """Unit vector from a connector's pads towards its mating face, in board coordinates; None when unclear."""
    pads = [part.pad_pos(p) for p in part.pads]
    if not pads:
        return None
    px = sum(p[0] for p in pads) / len(pads)
    py = sum(p[1] for p in pads) / len(pads)
    c = part.court_world()
    dx, dy = (c[0] + c[2]) / 2 - px, (c[1] + c[3]) / 2 - py
    n = math.hypot(dx, dy)
    if n < 0.2 * max(c[2] - c[0], c[3] - c[1]):
        return None
    return dx / n, dy / n


def place_cluster(board: Board, c: Cluster, nl: Netlist | None = None) -> None:
    """Places the cluster around its anchor at the origin, in cascade order."""
    nl = nl or Netlist(board)
    a = board.parts[c.anchor]
    a.x, a.y, a.rot = 0.0, 0.0, 0.0
    placed = [c.anchor]
    courts: list[Rect] = [a.court_world()]
    c.channels = [] if c.rest else channels(board, c.anchor)
    c.unplaced = []
    c.walls = {}
    inside = set(c.members)
    nets = {n for r in c.members for n in board.parts[r].nets}
    external = {n for n in nets if any(r not in inside for r, _ in nl.nets[n])}
    rails = {n for n in nets if nl.power(n) or nl.ground(n)}
    reach = ReachMap(board, a.court_world(), external, rails)
    reach.add(c.anchor)
    for ref in sorted(c.relations, key=lambda r: order_key(c, board, r)):
        if place_one(board, c, ref, placed, courts, reach):
            placed.append(ref)
            courts.append(board.parts[ref].court_world())
            reach.add(ref)
            reach.base = set(reach.blocked_nets(None))
        else:
            c.unplaced.append(ref)


def _target(board: Board, placed: set[str], t: tuple[str, str]) -> tuple[float, float] | None:
    ref, pad = t
    if ref not in placed:
        return None
    part = board.parts[ref]
    if not pad:
        return part.x, part.y
    pads = [p for p in part.pads if p.number == pad]
    xs = [part.pad_pos(p) for p in pads]
    return sum(x for x, _ in xs) / len(xs), sum(y for _, y in xs) / len(xs)


def place_one(board: Board, c: Cluster, ref: str, placed: list[str], courts: list[Rect], reach: ReachMap) -> bool:
    part = board.parts[ref]
    rel = c.relations[ref]
    done = set(placed)
    pulls = []
    for pl in rel.pulls:
        t = _target(board, done, pl.target)
        if t is not None:
            pulls.append(([p for p in part.pads if p.number == pl.pad], t, pl.weight))
    pushes = [(t, pl.weight) for pl in rel.pushes if (t := _target(board, done, pl.target)) is not None]
    cx = sum(board.parts[r].x for r in placed) / len(placed)
    cy = sum(board.parts[r].y for r in placed) / len(placed)
    compact = 0.05 if rel.rule.rank < 7 else 0.3
    if not pulls:
        compact = 1.0
    mating = None
    if rel.mating_side:
        m = mating_dir(board.parts[rel.mating_side])
        if m:
            conn = board.parts[rel.mating_side]
            pads = [conn.pad_pos(p) for p in conn.pads if p.net]
            mating = (m, sum(p[0] for p in pads) / len(pads), sum(p[1] for p in pads) / len(pads))
    if pulls:
        wsum = sum(w for _, _, w in pulls)
        tx = sum(t[0] * w for _, t, w in pulls) / wsum
        ty = sum(t[1] * w for _, t, w in pulls) / wsum
    else:
        tx, ty = cx, cy
    own_nets = part.nets
    blocks = [ch.rect for ch in c.channels if ch.net not in own_nets]
    size = max(part.court[2] - part.court[0], part.court[3] - part.court[1])
    radius = 2.0 + size
    tried = 0.0
    fallback = None
    checks = 0
    while radius <= SEARCH_MAX + size:
        cands = []
        step = STEP if radius <= 8.0 else STEP * math.ceil(radius / 8.0)
        n = int(radius / step)
        for rot in ROTATIONS:
            offs = []
            for pads, _, _w in pulls:
                for p in pads:
                    offs.append(part.local(p.x, p.y, rot))
            ox = sum(o[0] for o in offs) / len(offs) if offs else 0.0
            oy = sum(o[1] for o in offs) / len(offs) if offs else 0.0
            for i in range(-n, n + 1):
                for j in range(-n, n + 1):
                    if max(abs(i), abs(j)) * step < tried:
                        continue
                    x = tx - ox + i * step
                    y = ty - oy + j * step
                    cost = 0.0
                    for pads, t, w in pulls:
                        for p in pads:
                            px, py = part.pad_pos(p, x, y, rot)
                            cost += w * math.hypot(px - t[0], py - t[1])
                    for t, w in pushes:
                        cost += w / max(math.hypot(x - t[0], y - t[1]), 0.3)
                    if mating:
                        (mx, my), pcx, pcy = mating
                        ahead = (x - pcx) * mx + (y - pcy) * my
                        if ahead > 0:
                            cost += 5.0 * ahead
                    cost += compact * math.hypot(x - cx, y - cy) + (0.001 if rot else 0.0)
                    cands.append((cost, x, y, rot))
        cands.sort()
        for _, x, y, rot in cands:
            r = part.court_at(x, y, rot)
            if any(rects_overlap(r, o) for o in courts) or any(rects_overlap(r, b) for b in blocks):
                continue
            part.x, part.y, part.rot = x, y, rot
            walls = [n for n in reach.blocked_nets(ref) if n not in reach.base]
            if not walls:
                return True
            if fallback is None:
                fallback = (x, y, rot, walls)
            checks += 1
            if checks >= REACH_CHECKS_MAX:
                break
        if checks >= REACH_CHECKS_MAX:
            break
        tried = radius
        radius *= 2
    if fallback is None:
        return False
    part.x, part.y, part.rot, walls = fallback
    c.walls[ref] = walls
    return True


def place_all(board: Board, clusters: list[Cluster]) -> None:
    nl = Netlist(board)
    for c in clusters:
        place_cluster(board, c, nl)
