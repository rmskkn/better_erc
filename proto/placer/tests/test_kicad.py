"""The CLI on real .kicad_pcb files: a synthetic board written with pcbnew, and lab boards named by a setting.

Lab boards are not open source and stay outside the repo: PLACER_BOARDS names .kicad_pcb files, separated by
`:`. Each is copied to a temporary folder first; the placer never writes next to the input.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil

import pytest
import synth

from placer.__main__ import main
from placer.kicad_io import import_pcbnew, load


def _pcbnew():
    try:
        return import_pcbnew()
    except ImportError:
        pytest.skip("skipped: pcbnew (KiCad's Python module) missing")


OUTSIDE = (70.0, 10.0)
"""Offset that puts a synthetic part beyond the outline's right edge, where it joins a block."""


def write_board(pcbnew, board, path: str, inside: tuple[str, ...] = ()) -> None:
    """Writes a model board as a .kicad_pcb: outline, footprints with SMD pads, nets and courtyards.

    Parts named in `inside` go inside the outline at their model position plus 10 mm; the rest go beyond it.
    """
    kb = pcbnew.BOARD()
    nm = lambda v: round(v * 1e6)
    o = board.outline
    pts = [(o[0], o[1]), (o[2], o[1]), (o[2], o[3]), (o[0], o[3])]
    for a, b in zip(pts, pts[1:] + pts[:1], strict=True):
        s = pcbnew.PCB_SHAPE(kb)
        s.SetShape(pcbnew.SHAPE_T_SEGMENT)
        s.SetLayer(pcbnew.Edge_Cuts)
        s.SetStart(pcbnew.VECTOR2I(nm(a[0]), nm(a[1])))
        s.SetEnd(pcbnew.VECTOR2I(nm(b[0]), nm(b[1])))
        kb.Add(s)
    nets = {}
    for n in sorted(board.nets()):
        ni = pcbnew.NETINFO_ITEM(kb, n)
        kb.Add(ni)
        nets[n] = ni
    for part in board.parts.values():
        fp = pcbnew.FOOTPRINT(kb)
        fp.SetReference(part.ref)
        fp.SetValue(part.value)
        for p in part.pads:
            pad = pcbnew.PAD(fp)
            pad.SetNumber(p.number)
            pad.SetAttribute(pcbnew.PAD_ATTRIB_SMD)
            pad.SetShape(pcbnew.PAD_SHAPE_RECTANGLE)
            pad.SetSize(pcbnew.VECTOR2I(nm(p.w), nm(p.h)))
            pad.SetLayerSet(pad.SMDMask())
            pad.SetFPRelativePosition(pcbnew.VECTOR2I(nm(p.x), nm(p.y)))
            pad.SetPinFunction(p.name)
            pad.SetPinType(p.ptype)
            if p.net:
                pad.SetNet(nets[p.net])
            fp.Add(pad)
        c = part.court
        cpts = [(c[0], c[1]), (c[2], c[1]), (c[2], c[3]), (c[0], c[3])]
        for a, b in zip(cpts, cpts[1:] + cpts[:1], strict=True):
            s = pcbnew.PCB_SHAPE(fp)
            s.SetShape(pcbnew.SHAPE_T_SEGMENT)
            s.SetLayer(pcbnew.F_CrtYd)
            s.SetStart(pcbnew.VECTOR2I(nm(a[0]), nm(a[1])))
            s.SetEnd(pcbnew.VECTOR2I(nm(b[0]), nm(b[1])))
            s.SetWidth(nm(0.05))
            fp.Add(s)
        dx, dy = (10.0, 10.0) if part.ref in inside else OUTSIDE
        fp.SetPosition(pcbnew.VECTOR2I(nm(part.x + dx), nm(part.y + dy)))
        fp.SetOrientationDegrees(part.rot)
        kb.Add(fp)
    kb.Save(path)


