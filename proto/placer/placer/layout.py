"""Lays the finished clusters out side by side beyond the board's right edge, one block per cluster."""

from __future__ import annotations

from .cluster import Cluster
from .model import Board, Rect, rect_union

GAP = 4.0
"""Space between blocks, and between the board edge and the first column, mm."""


def shift(board: Board, c: Cluster, dx: float, dy: float) -> None:
    for ref in c.members:
        p = board.parts[ref]
        p.x += dx
        p.y += dy
    for ch in c.channels:
        r = ch.rect
        ch.rect = (r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy)


def block(board: Board, c: Cluster) -> Rect:
    r = c.bbox(board)
    for ch in c.channels:
        r = rect_union(r, ch.rect)
    return r


def lay_out(board: Board, clusters: list[Cluster]) -> dict[str, Rect]:
    """Shelf packing in rows as wide as the board, sorted by sheet so a sheet's blocks sit together."""
    o = board.outline
    width = max(o[2] - o[0], 120.0)
    x0 = o[2] + 2 * GAP
    x, y, row_h = x0, o[1], 0.0
    out = {}
    for c in sorted(clusters, key=lambda c: (c.sheet, c.rest, -len(c.members), c.name)):
        b = block(board, c)
        w, h = b[2] - b[0], b[3] - b[1]
        if x > x0 and x + w > x0 + width:
            x, y, row_h = x0, y + row_h + GAP, 0.0
        shift(board, c, x - b[0], y - b[1])
        out[c.name] = (x, y, x + w, y + h)
        x += w + GAP
        row_h = max(row_h, h)
    return out
