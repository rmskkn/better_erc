# `WIRE-15` Four-way junction or a label over several wires

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing: wires, visible pins, junctions and label anchors.

**What it catches.** A point where four wires join (a pin drawn into the point counts as one), and a label whose anchor sits where wires cross or branch with no junction, so it is not clear which it names.

**Why it matters.** On paper and in PDF prints, a four-way junction with a small dot is easy to misread as two crossing wires (and a crossing as a junction, when the dot is lost in printing). Reviewers then argue about a net the netlist is already sure about. Offsetting the joins into two T-junctions makes the drawing say one thing.

**Example.** The ground net of an op-amp stage drawn as a cross with a 0.5 mm dot: in a printed review the dot disappears and the reviewer marks "feedback not grounded".

**How to check.** Count the directions in which wires and pins leave each junction and each wire end; four is a finding. At a label's anchor without a junction, three or more directions are a finding: KiCad 9 and later joins every wire through the anchor, KiCad 8 only one of them. A label on a T-junction with its dot, or on a bend, names one net and is not reported.

**Fix.** Split into two T-junctions; move the label onto a single segment.

**References.** KiCad "Four connection points are joined together" (`four_way_junction`, off by default), "Label connects more than one wire" (`label_multiple_wires`), section "Wire junctions".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-15` reports on it.

### `wire-15_ambiguous_joins`

<div class="berc-sheet" markdown>
![The test schematic wire-15_ambiguous_joins](../../assets/schematics/wire-15_ambiguous_joins.svg#only-light){ width="1146" }
![The test schematic wire-15_ambiguous_joins](../../assets/schematics/wire-15_ambiguous_joins-dark.svg#only-dark){ width="1146" }
</div>

```text
  suggestion WIRE-15 #nvx   label OVER at x 50.8 y 114.3 sits where several wires meet with no junction: whether it joins them, or names only one, is not visible
                            sheet /, item label OVER
                            fix: move the label onto one wire, and add a junction where the wires are meant to join
  suggestion WIRE-15 #er5   wire of CROSS joins from four sides at x 50.8 y 50.8: on a print that loses the dot this reads as two wires crossing
                            sheet /, item wire of CROSS
                            fix: move one of the wires a grid step along, so the join becomes two T-junctions
  suggestion WIRE-15 #ma1   wire of PINNED joins from four sides at x 101.6 y 43.18: on a print that loses the dot this reads as two wires crossing
                            sheet /, item wire of PINNED
                            fix: move one of the wires a grid step along, so the join becomes two T-junctions
```

WIRE-15 also fires on the test schematics of other checks: `draw-4_t_without_junction`.

<!-- berc:generated-end -->
