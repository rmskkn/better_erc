"""The escape router on synthetic parts: fine-pitch escape, vias, failing nets named."""

from __future__ import annotations

import synth

from placer.model import Board, Pad, Part
from placer.route import escape_check


def qfn_all_nets() -> Board:
    """A 0.5 mm QFN-32 with every pin on its own signal net, leaving the part."""
    pins = {k: (f"P{k}", "bidirectional", f"/S{k}") for k in range(1, 33)}
    u = synth.qfn("U1", "MCU", pins)
    sink = Part(
        "J1",
        "sink",
        "x",
        "/",
        [Pad(str(k), "", "passive", f"/S{k}", 40.0, k, 0.5, 0.5) for k in range(1, 33)],
        (39.0, 0.0, 41.0, 33.0),
    )
    return synth.board(u, sink)


def test_bare_qfn_escapes_on_one_layer():
    b = qfn_all_nets()
    u = b.parts["U1"]
    res = escape_check(b, ["U1"], u.court_world(), 1)
    assert res.failed == {}
    assert res.routed == 32
    assert res.vias == 0


def test_bare_qfn_escapes_off_grid():
    b = qfn_all_nets()
    b.parts["U1"].x = 0.15
    b.parts["U1"].y = 0.07
    res = escape_check(b, ["U1"], b.parts["U1"].court_world(), 2)
    assert res.failed == {}


def test_two_layers_use_vias_where_one_layer_fails():
    """A pin walled in by a same-layer ring of other nets: only a via gets it out."""
    inner = Pad("1", "A", "bidirectional", "/A", 0.0, 0.0, 0.4, 0.4)
    steps = [-1.2 + 0.4 * k for k in range(7)]
    spots = [(x, y) for x in steps for y in steps if max(abs(x), abs(y)) > 1.1]
    ring = [Pad(str(i + 2), "", "passive", "/B", x, y, 0.42, 0.42) for i, (x, y) in enumerate(spots)]
    u = Part("U1", "x", "x", "/", [inner, *ring], (-1.8, -1.8, 1.8, 1.8))
    sink = Part(
        "J1",
        "sink",
        "x",
        "/",
        [Pad("1", "", "passive", "/A", 0, 0, 0.5, 0.5), Pad("2", "", "passive", "/B", 0, 1, 0.5, 0.5)],
        (-0.5, -0.5, 0.5, 1.5),
    )
    sink.x = 30.0
    b = synth.board(u, sink)
    one = escape_check(b, ["U1"], u.court_world(), 1)
    assert "/A" in one.failed, "named as the failing net"
    two = escape_check(b, ["U1"], u.court_world(), 2)
    assert "/A" not in two.failed
    assert two.vias >= 1


def test_ground_drops_to_the_pour_on_two_layers():
    b = synth.mcu()
    from placer.cluster import build_clusters, place_all

    cl = build_clusters(b)
    place_all(b, cl)
    c = cl[0]
    res = escape_check(b, c.members, c.bbox(b), 2)
    assert "GND" not in res.failed
    assert res.failed == {}
