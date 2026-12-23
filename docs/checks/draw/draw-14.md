# `DRAW-14` Connector drawn in the middle of the circuit instead of at the sheet's edge, with its protection beside it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-19, NET-26 |

**Missing:** Connector not at the sheet's edge.

**Data it needs:** drawing geometry, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry), part classes, the power structure, which nets a TVS diode clamps to ground.

**What it catches.** A connector in the middle of its own circuit: parts wired to it stand behind it, on the side away from its pins. And a TVS diode of a connector's line drawn at the far end of the sheet instead of beside the connector.

**Why it matters.** A connector is where the board ends. With the connector at the edge of its circuit and its protection beside it, a reviewer sees at once that every line passes its protection first.

**How to check.** Each connector is judged against its own circuit, the parts wired to it straight or over other parts on the sheet. The way does not lead through another connector: what hangs on that one is its circuit. Another circuit drawn beyond the connector does not count: a sheet holds several blocks side by side.

- Parts behind the connector: the connector's pins leave on one side, left or right. A part of its circuit wholly on the other side, at the connector's height, is a finding. A connector with pins on both sides has no back and is not judged. Other connectors, test points and jumpers behind it are fine.
- Protection far away: for each line of the connector, the nearest TVS diode from that net to a ground, drawn on the same sheet. It is a finding when the gap between the two symbols is above `protection_max`. A second TVS farther along the line is fine, and so is one that stands nearer to another connector of the same line. Zener diodes and protection on another sheet are not judged.

The default of `protection_max` (80 mm) is a chosen value: about a quarter of an A3 sheet's height.

**Fix.** Put the connector at the outer edge of its circuit with the circuit on the side of its pins, and draw the TVS between the connector and the first part it protects.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-14"]`, or for one run with `--set DRAW-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-14.protection_max` | 80 mm | farthest the nearest TVS diode of a connector's line may stand from the connector, gap between the symbols |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-14` reports on it.

### `draw-14_connector_inside`

<div class="berc-sheet" markdown>
![The test schematic draw-14_connector_inside](../../assets/schematics/draw-14_connector_inside.svg#only-light){ width="1971" }
![The test schematic draw-14_connector_inside](../../assets/schematics/draw-14_connector_inside-dark.svg#only-dark){ width="1971" }
</div>

```text
  suggestion DRAW-14 #70f   R1 stands behind J1, on its right, and is wired to it: the connector is in the middle of its circuit
                            sheet /, part J1, item J1 body
                            related: part R1
                            fix: put the connector at the outer edge of its circuit, all its parts on the side of its pins
  suggestion DRAW-14 #5ky   D1, the nearest TVS on /LINE_4 of J4, stands 95.25 mm from the connector, more than 80
                            sheet /, part D1, part J4
                            related: net /LINE_4
                            fix: draw the protection beside the connector, before the parts it protects
                            input in1:1b2dd5201da9de06
```

### `draw-14_two_connectors`

```text
  suggestion DRAW-14 #cav   R2 stands behind J3, on its right, and is wired to it: the connector is in the middle of its circuit
                            sheet /, part J3, item J3 body
                            related: part R2
                            fix: put the connector at the outer edge of its circuit, all its parts on the side of its pins
```

<!-- berc:generated-end -->
