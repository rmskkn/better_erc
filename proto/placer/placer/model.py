"""Board model of the placer prototype: parts, pads and nets in millimetres, free of pcbnew."""

from __future__ import annotations

import math
import re
from dataclasses import dataclass, field

Rect = tuple[float, float, float, float]
"""An axis-aligned rectangle: x0, y0, x1, y1 with x0 <= x1 and y0 <= y1."""


def rotate(x: float, y: float, rot: float) -> tuple[float, float]:
    """Rotates a footprint-local point by `rot` degrees the way KiCad does (y down, positive is counter-clockwise)."""
    r = rot % 360
    if r == 0:
        return x, y
    if r == 90:
        return y, -x
    if r == 180:
        return -x, -y
    if r == 270:
        return -y, x
    a = math.radians(r)
    c, s = math.cos(a), math.sin(a)
    return x * c + y * s, -x * s + y * c


def rect_union(a: Rect | None, b: Rect) -> Rect:
    if a is None:
        return b
    return (min(a[0], b[0]), min(a[1], b[1]), max(a[2], b[2]), max(a[3], b[3]))


def rect_inflate(r: Rect, d: float) -> Rect:
    return (r[0] - d, r[1] - d, r[2] + d, r[3] + d)


def rects_overlap(a: Rect, b: Rect, eps: float = 1e-6) -> bool:
    """True when the interiors meet; rectangles that only touch do not overlap."""
    return a[0] < b[2] - eps and b[0] < a[2] - eps and a[1] < b[3] - eps and b[1] < a[3] - eps


def rect_area(r: Rect) -> float:
    return (r[2] - r[0]) * (r[3] - r[1])


def rotate_rect(r: Rect, rot: float) -> Rect:
    pts = [rotate(x, y, rot) for x in (r[0], r[2]) for y in (r[1], r[3])]
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    return (min(xs), min(ys), max(xs), max(ys))


@dataclass
class Pad:
    """One pad, its offset and size in the footprint's own frame (rotation 0)."""

    number: str
    name: str
    ptype: str
    net: str | None
    x: float
    y: float
    w: float
    h: float
    circle: bool = False
    tht: bool = False


@dataclass
class Part:
    """A top-side footprint: pads and courtyard in its own frame, placement on the board."""

    ref: str
    value: str
    footprint: str
    sheet: str
    pads: list[Pad]
    court: Rect
    x: float = 0.0
    y: float = 0.0
    rot: float = 0.0
    locked: bool = False
    fields: dict[str, str] = field(default_factory=dict)
    on_board: bool = False
    """Already inside the outline: fixed where it is, though an anchor on the board still gets a block."""

    @property
    def prefix(self) -> str:
        return re.sub(r"[0-9]+$", "", self.ref)

    @property
    def nets(self) -> set[str]:
        return {p.net for p in self.pads if p.net}

    def local(self, x: float, y: float, rot: float | None = None) -> tuple[float, float]:
        return rotate(x, y, self.rot if rot is None else rot)

    def pad(self, number: str) -> Pad:
        for p in self.pads:
            if p.number == number:
                return p
        raise KeyError(f"{self.ref} has no pad {number}")

    def pad_pos(
        self, pad: Pad, x: float | None = None, y: float | None = None, rot: float | None = None
    ) -> tuple[float, float]:
        dx, dy = self.local(pad.x, pad.y, rot)
        return (self.x if x is None else x) + dx, (self.y if y is None else y) + dy

    def pad_rect(self, pad: Pad) -> Rect:
        cx, cy = self.pad_pos(pad)
        r = rotate_rect((-pad.w / 2, -pad.h / 2, pad.w / 2, pad.h / 2), self.rot)
        return (cx + r[0], cy + r[1], cx + r[2], cy + r[3])

    def court_at(self, x: float, y: float, rot: float) -> Rect:
        r = rotate_rect(self.court, rot)
        return (x + r[0], y + r[1], x + r[2], y + r[3])

    def court_world(self) -> Rect:
        return self.court_at(self.x, self.y, self.rot)


@dataclass
class Rules:
    """Copper rules the escape router works to."""

    track: float = 0.15
    clearance: float = 0.15
    via: float = 0.6
    drill: float = 0.3


@dataclass
class Board:
    parts: dict[str, Part]
    outline: Rect
    rules: Rules = field(default_factory=Rules)

    def mark_on_board(self) -> None:
        """Marks free parts whose courtyard centre lies inside the outline as placed."""
        o = self.outline
        for p in self.parts.values():
            c = p.court_world()
            cx, cy = (c[0] + c[2]) / 2, (c[1] + c[3]) / 2
            p.on_board = not p.locked and o[0] <= cx <= o[2] and o[1] <= cy <= o[3]

    def nets(self) -> dict[str, list[tuple[str, str]]]:
        """Net name to its (ref, pad number) list, unconnected pads left out."""
        out: dict[str, list[tuple[str, str]]] = {}
        for part in self.parts.values():
            for p in part.pads:
                if p.net:
                    out.setdefault(p.net, []).append((part.ref, p.number))
        return out


CHIP_SIZE = re.compile(r"(?:^|[_:])(01005|0201|0402|0603|0805|1008|1206|1210|1806|1812|2010|2512)(?:_|$)")


def size_class(part: Part) -> tuple:
    """Parts of one class look alike: the same chip size (0402, 0603) and pad count, else the same courtyard."""
    m = CHIP_SIZE.search(part.footprint)
    if m:
        return ("chip", m.group(1), len(part.pads))
    c = part.court
    return (round(c[2] - c[0], 1), round(c[3] - c[1], 1), len(part.pads))


def pin_name(raw: str, number: str) -> str:
    """The pin name without the `_<number>` suffix some libraries append."""
    suffix = "_" + number
    raw = raw.removesuffix(suffix)
    return raw


def connected(net: str | None) -> bool:
    return bool(net) and not net.startswith("unconnected-")


_VALUE = re.compile(r"^\s*([0-9]+(?:[.,][0-9]+)?)\s*([pnuµμmkKMR]?)([0-9]*)\s*(F|H|Ω|R|ohm)?", re.IGNORECASE)
_SCALE = {"p": 1e-12, "n": 1e-9, "u": 1e-6, "µ": 1e-6, "μ": 1e-6, "m": 1e-3, "k": 1e3, "M": 1e6, "R": 1.0, "": 1.0}


def parse_value(text: str) -> float | None:
    """A component value in base units: `100nF`, `4.7µF`, `4u7`, `10k`, `1K5`; None when it does not parse."""
    m = _VALUE.match(text)
    if not m:
        return None
    num, unit, tail, _ = m.groups()
    scale = _SCALE.get(unit, _SCALE.get(unit.lower(), 1.0)) if unit else 1.0
    if unit == "K":
        scale = 1e3
    value = float(num.replace(",", "."))
    if tail:
        value = float(f"{num}.{tail}")
    return value * scale
