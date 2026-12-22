# `WIRE-3` Label not attached to a wire or pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** schematic drawing, drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing: the anchor of every label, and what else touches it.

**What it catches.** A local, global, hierarchical or directive label whose connection point touches no wire, bus, pin or other item: placed beside the wire, or half a grid step off after a move.

**Why it matters.** A label that touches nothing names nothing. The wire it was meant for gets an auto name, the other labels of the same name form a net without it, and the drawing still reads as connected. The netlist loses the label entirely, which is why this needs the schematic.

**Example.** `CAN_STB` dragged together with a block and left 1.27 mm (half a grid) off its wire: the transceiver's STB pin floats on an auto-named net, a TCAN1042 stays in standby (its STB has an internal pull-up), CAN is silent.

**How to check.** For every label, look for a wire or bus through its anchor, or a pin or other item at it, on the same sheet; KiCad reports the same as a dangling label. A sheet file used several times is reported once. Power symbols are not labels and are left out; a sheet pin with nothing attached is `WIRE-4`; a label on a wire that reaches a single pin is `WIRE-1`.

**Fix.** Snap the label onto the wire; keep the schematic grid at 1.27 mm (50 mil) so it cannot sit between points.

**References.** KiCad "Label not connected" (`label_dangling`), "Symbol pin or wire end off connection grid" (`endpoint_off_grid`); Altium ERC "Floating net labels".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-3` reports on it.

### `wire-3_dangling_labels`

<div class="berc-sheet" markdown>
![The test schematic wire-3_dangling_labels](../../assets/schematics/wire-3_dangling_labels.svg#only-light){ width="878" }
![The test schematic wire-3_dangling_labels](../../assets/schematics/wire-3_dangling_labels-dark.svg#only-dark){ width="878" }
</div>

```text
  warning    WIRE-3 #q12    local label `CAN_STB` touches no wire and no pin: it has no effect on the nets
                            sheet /, item label CAN_STB
                            fix: move the label's anchor onto the wire or pin it belongs to, or delete it
  warning    WIRE-3 #2s1    global label `GLOB` touches no wire and no pin: it has no effect on the nets
                            sheet /, item label GLOB
                            fix: move the label's anchor onto the wire or pin it belongs to, or delete it
  warning    WIRE-3 #8va    hierarchical label `PORT` touches no wire and no pin: it has no effect on the nets
                            sheet /, item label PORT
                            fix: move the label's anchor onto the wire or pin it belongs to, or delete it
  warning    WIRE-3 #an4    local label `TWICE` touches no wire and no pin: it has no effect on the nets
                            sheet /, item label TWICE
                            fix: move the label's anchor onto the wire or pin it belongs to, or delete it
  warning    WIRE-3 #ncz    local label `TWICE` touches no wire and no pin: it has no effect on the nets
                            sheet /, item label TWICE
                            fix: move the label's anchor onto the wire or pin it belongs to, or delete it
```

WIRE-3 also fires on the test schematics of other checks: `draw-40_wire_through_label`.

<!-- berc:generated-end -->
