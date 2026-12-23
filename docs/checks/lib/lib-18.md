# `LIB-18` Footprint mirrored from a bottom view

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on TOOL-3 |

**Missing:** connectors, in-line packages (TO-92, TO-220), 3-pad DFN, names that state no family.

**Data it needs:** graph, layout.

<!-- berc:facts-end -->

**Looks at.** The pad numbers and pad positions of each placed footprint in the board file, and the package that the footprint's name states.

**What it catches.** A footprint whose pads are the mirror image of the package, because its author read a bottom-view drawing as a top view.

**Why it matters.** The schematic, the netlist, and the layout all agree, so nothing else shows the error. The part does not fit the way it is drawn, or it fits rotated and connects its pins to the wrong nets. For a regulator that means input and output swapped. It is found at assembly or at first power, and the fix is a new board.

**Example.** A SOT-23 transistor is drawn from a pinout seen from below. Pads 1 and 2 change places, so base and emitter are swapped on the board.

**How to check.** The leads of the common packages are numbered counter-clockwise when seen from the top. better_erc (`erc_checks/src/lib/lib_18.rs`) follows pads 1, 2, 3, and so on around the footprint, as the library draws it, and reports one that goes around clockwise. This covers QFN, DFN, SON, LFCSP, MLF, QFP, SOIC, SOP, SSO, SOJ, DIP, and LCC packages, and SOT-23, SC-59, SC-70, SC-74, SOT-323, and SOT-416 to SOT-963 packages with three to six leads. A footprint whose name says `Reverse` or `Clockwise` states the other order and is left out. A DFN with three pads is left out, because makers number those in different ways.

Ball and land grids (names with `BGA`, `CSP`, `WLP` or `LGA`) have letters for rows and numbers for columns. With row A at the top, the numbers go from left to right. A grid where every ball has them the other way around is reported.

There is one finding per library footprint. A footprint whose pads follow neither direction, or whose name states no such package, is not judged. Check these by hand against the view that the datasheet drawing states: connectors, where the mating face mirrors the solder side, and transistors in packages such as TO-92 or TO-220. Test case `lib-18_mirrored_footprint`.

**Fix.** Redraw the footprint from the top-view land pattern; most datasheets give a "recommended land pattern, top view". Print the layout 1:1 and place the real part on it before ordering.

**References.** KLC F4.1 (datasheet recommendations take priority), F4.2 (pin 1 at the top left); IPC-7351B.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-18` reports on it.

### `lib-18_mirrored_footprint`

<div class="berc-sheet" markdown>
![The test schematic lib-18_mirrored_footprint](../../assets/schematics/lib-18_mirrored_footprint.svg#only-light){ width="1361" }
![The test schematic lib-18_mirrored_footprint](../../assets/schematics/lib-18_mirrored_footprint-dark.svg#only-dark){ width="1361" }
</div>

```text
  error      LIB-18 #4e5    Fixture:SOT-23_FromBelow (Q1) is the mirror image of its package: pads 1 to 3 go clockwise seen from the top, and the leads of this package counter-clockwise
                            part Q1
                            pad order = mirrored (pcb lib-18_mirrored_footprint.kicad_pcb)
                            fix: draw the pads from the top view of the package, or mirror the bottom view first; then update the board from the library and route the part again
                            input in1:fd9088b87567d82a
  error      LIB-18 #tv3    Fixture:SOIC-8_3.9x4.9mm_FromBelow (U1) is the mirror image of its package: pads 1 to 8 go clockwise seen from the top, and the leads of this package counter-clockwise
                            part U1
                            pad order = mirrored (pcb lib-18_mirrored_footprint.kicad_pcb)
                            fix: draw the pads from the top view of the package, or mirror the bottom view first; then update the board from the library and route the part again
                            input in1:eeb09fe2b5d4907e
  error      LIB-18 #kvp    Fixture:WLCSP-4_0.8x0.8mm_Layout2x2_P0.4mm_FromBelow (U3) is the mirror image of its package: with row A at the top, the column numbers go from right to left seen from the top, and those of this package from left to right
                            part U3
                            pad order = mirrored (pcb lib-18_mirrored_footprint.kicad_pcb)
                            fix: draw the pads from the top view of the package, or mirror the bottom view first; then update the board from the library and route the part again
                            input in1:7e1a026def768828
  error      LIB-18 #ph5    Fixture:LFCSP-8_3x3mm_FromBelow (U5) is the mirror image of its package: pads 1 to 8 go clockwise seen from the top, and the leads of this package counter-clockwise
                            part U5
                            pad order = mirrored (pcb lib-18_mirrored_footprint.kicad_pcb)
                            fix: draw the pads from the top view of the package, or mirror the bottom view first; then update the board from the library and route the part again
                            input in1:a7c6dbe38f962771
```

<!-- berc:generated-end -->
