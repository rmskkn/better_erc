"""Reads a .kicad_pcb into the model through pcbnew and writes the placed copy with one group per cluster."""

from __future__ import annotations

import glob
import os
import sys

from .model import Board, Pad, Part, Rect, Rules, connected, pin_name, rect_union, rotate

NM = 1e6


def import_pcbnew():
    """Imports pcbnew; outside KiCad's own Python it looks in KICAD_PYTHONPATH, then the system site-packages."""
    try:
        import pcbnew

        return pcbnew
    except ImportError:
        pass
    ver = f"python{sys.version_info.major}.{sys.version_info.minor}"
    dirs = [d for d in os.environ.get("KICAD_PYTHONPATH", "").split(os.pathsep) if d]
    dirs += [os.path.dirname(p) for p in glob.glob(f"/usr/lib*/{ver}/site-packages/pcbnew.py")]
    for d in dirs:
        if os.path.exists(os.path.join(d, "pcbnew.py")) and d not in sys.path:
            sys.path.append(d)
    import pcbnew

    return pcbnew


def _mm(v) -> float:
    return v / NM


def _local_rect(fp, pts: list[tuple[float, float]]) -> Rect:
    """Bounding box of world points in the footprint's own frame."""
    ox, oy = _mm(fp.GetPosition().x), _mm(fp.GetPosition().y)
    rot = fp.GetOrientationDegrees()
    xs, ys = [], []
    for x, y in pts:
        lx, ly = rotate(x - ox, y - oy, -rot)
        xs.append(lx)
        ys.append(ly)
    return (min(xs), min(ys), max(xs), max(ys))


def _pad(pcbnew, p) -> Pad:
    rel = p.GetFPRelativePosition()
    w, h = _mm(p.GetSize(pcbnew.F_Cu).x), _mm(p.GetSize(pcbnew.F_Cu).y)
    porient = p.GetFPRelativeOrientation().AsDegrees() % 180
    if abs(porient - 90) < 1:
        w, h = h, w
    elif abs(porient) > 1:
        bb = rotate_size(w, h, porient)
        w, h = bb
    net = p.GetNetname()
    number = p.GetNumber()
    return Pad(
        number=number,
        name=pin_name(p.GetPinFunction(), number),
        ptype=p.GetPinType(),
        net=net if connected(net) else None,
        x=_mm(rel.x),
        y=_mm(rel.y),
        w=w,
        h=h,
        circle=p.GetShape(pcbnew.F_Cu) == pcbnew.PAD_SHAPE_CIRCLE,
        tht=p.GetAttribute() == pcbnew.PAD_ATTRIB_PTH,
    )


def rotate_size(w: float, h: float, deg: float) -> tuple[float, float]:
    from .model import rotate_rect

    r = rotate_rect((-w / 2, -h / 2, w / 2, h / 2), deg)
    return r[2] - r[0], r[3] - r[1]


def _part(pcbnew, fp) -> Part:
    pads = [_pad(pcbnew, p) for p in fp.Pads() if p.GetNumber()]
    court: Rect | None = None
    cy = fp.GetCourtyard(pcbnew.F_CrtYd)
    pts = []
    for i in range(cy.OutlineCount()):
        ol = cy.Outline(i)
        pts += [(_mm(ol.CPoint(j).x), _mm(ol.CPoint(j).y)) for j in range(ol.PointCount())]
    if pts:
        court = _local_rect(fp, pts)
    else:
        for p in pads:
            court = rect_union(
                court, (p.x - p.w / 2 - 0.25, p.y - p.h / 2 - 0.25, p.x + p.w / 2 + 0.25, p.y + p.h / 2 + 0.25)
            )
    if court is None:
        court = (-0.5, -0.5, 0.5, 0.5)
    fields = {k: str(v) for k, v in dict(fp.GetFieldsText()).items()}
    bottom = fp.GetLayer() != pcbnew.F_Cu
    return Part(
        ref=fp.GetReference(),
        value=fp.GetValue(),
        footprint=fp.GetFPIDAsString(),
        sheet=fp.GetSheetname() or "/",
        pads=pads,
        court=court,
        x=_mm(fp.GetPosition().x),
        y=_mm(fp.GetPosition().y),
        rot=fp.GetOrientationDegrees() % 360,
        locked=fp.IsLocked() or bottom or not pads,
        fields=fields,
    )


def load(path: str) -> tuple[Board, object]:
    """The board model and the pcbnew board it came from."""
    pcbnew = import_pcbnew()
    kb = pcbnew.LoadBoard(path)
    parts = {fp.GetReference(): _part(pcbnew, fp) for fp in kb.GetFootprints()}
    bb = kb.GetBoardEdgesBoundingBox()
    outline = (_mm(bb.GetLeft()), _mm(bb.GetTop()), _mm(bb.GetRight()), _mm(bb.GetBottom()))
    nc = kb.GetDesignSettings().m_NetSettings.GetDefaultNetclass()
    rules = Rules(
        track=_mm(nc.GetTrackWidth()),
        clearance=_mm(nc.GetClearance()),
        via=_mm(nc.GetViaDiameter()),
        drill=_mm(nc.GetViaDrill()),
    )
    return Board(parts=parts, outline=outline, rules=rules), kb


def save(kb, board: Board, groups: dict[str, list[str]], path: str) -> None:
    """Moves every footprint to its model placement, groups clusters by name and saves to `path`."""
    pcbnew = import_pcbnew()
    fps = {fp.GetReference(): fp for fp in kb.GetFootprints()}
    left = set()
    for refs in groups.values():
        for ref in refs:
            g = fps[ref].GetParentGroup()
            if g is not None:
                g.RemoveItem(fps[ref])
                left.add(g)
    for g in left:
        if not list(g.GetItems()):
            kb.Remove(g)
    for ref, part in board.parts.items():
        if part.locked:
            continue
        fp = fps[ref]
        fp.SetOrientationDegrees(part.rot)
        fp.SetPosition(pcbnew.VECTOR2I(round(part.x * NM), round(part.y * NM)))
    for name, refs in groups.items():
        g = pcbnew.PCB_GROUP(kb)
        g.SetName(name)
        kb.Add(g)
        for ref in refs:
            g.AddItem(fps[ref])
    kb.Save(path)
