# `DRAW-4` Wire end or pin on the middle of another wire without a junction: drawn as a T, not connected ≈ WIRE-15

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry. **Folds in:** [`WIRE-15`](../wire/wire-15.md).

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): wire ends, pins and sheet pins against the wires of their sheet, with its junctions and labels.

**What it catches.** A wire end or a pin that lies on the interior of another wire with no junction there.

**Why it matters.** The eye reads a T as a joint whether the dot is there or not; KiCad joins a wire end to the middle of a wire only through a junction, so the net splits silently. ERC reports at most a dangling end.

**How to check.** Each wire end and pin against the interior of every wire segment of its sheet; no junction at that point is a finding.

**Scope.** A label at the point joins what meets there, so it is not reported. Two wires on one line overlap instead of forming a T: that is [`DRAW-6`](draw-6.md). Buses, pins of type N.C. and hidden pins of parts are left out.

**Fix.** Add a junction where the two should join; end the wire short or move the pin where they should not.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-4` reports on it.

### `draw-4_t_without_junction`

<div class="berc-sheet" markdown>
![The test schematic draw-4_t_without_junction](../../assets/schematics/draw-4_t_without_junction.svg#only-light){ width="1163" }
![The test schematic draw-4_t_without_junction](../../assets/schematics/draw-4_t_without_junction-dark.svg#only-dark){ width="1163" }
</div>

```text
  warning    DRAW-4 #g34    R7.2 pin sits on the middle of wire of NETD at x 50.8 y 101.6 with no junction: drawn as a T, not connected there
                            sheet /, item R7.2 pin, item wire of NETD
                            fix: add a junction where they should join, or move them apart where they should not
  warning    DRAW-4 #tvn    wire of R1.2 ends on the middle of wire of NETA at x 50.8 y 50.8 with no junction: drawn as a T, not connected there
                            sheet /, item wire of NETA, item wire of R1.2
                            fix: add a junction where they should join, or move them apart where they should not
```

DRAW-4 also fires on the test schematics of other checks: `draw-41_pin_lead`, `draw-41_test_points`.

<!-- berc:generated-end -->
