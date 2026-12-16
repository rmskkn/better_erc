# `DRAW-59` Bus broken out into net labels where wires would join the parts

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry), labels and buses.

**What it catches.** A bus that comes into a sheet and breaks out into net labels in a corner, each label picked up at one place elsewhere on the sheet. A typical case is a bus from a sheet pin, `CTL{SUPPLY_CTL}`, whose entries end in the labels `CTL.EN`, `CTL.VSET`, `CTL.ISET` and `CTL.MON_VBUS`, each of which reappears once beside the part it drives.

**Why it matters.** Every member is drawn twice and joined by name, so the reader searches the sheet for each label's twin. A bus earns its place where its members travel together to many places ([DRAW-39](draw-39.md)). Once inside the sheet, a member that goes to one place reads best as a wire from its bus entry to that pin.

**How to check.** A breakout is a bus entry whose wire side is a stub with a local label and nothing else: no pin, no sheet pin. The bus is the run of bus segments the entries sit on. Each member's name must reach exactly one other place on the sheet, a wire with a pin on it carrying a local label of that name. A breakout is reported when all its members do and it has at least `members_min` members (2).

A member that reaches no pin on the sheet, or more than one place, keeps the breakout as it is. Members that reach one part on opposite sides, such as an IC's left and right pins or a header's two rows, also keep their labels: one breakout cannot wire both sides.

**Fix.** Draw the bus to the parts and wire each member from its bus entry to the pin it reaches, with the label on that wire. Keep the bus between sheets.

**References.** Catalogue `DRAW-39`, `DRAW-56`; [buses for groups of signals that go to many places](../../drawing-guide.md#buses-for-groups-of-signals-that-go-to-many-places).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-59"]`, or for one run with `--set DRAW-59.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-59.members_min` | 2 | fewest labels a breakout must have to be reported |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-59` reports on it.

### `draw-59_bus_breakout_labels`

<div class="berc-sheet" markdown>
![The test schematic draw-59_bus_breakout_labels](../../assets/schematics/draw-59_bus_breakout_labels.svg#only-light){ width="2739" }
![The test schematic draw-59_bus_breakout_labels](../../assets/schematics/draw-59_bus_breakout_labels-dark.svg#only-dark){ width="2739" }
</div>

```text
  suggestion DRAW-59 #a64   bus C[0..2] breaks out into 3 labels, each picked up at one place on the sheet: C0 at R1.1, C1 at R2.1, C2 at R3.1
                            sheet /, item bus C[0..2]
                            related: pin R1.1, pin R2.1, pin R3.1
                            fix: wire each member from its bus entry to the pin it reaches, with the breakout beside the parts; keep the bus between sheets
```

<!-- berc:generated-end -->
