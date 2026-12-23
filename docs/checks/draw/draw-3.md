# `DRAW-3` Symbol pin, wire end, label anchor or sheet pin off the 1.27 mm connection grid ≈ WIRE-3

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry. **Folds in:** [`WIRE-3`](../wire/wire-3.md).

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): pins, wire ends, label anchors and sheet pins against the connection grid (`DRAW-3.grid`).

**What it catches.** A symbol, a sheet pin, a wire or a label whose connection point is not on the 1.27 mm (50 mil) grid.

**Why it matters.** KiCad connects only coinciding points: an item half a step off looks connected and is not. Everything wired to an off-grid pin has to leave the grid too, and the next part placed beside it no longer meets the wire.

**How to check.** Both coordinates of every connection point must be multiples of the grid. A symbol gives one finding however many of its pins are off, joined wires give one, and what only follows an item already reported is left out: a wire drawn straight from an off-grid pin, a label on that wire.

**Scope.** Hidden pins of parts and pins of type N.C. take no wire and are not looked at. Buses and bus entries are left out.

The 1.27 mm of `grid` is KiCad's default connection grid (50 mil).

**Fix.** Move the item onto the grid (KiCad: Align Elements to Grid), then check that its wires still touch it. A symbol with only some pins off the grid needs its library symbol fixed.

**References.** KiCad ERC "Symbol pin or wire end off connection grid" (`endpoint_off_grid`).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-3"]`, or for one run with `--set DRAW-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-3.grid` | 1.27 mm | the connection grid pins, wire ends and labels must lie on |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-3` reports on it.

### `draw-3_off_grid`

<div class="berc-sheet" markdown>
![The test schematic draw-3_off_grid](../../assets/schematics/draw-3_off_grid.svg#only-light){ width="1001" }
![The test schematic draw-3_off_grid](../../assets/schematics/draw-3_off_grid-dark.svg#only-dark){ width="1001" }
</div>

```text
  warning    DRAW-3 #thh    R2 has 2 pins off the 1.27 mm connection grid, at x 76.84 y 35.56
                            sheet /, part R2, item R2 body
                            fix: move it onto the grid, then check that what it was drawn to still touches it
  warning    DRAW-3 #g0d    label MID is off the 1.27 mm connection grid, at x 134.62 y 32.39
                            sheet /, item label MID
                            fix: move it onto the grid, then check that what it was drawn to still touches it
  warning    DRAW-3 #ckp    power GND has a pin off the 1.27 mm connection grid, at x 160.02 y 51.44
                            sheet /, item power GND
                            fix: move it onto the grid, then check that what it was drawn to still touches it
  warning    DRAW-3 #jn7    sheet Child pin B is off the 1.27 mm connection grid, at x 101.6 y 94.62
                            sheet /, item sheet Child pin B
                            fix: move it onto the grid, then check that what it was drawn to still touches it
  warning    DRAW-3 #pj3    wire of STB has an end off the 1.27 mm connection grid, at x 109.22 y 34.93
                            sheet /, item wire of STB
                            fix: move it onto the grid, then check that what it was drawn to still touches it
```

DRAW-3 also fires on the test schematics of other checks: `draw-29_pin_on_pin`, `draw-34_power_row`, `draw-36_turned_parts`, `draw-41_pin_lead`.

<!-- berc:generated-end -->
