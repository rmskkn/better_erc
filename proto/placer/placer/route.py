"""Escape check: a grid router that proves a cluster routes on its own, on one layer or two.

The grid pitch is track width plus clearance, so tracks of two nets may sit in neighbouring cells. A pad owns the
cells whose centres lie on its copper and keeps the cells within clearance of it from other nets. Each net is a
tree: A* joins its pads one by one, then, when the net also has pads outside the cluster, joins the tree to the
edge of the cluster's frame. Costs: length, bends, vias. Nets that fail are routed first on the next pass.
"""

from __future__ import annotations

import heapq
import math
from dataclasses import dataclass, field

from .model import Board, Rect, rect_inflate

MARGIN = 1.0
"""Frame around a cluster's block the router may use, mm; its edge is where external nets escape to."""
PASSES = 2
ROUNDS = 12
"""Negotiation rounds before nets still sharing cells are routed strictly, one after another."""
EXPANSIONS_MAX = 150_000
"""A* gives up on one connection after this many expanded states."""
SQRT2 = math.sqrt(2.0)
DIRS = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)]
BLOCKED = -1


@dataclass
class RouteResult:
    layers: int
    nets: list[str]
    failed: dict[str, str] = field(default_factory=dict)
    vias: int = 0
    length: float = 0.0
    paths: list[tuple[str, int, list[tuple[float, float]]]] = field(default_factory=list)
    via_at: list[tuple[float, float]] = field(default_factory=list)

    @property
    def routed(self) -> int:
        return len(self.nets) - len(self.failed)


@dataclass
class _Net:
    name: str
    nid: int
    pads: list[list[tuple[int, int]]]
    external: bool
    order: tuple
    rail: bool = False
    plane: bool = False


