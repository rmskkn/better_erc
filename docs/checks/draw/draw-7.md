# `DRAW-7` Wire running through a symbol body, a field or a label

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

A wire over a body looks like a pin connection; over text it makes both unreadable.

**Scope.** A wire through a symbol body, a power symbol or a pin of another net; a wire over text (fields, labels, notes) is `DRAW-9`. A wire on a part's own pin may cross that part's body, except for a symbol with one shown pin (a test point pad, a mounting hole): its wire ends at the pin's tip, and one running through its circle is a finding.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-7` reports on it.

### `draw-7_wire_through_body`

<div class="berc-sheet" markdown>
![The test schematic draw-7_wire_through_body](../../assets/schematics/draw-7_wire_through_body.svg#only-light){ width="456" }
![The test schematic draw-7_wire_through_body](../../assets/schematics/draw-7_wire_through_body-dark.svg#only-dark){ width="456" }
</div>

```text
  suggestion DRAW-7 #gkg    R1 body at x 60.96 y 50.8 runs through wire of THROUGH at x 60.96 y 50.8
                            sheet /, item R1 body, item wire of THROUGH
                            fix: route the wire around it
```

DRAW-7 also fires on the test schematics of other checks: `draw-11_vertical_label`, `draw-41_test_points`.

<!-- berc:generated-end -->
