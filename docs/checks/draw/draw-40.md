# `DRAW-40` Power or tie wiring much longer than it needs, with a cheaper drawing at hand

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

Rule: [routing is a weighed compromise](../../drawing-guide.md#routing-is-a-weighed-compromise).

**What it catches.** A tie (the wires of one power net, or of a few pins tied together, between its pins and its power symbols) or a signal wire from a pin to the rest of its net whose drawn length is more than `drawing.route.detour_max` times its Manhattan length (the half-perimeter of the box around its pins and symbols), where a cheaper drawing exists by the routing cost.

**How to check.** Score the drawn tie with the `drawing.route.*` weights (length in grid steps, bends, crossings with other nets, crossings within one grid step of a pin end or junction, extra symbols, detour ratio). Score the candidates: each pin group dropped straight along its pin axis to a symbol of its own, and the pin groups joined by the shortest L-shaped path to the existing symbol, counting the crossings each would make with the wires already drawn. Power and ground ties weigh their bends and detours `drawing.route.k_power` / `k_ground` times; ties are read where a power symbol ends them, or among pins of one part tied without a label; `PWR_FLAG` stubs are not part of the tie. Candidates are drawn the way the guide asks: each starts with the pin lead (`drawing.pin_lead`, its bend counted) and enters the symbol along its axis with a lead; a straight drop ends level with the tie's own symbol, so it stays on the section's power or ground row; a candidate touching another net's wire is dropped, and so is a straight drop whose symbols, text included, come within `drawing.clearance.power` of anything drawn or of each other. The drawn tie and every candidate count their bends the same way: a corner where exactly two wires meet is a bend, and a point where three meet is a junction. Report the drawn tie and the cheapest candidate in words: the drawn tie's bends and wire length, then what to move where and the bends and length that gives ("wire of GND at x 86.36 y 72.39 has 1 bend and 31.75 mm of wire; moving GND to x 88.9 y 92.71, straight below U1.5,6,7, takes 1 bend and 27.94 mm"). A suggestion only: the candidates ignore parts that would have to move.

A power or ground symbol that shares a row or a column with another power symbol near it is lined up, as `DRAW-36` compares them: within `drawing.align.window`, or tied to the same side of a part, and never farther apart than `drawing.align.reach`. Wire that only brings a symbol onto that line is no detour, so a lined-up symbol stays where it is and only the wires to it are drawn again. For example, an IC's GND pins run down to a GND symbol on the row of a capacitor's GND: no straight drop moves that symbol.

A signal tie, one with no power or ground symbol, is read branch by branch. A branch is the wire from a part's pin up to the first point where anything else joins it: a junction, another pin, a sheet pin, a fork, or another wire's end, at a wire's end or inside it. A branch with a bend is scored the same way, with signal weights (`drawing.route.k_signal`), against the cheapest wire the router finds from that pin to the rest of the tie: any of its other wires or pins, keeping `drawing.clearance.*` from everything else and crossing other nets at their cost. It is a finding when that wire saves `drawing.route.min_saving`, the branch is more than `drawing.route.detour_max` times its length, and the wire takes fewer bends or fewer crossings than the branch and no more of either: a shorter wire alone is no fault. A routed wire keeps one grid step (`drawing.route.step`) from a part's body, or `drawing.clearance.part` where that is wider, and reaches the tip of a pin on its own net; in `DRAW-56` alike. For example, a resistor's pin runs out and round to the signal wire beside it, 20.32 mm and 1 bend, where a straight 5.08 mm wire reaches it. A wire that runs out to a straight trunk and would only hug the part at less than a step stays quiet.

A part with at most `nets_max` nets, each its own and wired at its pin, is weighed as a whole. Its wires to the pins and ports near it (a part whose body stands within 25.4 mm of its own, at most 76.2 mm along the wires, a net reaching at most four pieces) are drawn again by the router: with the part where it stands, and at each place up to 16 grid steps each way, turned a quarter at a time and mirrored, nearest estimate first, keeping the clearance margins. What stays (the far end of a net, a wire past what is near) is joined as drawn, a route starting on the wires drawn so far or a piece already joined. It is a finding when the best place saves `place_saving` on the route cost of all the part's wires as drawn and takes fewer bends or crossings and no more of either; a move must also cost less than drawing the wires again where the part stands. Parts on one net weigh the same wires, so the one that saves most speaks for them, and a redraw in place on a tie already reported is left out. For example, the wires of a resistor to three pins of an IC take 4 bends, 1 crossing and 104.14 mm; with the resistor moved they take 3 bends, 1 crossing and 80.01 mm. A shunt resistor on the main line stays quiet when no place for it takes fewer bends or crossings than it has.

A part with more pins, up to `pins_max`, is weighed the same way when what hangs on its other pins can move with it: the power symbols, labels and their stubs on a pin wired to no other part and no sheet pin, within 25.4 mm of its body. Only its nets wired to parts that stay are weighed, at most `nets_max` of them, and only its own branch of each: the wires between the other pins and ports stay. What moves with it needs free room and joins or crosses no wire that stays, and its power symbols keep pointing the way they are drawn, so such a part only shifts or mirrors left to right. A larger part, a big IC, never moves. For example, a current-sense amplifier reads the voltage across a shunt resistor: one input wire goes down, back left past the other, down and right, 4 bends and 1 crossing in all. Mirrored left to right and moved left of the taps with its supply, ground and output label, each input runs down and across: 2 bends, no crossing.

A power or ground stub, one pin wired to one symbol, may bend once right where the wire into its symbol starts. That bend often lifts the symbol clear of a pin name or a field, so it is not counted. For example, a wire that leaves an IC pin to the right and turns up into the `+3V3` symbol has no counted bend and is no finding. A shared rail wire (several parts joined on one power wire with one symbol, as on a clamp or LDO rail) is weighed against a straight drop per part like any other tie: both drawings are fine, the cheaper wins.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-40"]`, or for one run with `--set DRAW-40.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.route.w_len` | 1 | cost per step of wire |
| `drawing.route.w_bend` | 2 | cost per bend |
| `drawing.route.w_cross` | 4 | cost per crossing with another net |
| `drawing.route.w_cross_near` | 8 | cost of a crossing within one step of a pin end or a junction |
| `drawing.route.w_symbol` | 6 | cost per power or ground symbol beyond the first of that rail |
| `drawing.route.w_detour` | 4 | cost per unit of drawn length over Manhattan length, less one |
| `drawing.route.detour_max` | 1.5 | drawn length over Manhattan length above which a cheaper drawing is looked for |
| `drawing.route.k_power` | 2 | bends and detours of a power tie count this many times, and a bent one is looked at whatever its detour |
| `drawing.route.k_ground` | 2 | bends and detours of a ground tie count this many times, and a bent one is looked at whatever its detour |
| `drawing.route.k_signal` | 1 | bends and detours of a signal tie count this many times |
| `drawing.route.min_saving` | 2 | cost a redraw must save to be worth a finding |
| `drawing.route.step` | 2.54 mm | the grid step wire is counted in |
| `drawing.clearance.part` | 1.27 mm | margin around a symbol's body and its pins |
| `drawing.clearance.power` | 1.27 mm | margin around a power or ground symbol and its name |
| `drawing.clearance.text` | 0.635 mm | margin around a field, a label, a pin name or number, a note box |
| `drawing.align.window` | 20.32 mm | neighbourhood within which items must align exactly |
| `drawing.align.snap` | 5.08 mm | offsets below this (and above zero) are near misses |
| `drawing.align.reach` | 0.5 | farthest apart two items may be and still be compared, as a share of the page's longer side |
| `DRAW-40.nets_max` | 3 | most nets wired to parts that stay a part may have to be weighed put elsewhere with its wires drawn again |
| `DRAW-40.pins_max` | 8 | most pins a part with more than nets_max may have to be weighed put elsewhere, carrying the power symbols and labels that hang on its other pins |
| `DRAW-40.place_saving` | 8 | cost a part put elsewhere must save on its wires as drawn to be worth a finding |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-40` reports on it.

### `draw-40_carried_cluster`

<div class="berc-sheet" markdown>
![The test schematic draw-40_carried_cluster](../../assets/schematics/draw-40_carried_cluster.svg#only-light){ width="2079" }
![The test schematic draw-40_carried_cluster](../../assets/schematics/draw-40_carried_cluster-dark.svg#only-dark){ width="2079" }
</div>

```text
  suggestion DRAW-40 #5gd   U603 at x 78.74 y 76.2 has 4 bends, 1 crossing and 73.66 mm of wire on its nets; mirrored left to right, moved with what hangs on its other pins to x 58.42 y 64.77, it takes 3 bends, no crossing and 45.72 mm
                            sheet /, item U603 body
                            fix: put U603 there and draw its wires again; that saves 21 on the route cost
```

### `draw-40_drops_crowd_each_other`

<div class="berc-sheet" markdown>
![The test schematic draw-40_drops_crowd_each_other](../../assets/schematics/draw-40_drops_crowd_each_other.svg#only-light){ width="605" }
![The test schematic draw-40_drops_crowd_each_other](../../assets/schematics/draw-40_drops_crowd_each_other-dark.svg#only-dark){ width="605" }
</div>

```text
  suggestion DRAW-40 #vyz   shared rail wire of +3V3_LDO at x 88.9 y 45.72 has 2 bends and 30.48 mm of wire; a +3V3_LDO of its own straight above each of R3.1 and R4.1 (at x 88.9 y 38.1, x 104.14 y 38.1), takes 0 bends and 15.24 mm
                            sheet /, item wire of +3V3_LDO (R3.1, R4.1)
                            fix: redraw the tie the cheaper way
```

### `draw-40_part_placement`

<div class="berc-sheet" markdown>
![The test schematic draw-40_part_placement](../../assets/schematics/draw-40_part_placement.svg#only-light){ width="1006" }
![The test schematic draw-40_part_placement](../../assets/schematics/draw-40_part_placement-dark.svg#only-dark){ width="1006" }
</div>

```text
  suggestion DRAW-40 #n5n   R5 at x 66.04 y 81.28 has 5 bends, no crossing and 38.1 mm of wire on its nets; turned 270° clockwise, moved to x 77.47 y 76.2, it takes 1 bend, no crossing and 12.7 mm
                            sheet /, item R5 body
                            fix: put R5 there and draw its wires again; that saves 18 on the route cost
```

### `draw-40_power_sideways`

<div class="berc-sheet" markdown>
![The test schematic draw-40_power_sideways](../../assets/schematics/draw-40_power_sideways.svg#only-light){ width="974" }
![The test schematic draw-40_power_sideways](../../assets/schematics/draw-40_power_sideways-dark.svg#only-dark){ width="974" }
</div>

```text
  suggestion DRAW-40 #ymm   wire of +5V at x 50.8 y 45.72 has 2 bends and 22.86 mm of wire; moving +5V to x 50.8 y 38.1, straight above R1.1, takes 0 bends and 7.62 mm
                            sheet /, item wire of +5V (R1.1)
                            fix: redraw the tie the cheaper way
```

### `draw-40_sideways_symbol`

<div class="berc-sheet" markdown>
![The test schematic draw-40_sideways_symbol](../../assets/schematics/draw-40_sideways_symbol.svg#only-light){ width="311" }
![The test schematic draw-40_sideways_symbol](../../assets/schematics/draw-40_sideways_symbol-dark.svg#only-dark){ width="311" }
</div>

```text
  suggestion DRAW-40 #a65   wire of GND at x 86.36 y 72.39 has 2 bends and 36.83 mm of wire; moving GND to x 88.9 y 92.71, straight below U1.5,6,7, takes 1 bend and 27.94 mm
                            sheet /, item wire of GND (U1.5,6,7)
                            fix: redraw the tie the cheaper way
```

### `draw-40_signal_branch`

<div class="berc-sheet" markdown>
![The test schematic draw-40_signal_branch](../../assets/schematics/draw-40_signal_branch.svg#only-light){ width="1211" }
![The test schematic draw-40_signal_branch](../../assets/schematics/draw-40_signal_branch-dark.svg#only-dark){ width="1211" }
</div>

```text
  suggestion DRAW-40 #bwz   wire of R1.1 from R2.1 at x 76.2 y 91.44 has 2 bends, no crossing and 25.4 mm of wire; a wire along x 76.2 y 91.44, x 76.2 y 76.2 takes 0 bends, no crossing and 15.24 mm
                            sheet /, item wire of R1.1 (R2.1)
                            fix: redraw the tie the cheaper way
```

### `draw-40_stub_column`

<div class="berc-sheet" markdown>
![The test schematic draw-40_stub_column](../../assets/schematics/draw-40_stub_column.svg#only-light){ width="271" }
![The test schematic draw-40_stub_column](../../assets/schematics/draw-40_stub_column-dark.svg#only-dark){ width="271" }
</div>

```text
  suggestion DRAW-40 #0z9   wire of GND at x 86.36 y 72.39 has 1 bend and 31.75 mm of wire; moving GND to x 88.9 y 92.71, straight below U1.5,6,7, takes 1 bend and 27.94 mm
                            sheet /, item wire of GND (U1.5,6,7)
                            fix: redraw the tie the cheaper way
```

### `draw-40_tie_detour`

<div class="berc-sheet" markdown>
![The test schematic draw-40_tie_detour](../../assets/schematics/draw-40_tie_detour.svg#only-light){ width="361" }
![The test schematic draw-40_tie_detour](../../assets/schematics/draw-40_tie_detour-dark.svg#only-dark){ width="361" }
</div>

```text
  suggestion DRAW-40 #7x5   wire of GND at x 86.36 y 72.39 has 3 bends and 80.01 mm of wire; moving GND to x 88.9 y 80.01, straight below U1.5,6,7, takes 1 bend and 15.24 mm
                            sheet /, item wire of GND (U1.5,6,7)
                            fix: redraw the tie the cheaper way
```

DRAW-40 also fires on the test schematics of other checks: `draw-14_two_connectors`, `draw-22_hidden_reference`, `draw-23_dnp_text`, `draw-24_small_text`, `draw-30_symbols_per_pin_group`, `draw-41_pin_lead`, `draw-8_vertical_fields`.

<!-- berc:generated-end -->
