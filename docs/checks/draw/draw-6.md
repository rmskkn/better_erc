# `DRAW-6` Wire drawn on top of another wire, or of zero length (left over after a drag)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): each wire segment, and each pair of them on one line.

**What it catches.** A wire segment whose two ends are the same point, and two segments that share more than a point of one line, whether one covers the other or they overlap in part.

**Why it matters.** Overlapping and zero-length pieces make junctions nobody drew. Deleting or moving one of two doubled segments leaves the other behind, so an edit that looks done is not.

**Scope.** Segments that meet end to end, form a T or cross are not reported. Buses are left out.

**Fix.** Delete the part drawn twice, or the segment of no length.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-6` reports on it.

### `draw-6_doubled_wire`

<div class="berc-sheet" markdown>
![The test schematic draw-6_doubled_wire](../../assets/schematics/draw-6_doubled_wire.svg#only-light){ width="530" }
![The test schematic draw-6_doubled_wire](../../assets/schematics/draw-6_doubled_wire-dark.svg#only-dark){ width="530" }
</div>

```text
  suggestion DRAW-6 #2mz    wire of GND is drawn on top of another segment of it from x 50.8 y 45.72 to x 50.8 y 50.8
                            sheet /, item wire of GND
                            fix: delete the part drawn twice
  suggestion DRAW-6 #5h2    wire of IN2 at x 76.2 y 30.48 has no length
                            sheet /, item wire of IN2
                            fix: delete it
```

<!-- berc:generated-end -->
