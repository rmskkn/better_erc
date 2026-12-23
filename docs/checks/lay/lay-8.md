# `LAY-8` No fiducials on a machine-assembled board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3, CFG-2 |

**Data it needs:** graph, part classes, layout, project file: LAY-8.assembly.

<!-- berc:facts-end -->

**Looks at.** Fiducial footprints, the SMD parts on each side and their pad pitch, the assembly mode from the project (`assembly` of `LAY-8`).

**What it catches.** A board for machine assembly with fewer than three global fiducials on a side that carries SMD parts, or without a local fiducial near a fine-pitch part (0.5 mm pitch and smaller, BGAs).

**Why it matters.** The pick-and-place machine locates the board by its fiducials, correcting for offset, rotation and stretch of the panel. Without them it relies on the board edges or holes and places with less accuracy; fine-pitch parts end up bridged or off pad. Many assemblers add fiducials on the panel rails, but local fiducials near a fine-pitch part can only be on the board.

**Example.** A 0.4 mm pitch QFN-56 MCU on a board with no fiducials, panelised by the fab with rail fiducials only: the panel's stretch over 200 mm is enough to move the MCU's pads a fraction of the pitch.

**How to check.** Only for boards the project file marks as machine assembled: `assembly = "machine"` under `[checks."LAY-8"]`; without that setting the check does not run. A fiducial is known by its symbol, its footprint name or KiCad's fabrication property, which also tells a local one from a global one. Count the global ones on each side with fitted SMD parts. For each fine-pitch part, look for any fiducial on its side within `local_reach` of its pads; a missing one is a suggestion, one level below a missing global fiducial. Connectors are left out of the fine-pitch parts. Where the fiducials are spread on the board is not judged: they belong far apart, in a pattern that differs from its own rotation. The limits are chosen values: ask the assembler for theirs.

**Fix.** Three global fiducials in an asymmetric pattern, 1 mm copper with a mask opening around them, and local ones at fine-pitch parts. Where the assembler puts global fiducials on the panel rails, set `global = 0`.

**References.** Wikipedia, Fiducial marker "Printed circuit boards" ([en.wikipedia.org/wiki/Fiducial_marker](https://en.wikipedia.org/wiki/Fiducial_marker)); JLCPCB capabilities (1 mm fiducials on the 5 mm tooling edges for its own assembly).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-8"]`, or for one run with `--set LAY-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-8.assembly` | `hand` | how the board is assembled: hand, or machine (pick and place), which needs fiducials |
| `LAY-8.global` | 3 | global fiducials wanted on each side with SMD parts; 0 where the panel rails carry them |
| `LAY-8.fine_pitch` | 0.5 mm | pad pitch at and below which a part needs a local fiducial |
| `LAY-8.fine_pitch_pads` | 8 | SMD pads from which a part counts as a fine-pitch part (a 01005 resistor is none) |
| `LAY-8.local_reach` | 10 mm | how far a fiducial may be from the nearest pad of a fine-pitch part to serve it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-8` reports on it.

### `lay-8_fiducials`

<div class="berc-sheet" markdown>
![The test schematic lay-8_fiducials](../../assets/schematics/lay-8_fiducials.svg#only-light){ width="1526" }
![The test schematic lay-8_fiducials](../../assets/schematics/lay-8_fiducials-dark.svg#only-dark){ width="1526" }
</div>

```text
  warning    LAY-8 #40g     too few global fiducials for machine assembly: 2 on the top; 3 wanted on each side with SMD parts
                            board lay-8_fiducials
                            assembly = machine (project lay-8_fiducials.berc.toml checks.LAY-8.assembly)
                            fix: three global fiducials per side in an asymmetric pattern, 1 mm copper with a mask opening around them; with fiducials on the panel rails agreed with the assembler, set global = 0
  suggestion LAY-8 #brj     U1 has a pad pitch of 0.4 mm and no fiducial within 10 mm on its side
                            part U1
                            pitch = 0.4 mm (pcb lay-8_fiducials.kicad_pcb)
                            fix: two local fiducials at opposite corners of the part
```

<!-- berc:generated-end -->
