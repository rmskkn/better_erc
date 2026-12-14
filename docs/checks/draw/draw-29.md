# `DRAW-29` Pin joined directly to another pin, with no wire between them

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

A pin-on-pin joint is invisible, cannot take a branch, and opens silently when a part is moved; at least `drawing.pin_lead` (1.27 mm, 50 mil, by default) of wire goes between two pins.

**Scope.** A power symbol on a pin is normal and not reported; two pins facing each other over less than `drawing.pin_lead` of wire count as joined.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-29"]`, or for one run with `--set DRAW-29.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.pin_lead` | 1.27 mm | straight wire at a pin or power symbol before the first bend |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-29` reports on it.

### `draw-29_pin_on_pin`

<div class="berc-sheet" markdown>
![The test schematic draw-29_pin_on_pin](../../assets/schematics/draw-29_pin_on_pin.svg#only-light){ width="530" }
![The test schematic draw-29_pin_on_pin](../../assets/schematics/draw-29_pin_on_pin-dark.svg#only-dark){ width="530" }
</div>

```text
  suggestion DRAW-29 #mbv   R1.2 pin at x 50.8 y 45.72 sits on R2.1 pin at x 50.8 y 45.72
                            sheet /, item R1.2 pin, item R2.1 pin
                            fix: move the parts apart: at least the pin lead (`drawing.pin_lead`) of wire between two pins
  suggestion DRAW-29 #t0h   R3.2 pin at x 76.2 y 45.72 is too close to R4.1 pin at x 76.2 y 46.36
                            sheet /, item R3.2 pin, item R4.1 pin
                            fix: move the parts apart: at least the pin lead (`drawing.pin_lead`) of wire between two pins
```

DRAW-29 also fires on the test schematics of other checks: `draw-56_whole_part`.

<!-- berc:generated-end -->
