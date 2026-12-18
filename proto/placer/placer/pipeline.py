"""Mode 1 from board file to output folder: clusters, layout, escape checks, report, pictures, grouped board."""

from __future__ import annotations

import json
import os
import shutil
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass
from multiprocessing import get_context

from .cluster import Cluster, build_clusters, place_all
from .layout import block, lay_out
from .model import Board, Rect, rect_inflate
from .png import cluster_png, layout_png
from .report import Placement, as_json, escape_summary, markdown, overlaps, restore, score_cluster, snapshot, total
from .roles import Netlist
from .route import MARGIN, RouteResult, escape_check

HAND_INSIDE_MIN = 0.5
"""The input counts as placed by hand when at least this share of its free parts sits inside the outline."""
HAND_SPAN_MAX = 60.0
"""A hand-placed cluster spread wider than this is not escape-checked: its frame would take in half the board, mm."""


@dataclass
class Options:
    layers: tuple[int, ...] = (1, 2)
    hand: bool = True
    only: tuple[str, ...] = ()
    jobs: int = 0
    pictures: bool = True
    all_parts: bool = False
    """Parts inside the outline join blocks too, to compare with a finished board."""


@dataclass
class Run:
    board: Board
    clusters: list[Cluster]
    blocks: dict[str, Rect]
    placed: Placement
    hand: Placement
    routes: dict[tuple[str, str, int], RouteResult]
    hand_placed: bool
    on_board: int | None


_JOB: tuple[Board, list[Cluster], Placement, Placement] | None = None


def _init(job: tuple[Board, list[Cluster], Placement, Placement]) -> None:
    global _JOB
    _JOB = job


def _check(job: tuple[int, str, int]) -> tuple[tuple[str, str, int], RouteResult]:
    assert _JOB is not None, "the worker gets the run from _init"
    board, clusters, placed, hand = _JOB
    i, which, layers = job
    c = clusters[i]
    restore(board, placed if which == "placed" else hand)
    frame = block(board, c) if which == "placed" else rect_inflate(c.bbox(board), 1.0)
    return (c.name, which, layers), escape_check(board, c.members, frame, layers)


def _hand_frame_ok(board: Board, c: Cluster) -> bool:
    b = c.bbox(board)
    return max(b[2] - b[0], b[3] - b[1]) <= HAND_SPAN_MAX


def hand_placed(board: Board) -> bool:
    o = board.outline
    free = [p for p in board.parts.values() if not p.locked]
    inside = sum(1 for p in free if o[0] <= p.x <= o[2] and o[1] <= p.y <= o[3])
    return bool(free) and inside >= HAND_INSIDE_MIN * len(free)


def place(board: Board, opts: Options) -> Run:
    """Builds and places every cluster, lays the blocks out and runs the escape checks."""
    global _JOB
    if opts.all_parts:
        for p in board.parts.values():
            p.on_board = False
    on_board = None if opts.all_parts else sum(p.on_board for p in board.parts.values())
    hand = snapshot(board)
    # Without all_parts, blocks hold only parts outside the outline: their input spot says nothing of a hand placement.
    by_hand = opts.all_parts and hand_placed(board)
    clusters = build_clusters(board)
    if opts.only:
        clusters = [c for c in clusters if c.name in opts.only]
    place_all(board, clusters)
    blocks = lay_out(board, clusters)
    placed = snapshot(board)
    jobs = []
    restore(board, hand)
    for i, c in enumerate(clusters):
        for layers in opts.layers:
            jobs.append((i, "placed", layers))
            if opts.hand and by_hand and _hand_frame_ok(board, c):
                jobs.append((i, "hand", layers))
    restore(board, placed)
    # Biggest clusters first, so the pool does not wait on one at the end.
    jobs.sort(key=lambda j: -len(clusters[j[0]].members))
    state = (board, clusters, placed, hand)
    routes: dict[tuple[str, str, int], RouteResult] = {}
    n = opts.jobs or os.cpu_count() or 1
    if n > 1 and len(jobs) > 1:
        # forkserver, not fork: pcbnew leaves threads behind in this process.
        with ProcessPoolExecutor(n, mp_context=get_context("forkserver"), initializer=_init, initargs=(state,)) as pool:
            routes.update(pool.map(_check, jobs, chunksize=1))
    else:
        _init(state)
        routes.update(map(_check, jobs))
        _JOB = None
    restore(board, placed)
    return Run(board, clusters, blocks, placed, hand, routes, by_hand, on_board)


def score(run: Run, source: str) -> tuple[str, dict]:
    """The report as Markdown and as JSON."""
    nl = Netlist(run.board)
    scores = []
    for c in run.clusters:
        s = score_cluster(run.board, c, run.hand, run.placed)
        for (name, which, layers), r in run.routes.items():
            if name == c.name:
                (s.escape if which == "placed" else s.hand_escape)[layers] = escape_summary(r, nl)
        scores.append(s)
    ov = overlaps(run.board, run.clusters)
    t = total(scores, len(ov))
    md = markdown(t, scores, source, run.hand_placed, run.on_board)
    if ov:
        md += "\n## Courtyard overlaps\n\n" + "\n".join(f"- {a} and {b}" for a, b in ov) + "\n"
    data = as_json(t, scores)
    data["overlaps"] = ov
    data["hand_placed"] = run.hand_placed
    data["on_board"] = run.on_board
    return md, data


def write(run: Run, kb, src: str, out: str, opts: Options) -> dict:
    """Writes the grouped board copy, report.md, report.json and the pictures into `out`."""
    from .kicad_io import save

    os.makedirs(out, exist_ok=True)
    stem = os.path.splitext(os.path.basename(src))[0]
    board_out = os.path.join(out, stem + ".kicad_pcb")
    assert os.path.abspath(board_out) != os.path.abspath(src), "the output never overwrites the input board"
    for ext in (".kicad_pro", ".kicad_dru"):
        side = os.path.splitext(src)[0] + ext
        if os.path.exists(side):
            shutil.copyfile(side, os.path.join(out, stem + ext))
    groups = {
        c.name: [r for r in c.members if r not in c.unplaced and not (c.ghost and r == c.anchor)] for c in run.clusters
    }
    ghosts = {c.name: c.anchor for c in run.clusters if c.ghost}
    save(kb, run.board, groups, ghosts, board_out)
    md, data = score(run, os.path.basename(src))
    with open(os.path.join(out, "report.md"), "w") as f:
        f.write(md)
    with open(os.path.join(out, "report.json"), "w") as f:
        json.dump(data, f, indent=1)
    if opts.pictures:
        layout_png(os.path.join(out, "layout.png"), run.board, run.clusters, run.blocks)
        os.makedirs(os.path.join(out, "clusters"), exist_ok=True)
        top = max(opts.layers)
        for c in run.clusters:
            r = run.routes.get((c.name, "placed", top))
            path = os.path.join(out, "clusters", c.name.replace("/", "_").replace(" ", "_") + ".png")
            cluster_png(path, run.board, c, rect_inflate(block(run.board, c), MARGIN), r)
    return data
