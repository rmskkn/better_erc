# `LAY-20` Pin-1 orientation differs between connectors of one type

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** Connector footprints, the positions of their numbered pads and the board side.

**What it catches.** Several connectors of the same type in one row on the board placed with different pin-1 orientations (one with pin 1 left, the next with pin 1 right) without a reason.

**Why it matters.** People plug cables by habit: if the first header has pin 1 at the top left, they expect it on the next one. Mixed orientations lead to reversed cables, and for power headers to damage. It also makes the harness drawing harder to read.

**Example.** A board with four identical 6-pin sensor headers along one edge, three rotated 0° and one rotated 180° to ease routing: the fourth sensor gets its cable reversed at the first installation.

**How to check.** Group the fitted connectors by footprint, board side and the direction their pins run, and split each group into rows: connectors that stand in line with their pins, at most `row` apart across. Where pin 1 is at one end on some and at the other end on the rest, report the fewer ones, or all of them when it is a tie. Connectors on facing board edges or at a right angle to each other are not compared: there the edge gives the reason. Connectors without a pad numbered `1` (USB-C) are left out. The 3 mm of `row` is a chosen value.

**Fix.** One orientation per connector type, or keyed connectors where routing forces a different orientation.

**References.** KLC F5.1 (pin-1 marks visible after mating); KiCad PCB "Placing and moving footprints".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-20"]`, or for one run with `--set LAY-20.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-20.row` | 3 mm | how far connectors may be out of line and still stand in one row |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-20` reports on it.

### `lay-20_connector_orientation`

<div class="berc-sheet" markdown>
![The test schematic lay-20_connector_orientation](../../assets/schematics/lay-20_connector_orientation.svg#only-light){ width="1816" }
![The test schematic lay-20_connector_orientation](../../assets/schematics/lay-20_connector_orientation-dark.svg#only-dark){ width="1816" }
</div>

```text
  suggestion LAY-20 #048    Connector_PinHeader_2.54mm:PinHeader_1x04_P2.54mm_Vertical in one row: pin 1 is at the left end on J1, J2 and J3, at the right end on J4
                            part J4
                            related: part J1, part J2, part J3
                            fix: turn them the same way, or use a keyed connector where the routing needs the other orientation
  suggestion LAY-20 #ahy    Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical in one row: pin 1 is at the left end on J8, at the right end on J9
                            part J8, part J9
                            fix: turn them the same way, or use a keyed connector where the routing needs the other orientation
```

<!-- berc:generated-end -->
