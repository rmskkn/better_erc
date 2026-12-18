"""Mode 1, the cluster pass: one block per anchor, built in cascade order around the anchor's pins.

Every satellite goes to the cluster of the anchor its strongest relation names. Parts with no relation join a
cluster through a short net (rule `attached`); the rest form small clusters per sheet (rule `rest`). Each block
is built in its own frame: the anchor sits at the origin, each satellite takes the cheapest legal spot found on a
grid around its targets. Legal means no courtyard overlap and no part over another pin's escape channel.
"""

from __future__ import annotations

import bisect
import math
from dataclasses import dataclass, field

from .model import Board, Part, Rect, rect_union, rects_overlap, rotate_rect, size_class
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
    ghost: bool = False
    """The anchor is already on the board: the block is built around a copy of it at its board rotation."""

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
    rest = [r for r in sorted(nl.free) if r not in of and not board.parts[r].on_board]
    for c in rest_clusters(nl, rest):
        clusters[c.name] = c
    out = []
    for c in clusters.values():
        c.members = [r for r in c.members if r == c.anchor or not board.parts[r].on_board]
        c.relations = {r: rel for r, rel in c.relations.items() if not board.parts[r].on_board}
        c.ghost = board.parts[c.anchor].on_board
        if not (c.ghost and len(c.members) == 1):
            out.append(c)
    return out


def attach(nl: Netlist, clusters: dict[str, Cluster], of: dict[str, str]) -> None:
    """Parts with no relation join the cluster they share short nets with, in rounds, so chains follow."""
    for _ in range(3):
        added = {}
        for ref in sorted(nl.free):
            part = nl.board.parts[ref]
            if ref in of or part.on_board:
                continue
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
    a.x, a.y = 0.0, 0.0
    if not c.ghost:
        a.rot = 0.0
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


ROW_BONUS = 1.5
"""Cost taken off a spot whose centre lines up with a placed part of the same size and orientation, mm-equivalent."""
ABUT_BONUS = 1.0
"""Extra off when that row neighbour's courtyard is within ABUT_GAP, so same-size parts close up in one row."""
ABUT_GAP = 0.3
ALIGN_BONUS = 0.5
"""Cost taken off a spot whose centre or courtyard edge lines up with any other placed satellite."""
BONUS_MAX = ROW_BONUS + ABUT_BONUS
ROT_PENALTY = 0.4
"""Cost of an orientation other than the one most same-size parts of the block have."""
FACE = 1.0
"""Weight of the facing term: a two-pad part pulled by one pad turns that pad to its target, the other away."""
SUBGROUP_RADIUS = 3.0
ALIGN_TOL = 0.01
ALIGN_BUDGET = 1.0
"""Share of a rule's distance limit a part may use to line up with its neighbours."""


def _lines(part: Part, rot: float, others: list[Part]) -> tuple[list[float], list[float]]:
    """Origins at which the part's centre or courtyard edges line up with, or abut, a placed part's."""
    r = rotate_rect(part.court, rot)
    xs, ys = [], []
    for q in others:
        qc = q.court_world()
        xs += [(qc[0] + qc[2] - r[0] - r[2]) / 2, qc[0] - r[0], qc[2] - r[2], qc[2] - r[0], qc[0] - r[2]]
        ys += [(qc[1] + qc[3] - r[1] - r[3]) / 2, qc[1] - r[1], qc[3] - r[3], qc[3] - r[1], qc[1] - r[3]]
    return sorted(xs), sorted(ys)


def _snap(lines: list[float], v: float, step: float) -> list[float]:
    """`v`, and the nearest alignment line when one lies within half a grid step of it."""
    i = bisect.bisect_left(lines, v)
    near = [lines[k] for k in (i - 1, i) if 0 <= k < len(lines) and abs(lines[k] - v) <= step / 2]
    return [v, min(near, key=lambda w: abs(w - v))] if near else [v]


def align_bonus(part: Part, r: Rect, rot: float, others: list[Part]) -> float:
    """What lining up with the placed satellites is worth at courtyard `r`: the best single neighbour counts."""
    cx, cy = (r[0] + r[2]) / 2, (r[1] + r[3]) / 2
    cls = size_class(part)
    best = 0.0
    for q in others:
        qc = q.court_world()
        qx, qy = (qc[0] + qc[2]) / 2, (qc[1] + qc[3]) / 2
        on_x = abs(cx - qx) < ALIGN_TOL
        on_y = abs(cy - qy) < ALIGN_TOL
        if (on_x or on_y) and size_class(q) == cls and (q.rot - rot) % 180 == 0:
            row = on_y and min(abs(r[0] - qc[2]), abs(qc[0] - r[2])) <= ABUT_GAP
            column = on_x and min(abs(r[1] - qc[3]), abs(qc[1] - r[3])) <= ABUT_GAP
            b = ROW_BONUS + (ABUT_BONUS if row or column else 0.0)
        elif (
            on_x
            or on_y
            or any(abs(a - b) < ALIGN_TOL for a, b in ((r[0], qc[0]), (r[2], qc[2]), (r[1], qc[1]), (r[3], qc[3])))
        ):
            b = ALIGN_BONUS
        else:
            continue
        best = max(best, b)
    return best


