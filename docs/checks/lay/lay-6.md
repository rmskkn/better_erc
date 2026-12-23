# `LAY-6` Polarized part without a pin-1 mark on the silk

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** marks clipped by vias or outside the board edge.

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** Fitted diodes, polarized capacitors, transistors, ICs and connectors on the board: the silk of their footprints, the bodies and pads of the parts around them, and what the board itself draws beside their pads.

**What it catches.** A polarized part or an IC whose footprint has a pin-1 or polarity mark that cannot be seen on the assembled board: every place of it lies under the body of another part or over another part's pad, where the fab clips the silk.

**Why it matters.** The mark is what assembly operators and inspection compare the part against. Without it, a rotated IC or reversed diode is only found at power-up, sometimes with damage. A footprint without a mark that shows beside its own body is `LIB-9`'s finding, once for the footprint; this check looks at the finished board, where a good mark can still vanish under a neighbour or get clipped away.

**Example.** The cathode bar of a small diode lies under the edge of a connector placed later in the layout: the board file shows the bar, the assembled board does not.

**How to check.** A part needs a mark when it also fits its pads turned by 90, 180 or 270 degrees and a pad would get another net. Its mark is what of the footprint's silk differs from the same silk turned: a dot, a bar, a longer line, a short text such as `1` or `+`. The mark is hidden when each place of it is under the part's own body, inside the fab outline of another fitted part on that side, or over another footprint's open pad. A body over the middle of the part, such as a light pipe over an LED, is mounted on top of it and does not count. Silk the board itself draws beside the pads counts as a mark. TVS diodes that may be bidirectional are left out.

**Fix.** Move the parts apart, or draw the mark where it stays visible: outside the body, one style per board, with a `1` next to it on dense boards.

**References.** KLC F5.1 (polarity marking / pin-1 designator; "the marking must be visible after board assembly").

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-6` reports on it.

### `lay-6_hidden_marks`

<div class="berc-sheet" markdown>
![The test schematic lay-6_hidden_marks](../../assets/schematics/lay-6_hidden_marks.svg#only-light){ width="1483" }
![The test schematic lay-6_hidden_marks](../../assets/schematics/lay-6_hidden_marks-dark.svg#only-dark){ width="1483" }
</div>

```text
  warning    LAY-6 #hx2     the polarity mark of D1 cannot be seen on the assembled board: it is under J1
                            part D1
                            related: part J1
                            mark = under J1 (pcb lay-6_hidden_marks.kicad_pcb)
                            fix: move the parts apart, or draw the mark where it stays visible
                            input in1:a4aa08e04e4dd527
  warning    LAY-6 #7ja     the pin-1 mark of U1 cannot be seen on the assembled board: it is over a pad of R1
                            part U1
                            related: part R1
                            mark = over a pad of R1 (pcb lay-6_hidden_marks.kicad_pcb)
                            fix: move the parts apart, or draw the mark where it stays visible
                            input in1:117dfb448d8c8c53
```

<!-- berc:generated-end -->
