# `DRAW-28` Label not lying on its wire: text hanging off the stub's end, or justified against its side

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-21, NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** A horizontal label whose text does not lie along the wire it is anchored on: the text runs off the end of the stub into free space, or past the far end of a stub too short for it into the pin.

**Why it matters.** Text over its wire says which wire it names; text in the air next to a wire end can be read as naming the wire below, and a label on the left of a block that runs away from it breaks the column of label ends. The house style: left side left-justified, right side right-justified.

**Example.** `SEL` anchored at the left end of the stub to `SEL1` with `justify right`: the text sits left of the wire end, over nothing.

**How to check.** For each local, global or hierarchical label at 0° or 180°: the direction its text runs comes from the justification (KiCad 10 ignores the angle for this: `justify left` runs right, `justify right` runs left), the direction of its stub from the wire attached at the anchor. They must agree, and the stub must be at least as long as the text box plus one grid step. A label on a pin or a joint without a stub of its own is reported here too.

**Fix.** Set the justification in the label's properties; lengthen the stub.

**Scope.** Local labels only: a global or hierarchical label's flag always starts at the wire end. The stub must be as long as the text plus `drawing.label.stub_extra`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-28"]`, or for one run with `--set DRAW-28.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.label.stub_extra` | 1.27 mm | wire a label's stub has beyond its text |
| `drawing.font` | unset | font family a text that names none is measured in, as KiCad draws it (`KiCad Font`: the stroke font); unset: KiCad's own default font (eeschema `appearance.default_font`) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-28` reports on it.

### `draw-28_label_off_wire`

<div class="berc-sheet" markdown>
![The test schematic draw-28_label_off_wire](../../assets/schematics/draw-28_label_off_wire.svg#only-light){ width="639" }
![The test schematic draw-28_label_off_wire](../../assets/schematics/draw-28_label_off_wire-dark.svg#only-dark){ width="639" }
</div>

```text
  suggestion DRAW-28 #zdd   label LONGNAME at x 96.52 y 45.72: stub 5.08 mm under text 9.98 mm
                            sheet /, item label LONGNAME
                            fix: justify the label so its text lies along the wire, on a stub longer than the text
  suggestion DRAW-28 #4gf   label OFF at x 68.58 y 45.72: text runs left off its wire
                            sheet /, item label OFF
                            fix: justify the label so its text lies along the wire, on a stub longer than the text
  suggestion DRAW-28 #42k   label ONPIN at x 76.2 y 55.88: text runs right off its wire
                            sheet /, item label ONPIN
                            fix: justify the label so its text lies along the wire, on a stub longer than the text
```

DRAW-28 also fires on the test schematics of other checks: `draw-10_bent_wire`, `draw-36_loop_and_stub_labels`, `draw-37_note_without_leader`, `draw-38_leader_crossings`, `draw-3_off_grid`, `draw-40_part_placement`, `draw-40_wire_through_label`, `draw-41_pin_lead`, `draw-42_touching_colours`, `draw-4_t_without_junction`, `draw-52_label_islands`, `draw-53_label_share`, `draw-54_scattered_parts`, `draw-56_whole_part`, `draw-56_wire_would_do`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`.

<!-- berc:generated-end -->