def _usual_rot(part: Part, others: list[Part], tx: float, ty: float) -> float | None:
    """The orientation, modulo 180, most placed same-size parts near the target have; None when there are none.

    Near means within SUBGROUP_RADIUS: caps on another side of an IC form a sub-group of their own orientation.
    """
    cls = size_class(part)
    rots = [q.rot % 180 for q in others if size_class(q) == cls and math.hypot(q.x - tx, q.y - ty) <= SUBGROUP_RADIUS]
    return max(sorted(set(rots)), key=rots.count) if rots else None


def place_one(board: Board, c: Cluster, ref: str, placed: list[str], courts: list[Rect], reach: ReachMap) -> bool:
    part = board.parts[ref]
    rel = c.relations[ref]
    done = set(placed)
    others = [board.parts[r] for r in placed if r != c.anchor]
    pulls = []
    for pl in rel.pulls:
        t = _target(board, done, pl.target)
        if t is not None:
            pulls.append(([p for p in part.pads if p.number == pl.pad], t, pl.weight))
    pushes = [(t, pl.weight) for pl in rel.pushes if (t := _target(board, done, pl.target)) is not None]
    face = None
    if len(part.pads) == 2 and len(pulls) == 1 and len(pulls[0][0]) == 1:
        p = pulls[0][0][0]
        q = part.pads[1] if part.pads[0] is p else part.pads[0]
        face = (p, q, pulls[0][1], pulls[0][2] * FACE, math.hypot(p.x - q.x, p.y - q.y))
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
    usual = _usual_rot(part, others, tx, ty)
    own_nets = part.nets
    blocks = [ch.rect for ch in c.channels if ch.net not in own_nets]
    size = max(part.court[2] - part.court[0], part.court[3] - part.court[1])
    radius = 2.0 + size

    def cost_at(x: float, y: float, rot: float) -> float:
        cost = 0.0
        for pads, t, w in pulls:
            for p in pads:
                px, py = part.pad_pos(p, x, y, rot)
                cost += w * math.hypot(px - t[0], py - t[1])
        if face:
            p, q, t, w, pitch = face
            px, py = part.pad_pos(p, x, y, rot)
            qx, qy = part.pad_pos(q, x, y, rot)
            cost += w * max(0.0, math.hypot(px - t[0], py - t[1]) + 0.9 * pitch - math.hypot(qx - t[0], qy - t[1]))
        for t, w in pushes:
            cost += w / max(math.hypot(x - t[0], y - t[1]), 0.3)
        if mating:
            (mx, my), pcx, pcy = mating
            ahead = (x - pcx) * mx + (y - pcy) * my
            if ahead > 0:
                cost += 5.0 * ahead
        if usual is not None and rot % 180 != usual:
            cost += ROT_PENALTY
        return cost + compact * math.hypot(x - cx, y - cy) + (0.001 if rot else 0.0)

    def rule_dist(x: float, y: float, rot: float) -> float:
        if not pulls or not pulls[0][0]:
            return 0.0
        px, py = part.pad_pos(pulls[0][0][0], x, y, rot)
        return math.hypot(px - pulls[0][1][0], py - pulls[0][1][1])

    def legal(x: float, y: float, rot: float) -> Rect | None:
        r = part.court_at(x, y, rot)
        if any(rects_overlap(r, o) for o in courts) or any(rects_overlap(r, b) for b in blocks):
            return None
        return r

    tried = 0.0
    fallback = None
    checks = 0
    while radius <= SEARCH_MAX + size:
        cands = set()
        step = STEP if radius <= 8.0 else STEP * math.ceil(radius / 8.0)
        n = int(radius / step)
        for rot in ROTATIONS:
            lx, ly = _lines(part, rot, others)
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
                    for x in _snap(lx, tx - ox + i * step, step):
                        for y in _snap(ly, ty - oy + j * step, step):
                            cands.add((x, y, rot))
        ranked = sorted((cost_at(x, y, rot), x, y, rot) for x, y, rot in cands)
        # Alignment can only lower a cost by BONUS_MAX: legal spots within that of the cheapest are re-ranked.
        near = []
        rest = []
        for k, (cost, x, y, rot) in enumerate(ranked):
            if near and cost > near[0][0] + BONUS_MAX:
                rest = ranked[k:]
                break
            r = legal(x, y, rot)
            if r is not None:
                near.append((cost, x, y, rot, r))
        # Alignment never takes a part past its rule's distance budget, nor past the cheapest spot's distance.
        budget = max(ALIGN_BUDGET * rel.rule.max_dist, rule_dist(*near[0][1:4])) if near else 0.0
        order = sorted(
            (cost - (align_bonus(part, r, rot, others) if rule_dist(x, y, rot) <= budget + 1e-9 else 0.0), x, y, rot)
            for cost, x, y, rot, r in near
        )
        order += [t for t in rest if legal(t[1], t[2], t[3]) is not None]
        for _, x, y, rot in order:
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
