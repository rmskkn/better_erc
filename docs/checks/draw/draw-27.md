# `DRAW-27` Colour set by hand on wires, labels or text: it carries meaning a black and white print loses

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry, project file: drawing.print.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): colours set on wires, buses, labels and free text, when the project prints in black and white (`drawing.print`).

Off by default: it only matters for a black and white PDF, where hand-set colours vanish. A project that prints in black and white turns it on with `drawing.print = "black_and_white"`, or for one run with `--set drawing.print=black_and_white`.

One finding per sheet and colour counts what the colour is set on and locates each item. Not reported: net class colours (the class is in the data), and the note kinds of `DRAW-32` (their heading names the kind), which are text boxes, texts in a group with a text box, and texts that start with a kind's name such as `TODO:`. Colours of symbol fields, sheet symbols, tables and graphic shapes are not looked at.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-27"]`, or for one run with `--set DRAW-27.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.print` | `colour` | how the schematic is printed; black_and_white reports colours set by hand |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-27` reports on it.

### `draw-27_hand_set_colour`

<div class="berc-sheet" markdown>
![The test schematic draw-27_hand_set_colour](../../assets/schematics/draw-27_hand_set_colour.svg#only-light){ width="1338" }
![The test schematic draw-27_hand_set_colour](../../assets/schematics/draw-27_hand_set_colour-dark.svg#only-dark){ width="1338" }
</div>

```text
  suggestion DRAW-27 #hah   rgb(0, 0, 255) set by hand on 1 label, first label COLD at x 60.96 y 76.2
                            sheet /, item colour rgb(0, 0, 255)
                            fix: say it in a name, a heading or a net class, and take the colour off
  suggestion DRAW-27 #k04   rgb(255, 0, 0) set by hand on 2 wires, 1 label, 1 text, first wire of HOT at x 76.2 y 50.8
                            sheet /, item colour rgb(255, 0, 0)
                            fix: say it in a name, a heading or a net class, and take the colour off
```

<!-- berc:generated-end -->
