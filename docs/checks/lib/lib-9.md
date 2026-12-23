# `LIB-9` Footprint without a pin-1 or polarity mark

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** exposed-pad chamfers and marks under a BGA or QFN body outside the pad centres.

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** The silk and fab graphics of the footprints of diodes, polarized capacitors, transistors, ICs and connectors, as the board file has them, with their pads and nets.

**What it catches.** A footprint of a polarized or orientation-sensitive part that also fits its pads turned, with no pin-1 or polarity mark on the silkscreen, a mark that lies under the part's own body only, or a fabrication layer without a bevel, dot or symbol that shows the orientation.

**Why it matters.** Without a mark, the person or the inspection camera that checks orientation has nothing to compare against: rotated ICs and reversed diodes pass inspection and the board is dead or burns at first power. Marks hidden under the part body are just as useless after placement. Since the mark lives in the library footprint, every board that uses the footprint inherits the gap; `LAY-6` checks the board, this check fixes it at the source.

**Example.** An IC has its pin-1 text on a mechanical layer only, so the assembled board shows nothing; diodes on the same board use inconsistent pin-1 marks; an optocoupler has no pin-1 mark at all.

**How to check.** Turn the footprint by 90, 180 and 270 degrees. Where the pads take the part turned and a pad would get another net, the silk beside the body must look different from the silk turned, by at least 0.15 mm somewhere (a chosen value) or by a short text such as `1` or `+`, and so must the fab layer. The body is the fab outline between the outermost pads. One finding covers all parts with the footprint. Left out: footprints that fit one way only (SOT-23, a header whose pad 1 has its own shape), a placement the board's own silk marks beside the pads, a fab layer with nothing on it, a footprint with nothing drawn at all, footprints kept out of the BOM, and TVS diodes that may be bidirectional. A mark hidden by another part on the board is `LAY-6`'s finding.

**Fix.** Add the mark per KLC F5.1 (a filled chevron for SMD, a bar for diodes, `+` for polarized capacitors, placed so it stays visible after assembly) and the bevel or arrow on the fab layer per F5.2.

**References.** KLC F5.1 (silkscreen: polarity marking / pin-1 designator), F5.2 (fabrication layer: pin-1 location).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-9` reports on it.

### `lib-9_no_marks`

<div class="berc-sheet" markdown>
![The test schematic lib-9_no_marks](../../assets/schematics/lib-9_no_marks.svg#only-light){ width="1781" }
![The test schematic lib-9_no_marks](../../assets/schematics/lib-9_no_marks-dark.svg#only-dark){ width="1781" }
</div>

```text
  suggestion LIB-9 #exa     Fixture:LED_ArrowUnderBody (D1): the polarity mark on the silk is under the part's body, and its pads also take the part turned
                            part D1
                            marks = the polarity mark on the silk is under the part's body (pcb lib-9_no_marks.kicad_pcb)
                            fix: draw the mark in the library footprint: on the silk outside the body (a chevron or dot at pin 1, a bar at the cathode, a + at the positive pad), on the fab layer a bevel at pin 1; then update the board from the library
                            input in1:9f3cb432c41bae2d
  suggestion LIB-9 #4af     Fixture:Header_1x04_NoMark (J1): no pin-1 mark on the silk, no pin-1 mark on the fab layer, and its pads also take the part turned
                            part J1
                            marks = no pin-1 mark on the silk, no pin-1 mark on the fab layer (pcb lib-9_no_marks.kicad_pcb)
                            fix: draw the mark in the library footprint: on the silk outside the body (a chevron or dot at pin 1, a bar at the cathode, a + at the positive pad), on the fab layer a bevel at pin 1; then update the board from the library
                            input in1:5cdc1a6149ef16a2
  suggestion LIB-9 #fzk     Fixture:SOIC-8_NoMark (U1, U2): no pin-1 mark on the silk, and its pads also take the part turned
                            part U1, part U2
                            marks = no pin-1 mark on the silk (pcb lib-9_no_marks.kicad_pcb)
                            fix: draw the mark in the library footprint: on the silk outside the body (a chevron or dot at pin 1, a bar at the cathode, a + at the positive pad), on the fab layer a bevel at pin 1; then update the board from the library
                            input in1:10fdbed1cefc4ee3
  suggestion LIB-9 #k7k     Fixture:SOIC-8_PlainFab (U3): no pin-1 mark on the fab layer, and its pads also take the part turned
                            part U3
                            marks = no pin-1 mark on the fab layer (pcb lib-9_no_marks.kicad_pcb)
                            fix: draw the mark in the library footprint: on the silk outside the body (a chevron or dot at pin 1, a bar at the cathode, a + at the positive pad), on the fab layer a bevel at pin 1; then update the board from the library
                            input in1:3081d2709dccc46e
```

LIB-9 also fires on the test schematics of other checks: `lay-6_hidden_marks`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-22_missing_model`, `lib-23_model_off_courtyard`, `lib-24_bare_pad`, `lib-25_scaled_model`, `lib-26_inch_model`, `lib-27_turned_model`, `lib-28_no_model_shown`, `lib-8_chip_pads`.

<!-- berc:generated-end -->
