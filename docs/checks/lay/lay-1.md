# `LAY-1` Schematic and layout match

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-2, TOOL-3 |

**Missing:** DNP and BOM flags; a part placed twice.

**Data it needs:** graph, layout.

<!-- berc:facts-end -->

**Looks at.** The schematic's parts, values and nets, and the board file's footprints, values and pad nets.

**What it catches.** Differences between the schematic and the board: a part on one side only, a pad on a different net than its pin, a net that has another name on the board, a value changed on one side only. A different footprint is `LIB-20`, and pins and pads whose numbers do not match are `LIB-16`.

**Why it matters.** Every other check reviews the schematic; the board is what gets built. A late fix made in the schematic and never pushed to the layout (or a net edited by hand in the layout) means the reviewed design is not the manufactured one. KiCad warns when the update is run, but nothing forces anyone to run it before the Gerbers are plotted, and Altium and OrCAD flows have the same gap when the PCB comes from another person.

**Example.** A pull-up changed from 10 kΩ to 4.7 kΩ in the schematic after layout: the BOM (from the schematic) says 4.7 kΩ, the placement file and the assembly drawing (from the board) say 10 kΩ, and the assembler asks which one is right, or does not ask. The same for a net rename such as `+5V` to `VBUS`: the silk keeps the old name unless the board is updated.

**How to check.** Parts and footprints are paired by KiCad's own link (the symbol's path), else by designator. Then:

- **Parts.** One finding lists the parts without a footprint, one the footprints without a symbol. A footprint without a symbol counts when a pad has a net; one marked `Not in schematic`, or left out of both the BOM and the position files, is on the board on purpose.
- **Pins.** Each pin's net against its pad's net, one finding for each pair of nets: two swapped pins are one finding, and so are all the pins that move from one net to another. Names KiCad makes up (`Net-(R4-Pad2)`) change with the designators, so such a net is known by its pins.
- **Net names.** A net with the same pins and another name on the board is a warning, one level lower: the copper is right. One finding lists them all.
- **Open pins.** A pin left open in the schematic whose pad has a net with nothing else on it is a warning too: only an old name is left on the board. One finding lists them all.
- **Values.** One warning for each pair of values that differ. `~` counts as empty. A value with a text variable or an expression is not compared, since the board holds its result.

A board file with none of the schematic's parts yet is not looked at, and one without a net on any pad has no nets to compare. A pick-and-place file read as the layout is no board.

**Fix.** Run "Update PCB from Schematic" and review its list; make all changes in the schematic first; plot fabrication files only from a board with a clean update.

**References.** KiCad PCB "Update PCB From Schematic (forward annotation)" ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#forward-annotation)) and the DRC option "Test for parity between PCB and schematic" under "Design rules checking".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-1` reports on it.

### `lay-1_board_out_of_step`

<div class="berc-sheet" markdown>
![The test schematic lay-1_board_out_of_step](../../assets/schematics/lay-1_board_out_of_step.svg#only-light){ width="1403" }
![The test schematic lay-1_board_out_of_step](../../assets/schematics/lay-1_board_out_of_step-dark.svg#only-dark){ width="1403" }
</div>

```text
  error      LAY-1 #18n     on the board, not in the schematic: R9
                            pad R9.1
                            footprints = without a symbol (pcb lay-1_board_out_of_step.kicad_pcb)
                            fix: delete them when updating the board from the schematic, or add their symbols; mark a footprint meant for the board only as `Not in schematic`
  error      LAY-1 #y04     in the schematic, not on the board: C1
                            part C1
                            footprints = missing (pcb lay-1_board_out_of_step.kicad_pcb)
                            fix: update the board from the schematic and place them, or exclude from the board what is not meant to be on it
  error      LAY-1 #hzd     C2.1 on /EN in the schematic, on /OUT on the board
                            pin C2.1
                            related: net /EN, net /OUT
                            pad nets = differ from the schematic (pcb lay-1_board_out_of_step.kicad_pcb)
                            fix: update the board from the schematic and route what it moves
                            input in1:88e7f651eb8996ba
  error      LAY-1 #bdc     U1.2 (IO1) on /IN_A in the schematic, on /IN_B on the board; U1.3 (IO2) on /IN_B in the schematic, on /IN_A on the board
                            pin U1.2, pin U1.3
                            related: net /IN_A, net /IN_B
                            pad nets = differ from the schematic (pcb lay-1_board_out_of_step.kicad_pcb)
                            fix: update the board from the schematic and route what it moves
                            input in1:aa03bcf2216f5c1e
  warning    LAY-1 #gpw     the board has old names of nets: /VMAIN is /VOLD
                            board lay-1_board_out_of_step
                            related: net /VMAIN
                            net names = differ from the schematic (pcb lay-1_board_out_of_step.kicad_pcb)
                            fix: update the board from the schematic; silk texts typed by hand keep the old name
                            input in1:586be4e11653d878
  warning    LAY-1 #h2g     R1 and R2: 4.7k in the schematic, 10k on the board
                            part R1, part R2
                            Value = 4.7k (sch lay-1_board_out_of_step.kicad_sch)
                            board value = 10k (pcb lay-1_board_out_of_step.kicad_pcb)
                            fix: update the board from the schematic: the placement file and the assembly drawing take the board's value
                            input in1:a2227b2b7d58eb7e
  warning    LAY-1 #1fh     open pins of the schematic still carry nets of an older version on the board: U1.7 on /IO6_OLD
                            pin U1.7
                            pad nets = differ from the schematic (pcb lay-1_board_out_of_step.kicad_pcb)
                            fix: update the board from the schematic
```

LAY-1 also fires on the test schematics of other checks: `lay-24_no_stackup`, `lay-24_stackup_stated`, `lib-11_diode_polarity`.

<!-- berc:generated-end -->
