"""Escape room during placement: a cheap top-layer test that a new part does not wall off any net.

The same raster as the router: pad copper and clearance halos on a grid of track plus clearance. Free cells are
labelled in connected regions. A signal net passes when all its placed pads touch one common free region, and
that region reaches the frame edge when the net leaves the cluster. Rails are left out: they go to pours and planes.
"""

from __future__ import annotations

from collections import deque

from .model import Board, Rect, rect_inflate
from .route import Grid, halo_of, raster_cores, raster_halos

REACH_MARGIN = 15.0
"""How far beyond the anchor's courtyard the test frame reaches, mm; its edge counts as outside the cluster."""


class ReachMap:
    def __init__(self, board: Board, anchor_court: Rect, external: set[str], rails: set[str]):
        r = board.rules
        self.board = board
        self.halo = halo_of(board)
        self.g = Grid(rect_inflate(anchor_court, REACH_MARGIN), r.track + r.clearance, 1)
        self.occ = self.g.occ[0]
        self.mask = bytearray(self.g.n)
        self.nid: dict[str, int] = {}
        self.pads: dict[int, list[list[int]]] = {}
        self.external = external
        self.rails = rails
        self.base: set[str] = set()

    def _net(self, net: str) -> int:
        if net not in self.nid:
            self.nid[net] = len(self.nid) + 1
        return self.nid[net]

    def raster(self, occ: list[int], mask: bytearray, ref: str, pads: dict[int, list[list[int]]]) -> None:
        part = self.board.parts[ref]
        for n in part.nets:
            self._net(n)
        cores = raster_halos(self.g, [occ], [mask], part, self.nid, self.halo)
        for net, cells in raster_cores(self.g, [occ], [mask], part, cores, self.nid, self.halo):
            if net not in self.rails:
                pads.setdefault(self.nid[net], []).append([c for _, c in cells])

    def add(self, ref: str) -> None:
        self.raster(self.occ, self.mask, ref, self.pads)

    def blocked_nets(self, ref: str | None) -> list[str]:
        """Signal nets that would be walled off with `ref` at its current spot; None: as placed now."""
        occ = list(self.occ)
        pads = {k: list(v) for k, v in self.pads.items()}
        if ref is not None:
            self.raster(occ, bytearray(self.mask), ref, pads)
        label = self._label(occ)
        names = {v: n for n, v in self.nid.items()}
        bad = []
        for k, cores in pads.items():
            if len(cores) < 2 and names[k] not in self.external:
                continue
            common = None
            for core in cores:
                touch = self._touch(occ, label, core, k)
                common = touch if common is None else common & touch
                if not common:
                    break
            if common and names[k] in self.external:
                common &= self._edge
            if not common:
                bad.append(names[k])
        return bad

    def _label(self, occ: list[int]) -> list[int]:
        g = self.g
        nx, ny = g.nx, g.ny
        label = [0] * g.n
        edge = set()
        cur = 0
        for s in range(g.n):
            if occ[s] != 0 or label[s]:
                continue
            cur += 1
            label[s] = cur
            q = deque([s])
            while q:
                c = q.popleft()
                i, j = c % nx, c // nx
                if i == 0 or j == 0 or i == nx - 1 or j == ny - 1:
                    edge.add(cur)
                for cc in (
                    c - 1 if i else -1,
                    c + 1 if i < nx - 1 else -1,
                    c - nx if j else -1,
                    c + nx if j < ny - 1 else -1,
                ):
                    if cc >= 0 and occ[cc] == 0 and not label[cc]:
                        label[cc] = cur
                        q.append(cc)
        self._edge = edge
        return label

    def _touch(self, occ: list[int], label: list[int], core: list[int], k: int) -> set[int]:
        """Free regions next to the own-net copper the pad sits in."""
        g = self.g
        nx, ny = g.nx, g.ny
        seen = set(core)
        q = deque(core)
        out = set()
        while q and len(seen) < 4000:
            c = q.popleft()
            i, j = c % nx, c // nx
            for cc in (
                c - 1 if i else -1,
                c + 1 if i < nx - 1 else -1,
                c - nx if j else -1,
                c + nx if j < ny - 1 else -1,
            ):
                if cc < 0 or cc in seen:
                    continue
                v = occ[cc]
                if v == 0:
                    out.add(label[cc])
                elif v == k:
                    seen.add(cc)
                    q.append(cc)
        return out