def digest(path: str) -> str:
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def check_output(pcbnew, src: str, out: str, pictures: bool = True) -> dict:
    stem = os.path.splitext(os.path.basename(src))[0]
    placed = os.path.join(out, stem + ".kicad_pcb")
    with open(os.path.join(out, "report.json")) as f:
        data = json.load(f)
    assert data["score"]["overlaps"] == 0
    assert data["score"]["unplaced"] == 0
    kb = pcbnew.LoadBoard(placed)
    edge = kb.GetBoardEdgesBoundingBox().GetRight()
    groups = {g.GetName(): g for g in kb.Groups()}
    for c in data["clusters"]:
        g = groups[c["name"]]
        refs = {i.GetReference() for i in g.GetItems() if isinstance(i, pcbnew.FOOTPRINT)}
        members = {p["ref"] for p in c["parts"]}
        if c["ghost"]:
            assert c["anchor"] not in refs, "an anchor on the board stays out of its block's group"
            members.discard(c["anchor"])
            drawn = [i for i in g.GetItems() if i.GetLayer() == pcbnew.Dwgs_User]
            assert len(drawn) == 5, "the anchor's courtyard outline and reference stand in for it"
        else:
            assert c["anchor"] in refs
        assert refs == members, c["name"]
        for i in g.GetItems():
            assert i.GetBoundingBox().GetLeft() > edge, f"{c['name']} lies beyond the board's right edge"
    assert os.path.exists(os.path.join(out, "report.md"))
    assert os.path.exists(os.path.join(out, "layout.png")) == pictures
    return data


def test_synthetic_board_round_trip(tmp_path):
    pcbnew = _pcbnew()
    b = synth.connector_esd()
    for name, part in synth.buck().parts.items():
        part.ref = name.replace("U", "U9").replace("C", "C9").replace("L", "L9").replace("R", "R9")
        b.parts[part.ref] = part
        for p in part.pads:
            p.net = p.net if p.net in (None, "GND") else "/buck/" + p.net.lstrip("/")
    src = str(tmp_path / "synth.kicad_pcb")
    write_board(pcbnew, b, src)
    loaded, _ = load(src)
    assert sorted(loaded.parts) == sorted(b.parts)
    before = digest(src)
    out = str(tmp_path / "out")
    assert main([src, out, "--jobs", "1"]) == 0
    assert digest(src) == before, "the input board is never written"
    data = check_output(pcbnew, src, out)
    names = {c["name"] for c in data["clusters"]}
    assert {"J1", "U1", "U91"} <= names
    rules = {p["ref"]: p["rule"] for c in data["clusters"] for p in c["parts"]}
    assert rules["D1"] == "esd"
    assert rules["L91"] == "sw_inductor"
    assert data["score"]["escape"]["2"]["failed_signals"] == 0


def test_parts_on_board_stay(tmp_path):
    """U1 and C1 sit inside the outline: they keep their spots; C2 to C6 form U1's block around a stand-in."""
    pcbnew = _pcbnew()
    b = synth.mcu()
    b.parts["U1"].rot = 90.0
    src = str(tmp_path / "mcu.kicad_pcb")
    write_board(pcbnew, b, src, inside=("U1", "C1"))
    out = str(tmp_path / "out")
    assert main([src, out, "--jobs", "1", "--no-pictures"]) == 0
    data = check_output(pcbnew, src, out, pictures=False)
    assert data["on_board"] == 2
    (c,) = data["clusters"]
    assert c["ghost"]
    assert {p["ref"] for p in c["parts"]} == {"U1", "C2", "C3", "C4", "C5", "C6"}
    kb = pcbnew.LoadBoard(os.path.join(out, "mcu.kicad_pcb"))
    for ref in ("U1", "C1"):
        pos = kb.FindFootprintByReference(ref).GetPosition()
        assert (pos.x, pos.y) == (10_000_000, 10_000_000), f"{ref} stays where it was"
    assert kb.FindFootprintByReference("U1").GetOrientationDegrees() == 90.0
    with open(os.path.join(out, "report.md")) as f:
        md = f.read()
    assert "U1: cluster anchor, stays on the board" in md
    assert "2 stay where they are" in md


def lab_boards() -> list[str]:
    return [p for p in os.environ.get("PLACER_BOARDS", "").split(":") if p]


@pytest.mark.parametrize("src", lab_boards() or [None])
def test_lab_board(src, tmp_path):
    if src is None:
        pytest.skip("skipped: PLACER_BOARDS not set (lab boards stay outside the repo)")
    pcbnew = _pcbnew()
    if not os.path.exists(src):
        pytest.skip(f"skipped: {src} missing")
    base = os.path.splitext(src)[0]
    copy = tmp_path / "in"
    copy.mkdir()
    for ext in (".kicad_pcb", ".kicad_pro", ".kicad_dru"):
        if os.path.exists(base + ext):
            shutil.copyfile(base + ext, copy / (os.path.basename(base) + ext))
    local = str(copy / os.path.basename(src))
    assert main([local, str(tmp_path / "out"), "--no-pictures"]) == 0
    data = check_output(pcbnew, local, str(tmp_path / "out"), pictures=False)
    assert data["score"]["placed"] == data["score"]["parts"]