class Grid:
    """Cells of `pitch` over `frame`, one cell centred on `origin` (the anchor's) so its pads sit on cells."""

    def __init__(self, frame: Rect, pitch: float, layers: int, origin: tuple[float, float] = (0.0, 0.0)):
        self.x0 = origin[0] + math.floor((frame[0] - origin[0]) / pitch) * pitch
        self.y0 = origin[1] + math.floor((frame[1] - origin[1]) / pitch) * pitch
        self.p = pitch
        self.nx = math.ceil((frame[2] - frame[0]) / pitch) + 1
        self.ny = math.ceil((frame[3] - frame[1]) / pitch) + 1
        self.n = self.nx * self.ny
        self.layers = layers
        self.occ = [[0] * self.n for _ in range(layers)]

    def cells_in(self, r: Rect) -> list[int]:
        i0 = max(0, math.ceil((r[0] - self.x0) / self.p - 1e-9))
        i1 = min(self.nx - 1, math.floor((r[2] - self.x0) / self.p + 1e-9))
        j0 = max(0, math.ceil((r[1] - self.y0) / self.p - 1e-9))
        j1 = min(self.ny - 1, math.floor((r[3] - self.y0) / self.p + 1e-9))
        return [j * self.nx + i for j in range(j0, j1 + 1) for i in range(i0, i1 + 1)]

    def nearest(self, x: float, y: float) -> int:
        i = min(self.nx - 1, max(0, round((x - self.x0) / self.p)))
        j = min(self.ny - 1, max(0, round((y - self.y0) / self.p)))
        return j * self.nx + i

    def xy(self, idx: int) -> tuple[float, float]:
        return self.x0 + (idx % self.nx) * self.p, self.y0 + (idx // self.nx) * self.p


def escape_check(board: Board, members: list[str], frame: Rect, layers: int) -> RouteResult:
    """Routes the cluster's nets inside `frame`, on the top layer alone (1) or on top and bottom with vias (2).

    `members[0]` is the anchor; the grid is aligned to its origin.
    """
    rules = board.rules
    pitch = rules.track + rules.clearance
    halo = halo_of(board)
    frame = rect_inflate(frame, MARGIN)
    inside = set(members)
    board_nets = board.nets()
    names = sorted({p.net for r in members for p in board.parts[r].pads if p.net})
    nid = {n: i + 1 for i, n in enumerate(names)}
    a = board.parts[members[0]]
    base = Grid(frame, pitch, layers, (a.x, a.y))
    pad_cells: dict[str, list[list[tuple[int, int]]]] = {n: [] for n in names}
    mask = [bytearray(base.n) for _ in range(layers)]
    rasters = [raster_halos(base, base.occ, mask, board.parts[ref], nid, halo) for ref in members]
    for ref, cores in zip(members, rasters, strict=True):
        for net, cells in raster_cores(base, base.occ, mask, board.parts[ref], cores, nid, halo):
            pad_cells[net].append(cells)
    nets = []
    for n in names:
        pads = pad_cells[n]
        outside = sum(1 for r, _ in board_nets[n] if r not in inside)
        if len(pads) < 2 and not outside:
            continue
        xs = [base.xy(c) for p in pads for _, c in p]
        hp = max(x for x, _ in xs) - min(x for x, _ in xs) + max(y for _, y in xs) - min(y for _, y in xs)
        rail = 2 if _ground(n) else (1 if _power(n) else 0)
        nets.append(
            _Net(n, nid[n], pads, outside > 0, (rail, bool(outside), hp, n), rail > 0, rail == 2 and layers > 1)
        )
    nets.sort(key=lambda t: t.order)
    best = None
    first: list[str] = []
    for _ in range(PASSES):
        order = [t for t in nets if t.name in first] + [t for t in nets if t.name not in first]
        res = _route_all(base, order, layers, rules)
        if best is None or len(res.failed) < len(best.failed):
            best = res
        if not res.failed:
            break
        first = list(res.failed) + [f for f in first if f not in res.failed]
    assert best is not None, "at least one pass runs"
    return best


STUB_PADS_MIN = 5
"""Parts with at least this many pads get pin-access stubs."""


def raster_halos(g: Grid, occ: list[list[int]], mask: list[bytearray], part, nid: dict[str, int], halo: float):
    """Marks the clearance halo of each pad; a cell in two nets' halos is blocked. Returns the pads' core cells."""
    out = []
    for pad in part.pads:
        r = part.pad_rect(pad)
        ls = range(g.layers) if pad.tht else range(1)
        k = nid[pad.net] if pad.net else BLOCKED
        for c in g.cells_in(rect_inflate(r, halo)):
            for l in ls:
                if mask[l][c]:
                    continue
                v = occ[l][c]
                occ[l][c] = k if v in (0, k) else BLOCKED
        core = g.cells_in(r) or [g.nearest((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)]
        out.append((pad, r, ls, k, core))
    return out


def raster_cores(g: Grid, occ: list[list[int]], mask: list[bytearray], part, cores, nid: dict[str, int], halo: float):
    """Marks pad copper and pin-access stubs as their nets' own cells; yields (net, cells) for connected pads.

    A stub runs from the pad centre straight out past its halo, on the grid line nearest the centre, the way a
    track leaves a fine-pitch pad. Without it a pad off the grid can be shut in by its neighbours' halos.
    """
    court = part.court_world()
    stubs = len(part.pads) >= STUB_PADS_MIN
    for pad, r, ls, k, core in cores:
        cells = list(core)
        if stubs and pad.net:
            cells += _stub(g, court, r, halo)
        for c in cells:
            for l in ls:
                if mask[l][c] and occ[l][c] != k:
                    continue
                occ[l][c] = k
                mask[l][c] = 1
        if pad.net:
            yield pad.net, [(l, c) for c in core for l in ls]


def _stub(g: Grid, court: Rect, r: Rect, halo: float) -> list[int]:
    cx, cy = (r[0] + r[2]) / 2, (r[1] + r[3]) / 2
    side = min((cx - court[0], "w"), (court[2] - cx, "e"), (cy - court[1], "n"), (court[3] - cy, "s"))
    if side[0] > 1.5:
        return []
    reach = halo + g.p
    line = {
        "w": (r[0] - reach, cy, cx, cy),
        "e": (cx, cy, r[2] + reach, cy),
        "n": (cx, r[1] - reach, cx, cy),
        "s": (cx, cy, cx, r[3] + reach),
    }[side[1]]
    if side[1] in "we":
        j = round((cy - g.y0) / g.p) * g.p + g.y0
        return g.cells_in((line[0], j, line[2], j))
    i = round((cx - g.x0) / g.p) * g.p + g.x0
    return g.cells_in((i, line[1], i, line[3]))


def halo_of(board: Board) -> float:
    """How far a pad keeps other nets' track centres away; a track at exactly this distance is legal."""
    r = board.rules
    return r.clearance + r.track / 2 - 1e-6


def _ground(net: str) -> bool:
    from .roles import CHASSIS, GROUND, leaf

    return bool(GROUND.search(leaf(net))) and not CHASSIS.search(leaf(net))


def _power(net: str) -> bool:
    from .roles import POWER, leaf

    return bool(POWER.search(leaf(net)))


class _State:
    """Track usage over the negotiation rounds: how many nets use each cell, and each net's cells."""

    def __init__(self, base: Grid):
        self.use = [[0] * base.n for _ in range(base.layers)]
        self.hist = [[0.0] * base.n for _ in range(base.layers)]
        self.cells: dict[int, set[tuple[int, int]]] = {}
        self.paths: dict[int, list[list[tuple[int, int]]]] = {}
        self.pres = 0.0

    def rip(self, k: int) -> None:
        for l, c in self.cells.pop(k, set()):
            self.use[l][c] -= 1
        self.paths.pop(k, None)

    def take(self, k: int, cells: set[tuple[int, int]], paths: list[list[tuple[int, int]]]) -> None:
        self.cells[k] = cells
        self.paths[k] = paths
        for l, c in cells:
            self.use[l][c] += 1

    def overused(self, k: int) -> bool:
        return any(self.use[l][c] > 1 for l, c in self.cells.get(k, ()))


def _route_all(base: Grid, nets: list[_Net], layers: int, rules) -> RouteResult:
    """Negotiated congestion: nets may share cells at a rising price, then nets still sharing are routed strictly."""
    via_r = rules.via / 2 + rules.clearance + rules.track / 2
    rc = math.ceil(via_r / base.p)
    via_offs = [
        (di, dj) for di in range(-rc, rc + 1) for dj in range(-rc, rc + 1) if math.hypot(di, dj) * base.p < via_r
    ]
    st = _State(base)
    failed: dict[str, str] = {}
    signals = [t for t in nets if not t.rail]
    todo = list(signals)
    for it in range(ROUNDS):
        st.pres = 1.0 * 2**it
        for t in todo:
            st.rip(t.nid)
            r = _route_net(base, st, t, via_offs, strict=False)
            if isinstance(r, str):
                failed[t.name] = r
            else:
                failed.pop(t.name, None)
                st.take(t.nid, *r)
        todo = [t for t in signals if st.overused(t.nid)]
        if not todo:
            break
        for t in todo:
            for l, c in st.cells[t.nid]:
                if st.use[l][c] > 1:
                    st.hist[l][c] += 1.0
    for t in todo:
        st.rip(t.nid)
    st.pres = 0.0
    for t in todo + [t for t in nets if t.rail]:
        r = _route_net(base, st, t, via_offs, strict=True)
        if isinstance(r, str):
            failed[t.name] = r
        else:
            st.take(t.nid, *r)
    res = RouteResult(layers=layers, nets=[t.name for t in nets], failed=failed)
    for t in nets:
        for path in st.paths.get(t.nid, []):
            _trace(base, t.name, path, res)
    return res


def _route_net(base: Grid, st: _State, t: _Net, via_offs, strict: bool):
    """The net's cells and paths, or why it failed."""
    if t.plane:
        cells: set[tuple[int, int]] = set()
        paths = []
        for pad in t.pads:
            path = _astar(base, st, t.nid, set(pad), None, "via", via_offs, strict)
            if path is None:
                return "no via to the ground pour"
            path = path + [(1, path[-1][1])]
            paths.append(path)
            _claim(base, path, via_offs, cells)
        return cells, paths
    tree = set(t.pads[0])
    cells: set[tuple[int, int]] = set()
    paths = []
    left = [set(p) for p in t.pads[1:]]
    while left:
        goal = set().union(*left)
        path = _astar(base, st, t.nid, tree, goal, "goal", via_offs, strict)
        if path is None:
            return "pads not joined"
        paths.append(path)
        _claim(base, path, via_offs, cells)
        tree |= set(path)
        hit = path[-1]
        for p in left:
            if hit in p:
                tree |= p
        left = [p for p in left if hit not in p]
    if t.external:
        path = _astar(base, st, t.nid, tree, None, "edge", via_offs, strict)
        if path is None:
            return "no escape to the cluster edge"
        paths.append(path)
        _claim(base, path, via_offs, cells)
    return cells, paths


def _claim(g: Grid, path: list[tuple[int, int]], via_offs, cells: set[tuple[int, int]]) -> None:
    for k, (l, c) in enumerate(path):
        cells.add((l, c))
        if k and path[k - 1][0] != l:
            i, j = c % g.nx, c // g.nx
            for di, dj in via_offs:
                ii, jj = i + di, j + dj
                if 0 <= ii < g.nx and 0 <= jj < g.ny:
                    for ll in range(g.layers):
                        cells.add((ll, jj * g.nx + ii))


def _trace(g: Grid, name: str, path: list[tuple[int, int]], res: RouteResult) -> None:
    seg: list[tuple[float, float]] = []
    layer = path[0][0]
    for k, (l, c) in enumerate(path):
        if l != layer:
            res.vias += 1
            res.via_at.append(g.xy(c))
            if len(seg) > 1:
                res.paths.append((name, layer, seg))
            seg = []
            layer = l
        elif k:
            ax, ay = g.xy(path[k - 1][1])
            bx, by = g.xy(c)
            res.length += math.hypot(bx - ax, by - ay)
        seg.append(g.xy(c))
    if len(seg) > 1:
        res.paths.append((name, layer, seg))


def _astar(g: Grid, st: _State, k: int, sources: set, goal: set | None, to: str, via_offs, strict: bool):
    """Cheapest path from any source cell to `to`: a goal cell, the frame edge, or a top-layer cell a via fits on."""
    nx, ny, p = g.nx, g.ny, g.p
    occ = g.occ
    mine = st.cells.get(k, set())
    if goal:
        pts = [(c % nx, c // nx) for _, c in goal]
        if len(pts) > 16:
            pts = pts[:: len(pts) // 16 + 1]

        def h(i: int, j: int) -> float:
            best = 1e18
            for gi, gj in pts:
                dx, dy = abs(i - gi), abs(j - gj)
                d = max(dx, dy) + (SQRT2 - 1) * min(dx, dy)
                best = min(best, d)
            return best * p

    elif to == "edge":

        def h(i: int, j: int) -> float:
            return min(i, nx - 1 - i, j, ny - 1 - j) * p

    else:

        def h(i: int, j: int) -> float:
            return 0.0

    bend = 0.4 * p
    via_cost = 10 * p
    pres = st.pres
    heap = []
    gcost: dict[int, float] = {}
    parent: dict[int, int] = {}
    for l, c in sources:
        s = (l * g.n + c) * 9 + 8
        gcost[s] = 0.0
        heapq.heappush(heap, (h(c % nx, c // nx), 0.0, s))

    def others(l: int, c: int) -> int:
        return st.use[l][c] - (1 if (l, c) in mine else 0)

    expanded = 0
    while heap:
        _f, gc, s = heapq.heappop(heap)
        if gc > gcost.get(s, 1e18):
            continue
        expanded += 1
        if expanded > EXPANSIONS_MAX:
            return None
        cell_state, d = divmod(s, 9)
        l, c = divmod(cell_state, g.n)
        i, j = c % nx, c // nx
        if to == "goal" and (l, c) in goal and gc > 0:
            return _unwind(parent, s, g)
        if to == "edge" and (i == 0 or j == 0 or i == nx - 1 or j == ny - 1):
            return _unwind(parent, s, g)
        if to == "via" and l == 0 and _via_ok(g, st, k, i, j, via_offs, strict):
            return _unwind(parent, s, g)
        row = occ[l]
        use = st.use[l]
        hist = st.hist[l]
        for nd, (di, dj) in enumerate(DIRS):
            ii, jj = i + di, j + dj
            if not (0 <= ii < nx and 0 <= jj < ny):
                continue
            cc = jj * nx + ii
            v = row[cc]
            if v != 0 and v != k:
                continue
            o = use[cc] and others(l, cc)
            if o and strict:
                continue
            step = p
            if di and dj:
                ca, cb = j * nx + ii, jj * nx + i
                a, b = row[ca], row[cb]
                if (a != 0 and a != k) or (b != 0 and b != k):
                    continue
                if strict and ((use[ca] and others(l, ca)) or (use[cb] and others(l, cb))):
                    continue
                step = p * SQRT2
            cost = gc + step * (1.0 + hist[cc]) * (1.0 + pres * o) + (bend if d != 8 and d != nd else 0.0)
            ns = (l * g.n + cc) * 9 + nd
            if cost < gcost.get(ns, 1e18):
                gcost[ns] = cost
                parent[ns] = s
                heapq.heappush(heap, (cost + h(ii, jj), cost, ns))
        if g.layers > 1 and to != "via" and _via_ok(g, st, k, i, j, via_offs, strict):
            for ol in range(g.layers):
                if ol == l:
                    continue
                ns = (ol * g.n + c) * 9 + 8
                cost = gc + via_cost
                if cost < gcost.get(ns, 1e18):
                    gcost[ns] = cost
                    parent[ns] = s
                    heapq.heappush(heap, (cost + h(i, j), cost, ns))
    return None


def _via_ok(g: Grid, st: _State, k: int, i: int, j: int, via_offs, strict: bool) -> bool:
    mine = st.cells.get(k, set())
    for di, dj in via_offs:
        ii, jj = i + di, j + dj
        if not (0 <= ii < g.nx and 0 <= jj < g.ny):
            return False
        c = jj * g.nx + ii
        for l in range(g.layers):
            v = g.occ[l][c]
            if v != 0 and v != k:
                return False
            if strict and st.use[l][c] - (1 if (l, c) in mine else 0) > 0:
                return False
    return True


def _unwind(parent: dict[int, int], s: int, g: Grid) -> list[tuple[int, int]]:
    out = []
    while True:
        cell_state = s // 9
        out.append(divmod(cell_state, g.n))
        if s not in parent:
            break
        s = parent[s]
    out.reverse()
    return out
