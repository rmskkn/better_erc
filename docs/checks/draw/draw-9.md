# `DRAW-9` Text overlapping other text, a symbol body or a wire (fields, labels, notes)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** A field, label, pin name or number, or note box whose box overlaps another text, a symbol body or a wire, with no margin: the hard overlap. Closeness within the clearance margins is `DRAW-34`. Bodies overlap only where what they draw does (two test points whose boxes cross but whose drawings stay apart do not); a text box around parts overlaps them only where its text or its border touches them (see **Boxes** at the top).

**Why it matters.** Overlapping text cannot be read in print or PDF; it is the most common reason a sheet looks messy.

**How to check.** The item boxes described at the top of this page, pairwise; exempt a label against the wire it lies on and a part's own pin names against its own body. Text extents in the font KiCad draws the text in (see **Text extents** at the top).

**Fix.** `berc place-fields PROJECT` moves the fields of each symbol in the way into a column beside its body, on the side where the column hits nothing (see the README, "Placing fields").

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-9` reports on it.

### `draw-9_text_overlap`

<div class="berc-sheet" markdown>
![The test schematic draw-9_text_overlap](../../assets/schematics/draw-9_text_overlap.svg#only-light){ width="208" }
![The test schematic draw-9_text_overlap](../../assets/schematics/draw-9_text_overlap-dark.svg#only-dark){ width="208" }
</div>

```text
  suggestion DRAW-9 #xvx    R1 Value at x 65.22 y 52.07 overlaps text "Over the value" at x 70.55 y 51.02
                            sheet /, item R1 Value, item text "Over the value"
                            fix: move one of them; a part's fields go beside its body, clear of wires
```

DRAW-9 also fires on the test schematics of other checks: `draw-10_bent_wire`, `draw-11_vertical_label`, `draw-14_connector_inside`, `draw-14_two_connectors`, `draw-40_part_placement`, `draw-40_signal_branch`, `draw-56_whole_part`, `draw-56_wire_would_do`.

<!-- berc:generated-end -->
