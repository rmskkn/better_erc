# `LIB-8` Pads too small or too large for the terminals

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Pad geometry from the footprint, terminal dimensions from the package drawing.

**What it catches.** A footprint whose pads do not fit the terminals of the part: too short to form a heel and toe fillet, too narrow for the terminal, too long or too wide so neighbours bridge, or so asymmetric that surface tension pulls the part up on one end.

**Why it matters.** The footprint is drawn once and reused for years; a marginal pattern costs yield on every batch. Too small: poor wetting, cracked joints after thermal cycling, failed visual inspection. Too large on small passives: tombstoning, because one end wets before the other. Too large between fine-pitch pins: bridges. It is found at assembly, and often only as "a few percent of boards have a bad joint".

**Example.** A diode footprint has pads too small for the diode's terminals, or the long thin pins of a connector need longer pads than the footprint gives. The opposite case: a 0402 resistor on a pattern made for 0402 capacitors (taller terminals) with pads 0.2 mm longer than needed tombstones in reflow.

**How to check.** Read the pads from the footprint (the `.kicad_pcb` reader of `TOOL-3` already parses footprints) and compare them with the land pattern computed from the package's terminal dimensions and tolerances per IPC-7351B, or with the vendor's recommended land pattern stored in the part database. Report pads outside a tolerance band.

**Fix.** Use the vendor's recommended land pattern, or one generated per IPC-7351B from the package drawing (KiCad's footprint generators do this); check with the assembler for their stencil and process.

**References.** IPC-7351B; SLUA271 §3.2 (land pad design), §3.3 (lead finger pad PCB design); KLC F4.1, F6.3 (pad requirements for SMD footprints).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
