"""One synthetic board per cascade rule: each part lands in the right cluster, under the right rule, legally."""

from __future__ import annotations

import math

import synth

from placer.cluster import Cluster, build_clusters, place_all
from placer.layout import lay_out
from placer.model import Board, rects_overlap
from placer.report import arrangement, overlaps, relation_dist


def placed(b: Board) -> dict[str, Cluster]:
    cl = build_clusters(b)
    place_all(b, cl)
    blocks = lay_out(b, cl)
    assert all(r[0] > b.outline[2] for r in blocks.values()), "blocks sit beyond the board's right edge"
    assert not overlaps(b, cl), "courtyards never overlap"
    for c in cl:
        assert not c.unplaced, f"{c.name}: every part placed"
        assert not c.walls, f"{c.name}: no part walls off a net: {c.walls}"
    return {c.name: c for c in cl}


def rules_of(c: Cluster) -> dict[str, str]:
    return {r: rel.rule.key for r, rel in c.relations.items()}


def pad_dist(b: Board, a: tuple[str, str], z: tuple[str, str]) -> float:
    pa, pz = b.parts[a[0]], b.parts[z[0]]
    ax, ay = pa.pad_pos(pa.pad(a[1]))
    zx, zy = pz.pad_pos(pz.pad(z[1]))
    return math.hypot(ax - zx, ay - zy)


def test_buck_switcher_parts():
    b = synth.buck()
    c = placed(b)["U1"]
    assert rules_of(c) == {
        "C1": "sw_input",
        "L1": "sw_inductor",
        "C3": "sw_bootstrap",
        "C2": "sw_output",
        "R1": "sw_feedback",
        "R2": "sw_feedback",
    }
    sw = pad_dist(b, ("L1", "1"), ("U1", "2"))
    assert sw < 2.0, "inductor at SW, placed before every other part"
    assert sw < pad_dist(b, ("L1", "2"), ("U1", "2")), "the inductor's SW pad faces the SW pin"
    loop = pad_dist(b, ("C1", "1"), ("U1", "3")) + pad_dist(b, ("C1", "2"), ("U1", "1"))
    assert loop < 7.0, "input cap across VIN and GND, next after the inductor"
    assert pad_dist(b, ("C2", "1"), ("L1", "2")) < 3.0, "output cap at the inductor's output"
    for r in ("R1", "R2"):
        to_fb = min(pad_dist(b, (r, p), ("U1", "4")) for p in ("1", "2"))
        to_sw = min(pad_dist(b, (r, p), ("U1", "2")) for p in ("1", "2"))
        assert to_fb < to_sw, f"{r} sits at FB, away from SW"


def test_mcu_decoupling_spread_smallest_closest():
    b = synth.mcu()
    c = placed(b)["U1"]
    assert set(rules_of(c).values()) == {"decoupling"}
    small = [f"C{i}" for i in range(1, 6)]
    pins = {c.relations[r].target[1] for r in small}
    assert pins == {"1", "9", "17", "24", "25"}, "one 100 nF cap per power pin"
    d_small = [relation_dist(b, c, r) for r in small]
    assert max(d_small) < 2.0, d_small
    assert relation_dist(b, c, "C6") >= min(d_small), "the bulk cap is not closer than the small ones"
    assert "C1 at U1.1: decoupling, rank 3" == c.relations["C1"].explain()


def test_crystal_and_load_caps():
    b = synth.crystal()
    c = placed(b)["U1"]
    assert rules_of(c) == {"C1": "decoupling", "Y1": "crystal", "C7": "load_cap", "C8": "load_cap"}
    assert c.relations["C7"].target[0] == "Y1"
    assert c.relations["C8"].target[0] == "Y1"
    assert pad_dist(b, ("Y1", "2"), ("U1", "11")) < 3.0, "crystal at the oscillator pins"
    assert pad_dist(b, ("C7", "1"), ("Y1", "1")) < 3.0, "load cap at the crystal"


def test_connector_esd_and_series():
    b = synth.connector_esd()
    cl = placed(b)
    j, u = cl["J1"], cl["U1"]
    assert rules_of(j) == {"D1": "esd"}
    assert rules_of(u) == {"C1": "decoupling", "R1": "series", "R2": "series"}
    jp, d = b.parts["J1"], b.parts["D1"]
    # The connector's pads sit at its back edge (y < 0): the ESD part goes behind them, not over the mating face.
    assert d.y < jp.y, "ESD part on the board side of the connector"
    assert not rects_overlap(jp.court_world(), d.court_world())
    assert pad_dist(b, ("R1", "2"), ("U1", "20")) < 2.0, "series resistor at the driving pin"


def test_same_size_parts_in_one_row():
    b = synth.pulls()
    c = placed(b)["U1"]
    rs = [f"R{k}" for k in range(2, 8)]
    assert {rules_of(c)[r] for r in rs} == {"pull"}
    a = arrangement(b, rs)
    assert (a.aligned, a.grouped) == (6, 6), "six 0402 pull-ups side by side in one row, one orientation"
    assert len({b.parts[r].rot % 180 for r in rs}) == 1


def test_parts_on_board_stay_put():
    b = synth.mcu()
    for ref in ("U1", "C1"):
        b.parts[ref].x, b.parts[ref].y = 20.0, 20.0 if ref == "U1" else 25.0
    for ref in ("C2", "C3", "C4", "C5", "C6"):
        b.parts[ref].x = 80.0
    b.mark_on_board()
    cl = placed(b)
    assert list(cl) == ["U1"]
    c = cl["U1"]
    assert c.ghost, "the anchor is on the board: the block forms around a stand-in"
    assert sorted(c.members) == ["C2", "C3", "C4", "C5", "C6", "U1"], "C1 is on the board and stays out"
    assert (b.parts["C1"].x, b.parts["C1"].y) == (20.0, 25.0)


def test_satellite_on_board_not_plucked():
    b = synth.mcu()
    b.parts["U1"].x = 80.0
    b.parts["C2"].x, b.parts["C2"].y = 20.0, 20.0
    b.mark_on_board()
    c = placed(b)["U1"]
    assert not c.ghost
    assert "C2" not in c.members
    assert (b.parts["C2"].x, b.parts["C2"].y) == (20.0, 20.0)


def test_every_part_explained():
    for f in (synth.buck, synth.mcu, synth.crystal, synth.connector_esd, synth.pulls):
        b = f()
        cl = placed(b)
        refs = [r for c in cl.values() for r in c.members]
        assert sorted(refs) == sorted(b.parts), f"{f.__name__}: every part in exactly one cluster"
        for c in cl.values():
            for r, rel in c.relations.items():
                assert rel.explain().startswith(f"{r} at "), rel.explain()
