# `DRAW-11` Net label written vertically where a horizontal wire stub would carry it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-21, NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** A local, global or hierarchical label written up or down where it fits written across: on the horizontal wire it already lies on, or at the free end of a vertical wire, with a new horizontal stub for a local label's text (one bend).

**Why it matters.** Labels are the most read text on a sheet; vertical ones slow every reading, and a horizontal stub almost always fits.

**Example.** On B201A, `DUT_RST` sits on top of the drop at x 187.96 y 223.52 written down beside its wire; a stub of 10.16 mm to the right clears Q1501, and the label goes on it written across. `VBUS_A_S`, a hierarchical label on the top end of a short drop, fits written right from the same point.

**How to check.** For each label written up or down, not on a bus and not in the middle of a vertical wire: try it written to the right, then to the left. A local label lies on a wire at least as long as its text and `drawing.label.stub_extra` (the rule of `DRAW-28`): the horizontal wire already there, else a new stub from the vertical wire's free end, where no other wire, pin or junction meets it, or out of the corner the label sits on, away from the horizontal wire there (a T): `BLEED` on B201A sits on the corner of its drop and the short wire to its port, and fits on a stub out the other way. A global or hierarchical label's flag starts at the anchor. The text or flag keeps the clearance margins of `DRAW-34` from everything drawn, but its own net's wire where it lies on it; the stub touches no other wire or pin. Labels are placed top to bottom, left to right, each clear of those placed before it.

**Fix.** Turn the label to 0° or 180° and draw the stub the finding names.

**Scope.** A label with another vertical label on its row, closer than its text and stub are long, stays quiet: written across they would run into each other, as in a column of labels on the top or bottom pins of an IC. A label in the middle of a vertical wire would need a T and is left alone. A label not on a wire is `DRAW-28`'s.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-11"]`, or for one run with `--set DRAW-11.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.label.stub_extra` | 1.27 mm | wire a label's stub has beyond its text |
| `drawing.clearance.part` | 1.27 mm | margin around a symbol's body and its pins |
| `drawing.clearance.power` | 1.27 mm | margin around a power or ground symbol and its name |
| `drawing.clearance.text` | 0.635 mm | margin around a field, a label, a pin name or number, a note box |
| `drawing.font` | unset | font family a text that names none is measured in, as KiCad draws it (`KiCad Font`: the stroke font); unset: KiCad's own default font (eeschema `appearance.default_font`) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-11` reports on it.

### `draw-11_vertical_label`

<div class="berc-sheet" markdown>
![The test schematic draw-11_vertical_label](../../assets/schematics/draw-11_vertical_label.svg#only-light){ width="1649" }
![The test schematic draw-11_vertical_label](../../assets/schematics/draw-11_vertical_label-dark.svg#only-dark){ width="1649" }
</div>

```text
  suggestion DRAW-11 #pf7   label NET_A at x 45.72 y 63.5 is written up, where it fits written right along a stub of 7.62 mm from x 45.72 y 63.5
                            sheet /, item label NET_A
                            fix: write the label horizontally there, on the stub
  suggestion DRAW-11 #5ev   label NET_B at x 60.96 y 101.6 is written up, where it fits written right from x 60.96 y 101.6
                            sheet /, item label NET_B
                            fix: write the label horizontally there
  suggestion DRAW-11 #zgb   label PORT at x 195.58 y 99.06 is written up, where it fits written right along a stub of 6.35 mm from x 195.58 y 99.06
                            sheet /, item label PORT
                            fix: write the label horizontally there, on the stub
```

DRAW-11 also fires on the test schematics of other checks: `draw-36_unrealisable`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`.

<!-- berc:generated-end -->
