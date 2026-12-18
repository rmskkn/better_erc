"""PNG pictures of clusters for own checks: courtyards, pads, escape channels, routed tracks and vias.

Pure Python (zlib and struct), so the prototype needs no imaging package.
"""

from __future__ import annotations

import struct
import zlib
from itertools import pairwise

from .model import Board, Rect
from .route import RouteResult

COURT = (150, 150, 150)
PAD = (200, 60, 40)
PAD_FAIL = (255, 0, 200)
CHANNEL = (250, 240, 170)
TOP = (220, 120, 40)
BOTTOM = (60, 110, 230)
VIA = (40, 160, 60)
ANCHOR = (90, 90, 90)
FRAME = (210, 210, 210)


class Canvas:
    def __init__(self, area: Rect, scale: float):
        self.x0, self.y0, self.s = area[0], area[1], scale
        self.w = max(1, int((area[2] - area[0]) * scale) + 1)
        self.h = max(1, int((area[3] - area[1]) * scale) + 1)
        self.px = bytearray(b"\xff" * (self.w * self.h * 3))

    def _xy(self, x: float, y: float) -> tuple[int, int]:
        return int((x - self.x0) * self.s), int((y - self.y0) * self.s)

    def dot(self, i: int, j: int, c) -> None:
        if 0 <= i < self.w and 0 <= j < self.h:
            k = (j * self.w + i) * 3
            self.px[k : k + 3] = bytes(c)

    def fill(self, r: Rect, c) -> None:
        i0, j0 = self._xy(r[0], r[1])
        i1, j1 = self._xy(r[2], r[3])
        for j in range(max(j0, 0), min(j1, self.h - 1) + 1):
            k0 = (j * self.w + max(i0, 0)) * 3
            n = min(i1, self.w - 1) - max(i0, 0) + 1
            if n > 0:
                self.px[k0 : k0 + n * 3] = bytes(c) * n

    def box(self, r: Rect, c) -> None:
        self.line(r[0], r[1], r[2], r[1], c)
        self.line(r[2], r[1], r[2], r[3], c)
        self.line(r[2], r[3], r[0], r[3], c)
        self.line(r[0], r[3], r[0], r[1], c)

    def line(self, ax: float, ay: float, bx: float, by: float, c, width: float = 0.0) -> None:
        n = int(max(abs(bx - ax), abs(by - ay)) * self.s * 2) + 1
        rad = int(width * self.s / 2)
        for t in range(n + 1):
            x = ax + (bx - ax) * t / n
            y = ay + (by - ay) * t / n
            i, j = self._xy(x, y)
            for di in range(-rad, rad + 1):
                for dj in range(-rad, rad + 1):
                    self.dot(i + di, j + dj, c)

    def disc(self, x: float, y: float, r: float, c) -> None:
        i, j = self._xy(x, y)
        rr = max(1, int(r * self.s))
        for di in range(-rr, rr + 1):
            for dj in range(-rr, rr + 1):
                if di * di + dj * dj <= rr * rr:
                    self.dot(i + di, j + dj, c)

    def save(self, path: str) -> None:
        raw = b"".join(b"\x00" + bytes(self.px[j * self.w * 3 : (j + 1) * self.w * 3]) for j in range(self.h))

        def chunk(tag: bytes, data: bytes) -> bytes:
            return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

        png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", self.w, self.h, 8, 2, 0, 0, 0))
        png += chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")
        with open(path, "wb") as f:
            f.write(png)


def draw_parts(cv: Canvas, board: Board, refs: list[str], anchors: set[str], failed: set[str], channels=()) -> None:
    for ch in channels:
        cv.fill(ch.rect, CHANNEL)
    for ref in refs:
        part = board.parts[ref]
        cv.box(part.court_world(), ANCHOR if ref in anchors else COURT)
        for pad in part.pads:
            cv.fill(part.pad_rect(pad), PAD_FAIL if pad.net in failed else PAD)


def draw_routes(cv: Canvas, res: RouteResult, track: float) -> None:
    for _, layer, pts in sorted(res.paths, key=lambda p: -p[1]):
        c = TOP if layer == 0 else BOTTOM
        for a, b in pairwise(pts):
            cv.line(a[0], a[1], b[0], b[1], c, track)
    for x, y in res.via_at:
        cv.disc(x, y, 0.3, VIA)


def scale_for(area: Rect, px_max: int = 2400, scale: float = 40.0) -> float:
    span = max(area[2] - area[0], area[3] - area[1])
    return min(scale, px_max / max(span, 1e-3))


def cluster_png(path: str, board: Board, cluster, frame: Rect, res: RouteResult | None) -> None:
    cv = Canvas(frame, scale_for(frame))
    failed = set(res.failed) if res else set()
    draw_parts(cv, board, cluster.members, {cluster.anchor}, failed, cluster.channels)
    if res:
        draw_routes(cv, res, board.rules.track)
    cv.box(frame, FRAME)
    cv.save(path)


def layout_png(path: str, board: Board, clusters, blocks: dict[str, Rect]) -> None:
    o = board.outline
    area = o
    for r in blocks.values():
        area = (min(area[0], r[0]), min(area[1], r[1]), max(area[2], r[2]), max(area[3], r[3]))
    area = (area[0] - 2, area[1] - 2, area[2] + 2, area[3] + 2)
    cv = Canvas(area, scale_for(area, 4000, 20.0))
    cv.box(o, (0, 0, 0))
    for p in board.parts.values():
        if p.locked:
            cv.box(p.court_world(), (0, 0, 0))
    for c in clusters:
        cv.box(blocks[c.name], FRAME)
        draw_parts(cv, board, c.members, {c.anchor}, set(), c.channels)
    cv.save(path)
