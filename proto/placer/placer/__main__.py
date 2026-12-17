"""placer BOARD.kicad_pcb OUT_DIR: mode 1, the cluster pass, on a copy of a KiCad board."""

from __future__ import annotations

import argparse
import sys
import time

from .kicad_io import load
from .pipeline import Options, place, write


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="placer", description=__doc__)
    ap.add_argument("board", help="input .kicad_pcb; it is read, never written")
    ap.add_argument("out", help="output folder: the grouped board copy, report.md, report.json, pictures")
    ap.add_argument("--layers", default="1,2", help="escape checks to run: 1, 2 or 1,2 (default)")
    ap.add_argument("--no-hand", action="store_true", help="skip the escape check of the hand placement")
    ap.add_argument("--only", default="", help="comma-separated cluster names to build, for quick looks")
    ap.add_argument("--jobs", type=int, default=0, help="parallel escape checks (default: all CPUs)")
    ap.add_argument("--no-pictures", action="store_true", help="skip the PNG pictures")
    ap.add_argument(
        "--all-parts",
        action="store_true",
        help="parts inside the outline join blocks too, to compare with a finished board (default: they stay put)",
    )
    a = ap.parse_args(argv)
    opts = Options(
        layers=tuple(int(x) for x in a.layers.split(",") if x),
        hand=not a.no_hand,
        only=tuple(x for x in a.only.split(",") if x),
        jobs=a.jobs,
        pictures=not a.no_pictures,
        all_parts=a.all_parts,
    )
    t = time.monotonic()
    board, kb = load(a.board)
    run = place(board, opts)
    data = write(run, kb, a.board, a.out, opts)
    s = data["score"]
    if data["on_board"] is not None:
        print(f"{data['on_board']} parts inside the outline stay put")
    print(
        f"{s['clusters']} clusters, {s['placed']}/{s['parts']} parts placed, {s['overlaps']} overlaps, {s['violations']} distance violations (hand {s['hand_violations']})"
    )
    for layers, e in sorted(s["escape"].items()):
        print(
            f"escape {layers}L: {e['routed']}/{e['nets']} nets, {e['clean_clusters']}/{s['clusters']} clusters clean of signal failures"
        )
    print(f"{a.out}/report.md, {time.monotonic() - t:.0f} s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
