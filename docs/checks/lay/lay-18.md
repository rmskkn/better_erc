# `LAY-18` No keep-out under the antenna or around the crystal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** the antenna area of radio modules, tracks near the load capacitors, zone fill.

**Data it needs:** graph, part classes, rails, layout.

<!-- berc:facts-end -->

**Looks at.** Crystals and antennas on the board, and the tracks, pads, zones and rule areas under and beside them.

**What it catches.** Copper, tracks or parts under a PCB or chip antenna, and signals routed under or next to a crystal.

**Why it matters.** Copper near an antenna detunes it and takes most of the range. A crystal is a high-impedance, low-level oscillator: fast signals near it couple into the oscillation (jitter, frequency shift, or failure to start), and the crystal's own pins radiate if the loop is large.

**Example.** An ESP32 module with its PCB antenna over the base board's ground pour: range drops by a large factor. Espressif recommends placing the antenna outside the base board or cutting the board away under it, and a clearance of at least 15 mm in all directions inside the housing; for the crystal, a gap of at least 2.7 mm to the chip's clock pin and no signal traces under it.

**How to check.** For each crystal, take the outline around its pads and go through the copper layers from its own side: a track of another signal under the outline or within `crystal_clearance` of it is a finding, down to the first layer with a ground pour under the crystal. For each antenna, a zone with copper at its middle, or a track or pad of another net under it, on any layer, is a finding. Zones count by their fill, and one that was never filled by its outline, where no rule area keeps copper pour out. Patch antennas, which need a ground plane, and antennas soldered to a single pad are left out. The antenna area of a radio module is not known, so modules need a look by eye. The 0.25 mm of `crystal_clearance` is a chosen value.

**Fix.** Keep-out rule areas on all layers under the antenna; a ground guard ring around the crystal and its capacitors, nothing routed under them.

**References.** ESP32 HW guide "PCB Layout Design", sections "Crystal", "RF" and "General Principles of PCB Layout for Modules"; AN2867 §7.1 (PCB design guidelines: guard ring, dedicated ground under the oscillator, no signals near it).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-18"]`, or for one run with `--set LAY-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-18.crystal_clearance` | 0.25 mm | how close to a crystal, from the edge of its pads, another signal may run with no ground between them |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-18` reports on it.

### `lay-18_keepouts`

<div class="berc-sheet" markdown>
![The test schematic lay-18_keepouts](../../assets/schematics/lay-18_keepouts.svg#only-light){ width="1111" }
![The test schematic lay-18_keepouts](../../assets/schematics/lay-18_keepouts-dark.svg#only-dark){ width="1111" }
</div>

```text
  suggestion LAY-18 #c1m    copper under the antenna AE1: the zone of /GND on B.Cu
                            part AE1
                            related: net /GND
                            copper = the zone of /GND on B.Cu (pcb lay-18_keepouts.kicad_pcb)
                            fix: a rule area under the antenna, on every copper layer, that keeps out pours, tracks and pads, as large as the antenna's datasheet asks for
  suggestion LAY-18 #hfb    signals run under or beside the crystal Y1 with no ground between: /SIG on F.Cu
                            part Y1
                            related: net /SIG
                            signals = 1 (pcb lay-18_keepouts.kicad_pcb)
                            crystal_clearance = 0.25 mm (derived LAY-18 default)
                            fix: route the signals around the crystal and its load capacitors, with a ground pour under them on the next layer
  suggestion LAY-18 #s6r    signals run under or beside the crystal Y2 with no ground between: /SIG on B.Cu
                            part Y2
                            related: net /SIG
                            signals = 1 (pcb lay-18_keepouts.kicad_pcb)
                            crystal_clearance = 0.25 mm (derived LAY-18 default)
                            fix: route the signals around the crystal and its load capacitors, with a ground pour under them on the next layer
```

<!-- berc:generated-end -->
