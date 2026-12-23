# `LAY-23` Silk over pads, text too small, bottom text not mirrored

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** silk on vias, text line width, text whose anchor is off the pad.

**Data it needs:** graph, layout.

<!-- berc:facts-end -->

**Looks at.** Silk lines and texts of the board and its footprints, the pads open in the solder mask, and the height and mirror flag of texts.

**What it catches.** Silkscreen on pads (clipped by the fab, or printed on solderable copper), silk text below the fab's minimum height, and text that reads backwards: not mirrored on the bottom side, or mirrored on the top.

**Why it matters.** Silk on a pad hinders soldering; the fab clips it, so the reference designator or pin-1 mark the designer counted on disappears. Text below the minimum becomes an illegible smear. Unmirrored bottom text is a sign the item is on the wrong layer or was flipped by hand.

**Example.** Reference designators at 0.6 mm height with 0.1 mm lines, sent to a fab whose minimum is 1.0 mm text and 0.15 mm lines: the assembly house sees blurred blobs and works from the drawing only.

**How to check.** Follow each silk line and count its length on a pad that is open in the mask on that side: from `overlap` on, it is reported, once per library footprint that draws it, apart for its own pads and for pads of others. A text counts when its anchor lies on a pad. Silk texts lower than `text_height` are one finding for the board. Texts on the silk or outer copper of a side that read backwards from it are one finding per side. A footprint kept out of the BOM, such as a logo of silk and copper, may draw over its own pads. The 0.2 mm of `overlap` is a chosen value.

**Fix.** Keep silk clear of pads (KLC asks for 0.2 mm), text at or above the fab's minimum, bottom text mirrored.

**References.** KLC F5.1 (silkscreen line width 0.10 to 0.15 mm, never over pads, 0.2 mm recommended clearance); JLCPCB capabilities (legend: minimum line width 0.15 mm, minimum text height 1.0 mm, pad to silkscreen 0.15 mm).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-23"]`, or for one run with `--set LAY-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-23.text_height` | 1 mm | least height of a silk text the fab prints readably |
| `LAY-23.overlap` | 0.2 mm | length of a silk line on a pad from which it counts |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-23` reports on it.

### `lay-23_silk_print`

<div class="berc-sheet" markdown>
![The test schematic lay-23_silk_print](../../assets/schematics/lay-23_silk_print.svg#only-light){ width="1096" }
![The test schematic lay-23_silk_print](../../assets/schematics/lay-23_silk_print-dark.svg#only-dark){ width="1096" }
</div>

```text
  suggestion LAY-23 #ye9    1 text on the silk lower than 1 mm, down to 0.7 mm: "INPUT 24V"
                            board lay-23_silk_print
                            lowest text = 0.7 mm (pcb lay-23_silk_print.kicad_pcb)
                            least height = 1 mm (derived LAY-23 default)
                            fix: make the text as high as the fab's minimum, or set text_height to what the fab prints
                            input in1:4bf285caf1d229de
  suggestion LAY-23 #5rn    1 text on the bottom side reading backwards: "BOTTOM"
                            board lay-23_silk_print
                            texts = "BOTTOM" (pcb lay-23_silk_print.kicad_pcb)
                            fix: bottom text is mirrored and top text is not: set the mirror flag, or move the text to its side
                            input in1:0a50c84c8b51119b
  suggestion LAY-23 #y33    Fixture:R_0603_SilkAcross (R1): silk lines on its own pads: the fab clips it there, or it is printed where solder goes
                            part R1
                            silk = on pads of R1 (pcb lay-23_silk_print.kicad_pcb)
                            fix: keep silk 0.2 mm clear of pads; move the text or the parts
                            input in1:bd120ffe7953e426
  suggestion LAY-23 #ekr    Fixture:R_0603 (R2): silk text on pads of C1: the fab clips it there, or it is printed where solder goes
                            part R2
                            related: part C1
                            silk = on pads of C1 (pcb lay-23_silk_print.kicad_pcb)
                            fix: keep silk 0.2 mm clear of pads; move the text or the parts
                            input in1:288678791addfaab
```

LAY-23 also fires on the test schematics of other checks: `lay-10_large_pad_paste`, `lay-6_hidden_marks`, `lib-11_diode_polarity`, `lib-12_missing_courtyard`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-20_board_footprint`, `lib-28_no_model_shown`, `lib-31_mount_attribute`, `lib-8_chip_pads`, `test-8_pogo_needles`.

<!-- berc:generated-end -->
