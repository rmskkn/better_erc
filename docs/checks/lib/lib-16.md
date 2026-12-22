# `LIB-16` Pin without a pad, pad without a pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3, IMP-1 |

**Data it needs:** graph, layout, drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The board file and the schematic: pad numbers of each placed footprint, pin numbers of its symbol, and the nets of pins drawn twice.

**What it catches.** A mismatch between the symbol's pin numbers and the footprint's pad numbers: a pin whose number has no pad (its net never reaches copper), a pad with no pin (it gets no net), or one pin number drawn twice in a unit on different nets.

**Why it matters.** A pin without a pad is the worst case: the schematic shows a connection that does not exist on the board, and nothing downstream knows. A pad without a pin is often an exposed pad or a mounting tab that should be ground and is left floating (`LIB-10`). Both typically come from a symbol and a footprint made for different packages or with different numbering conventions (letters vs numbers for BGAs, `EP` vs `17` for exposed pads).

**Example.** A TLV702 LDO symbol for the 5-pin SOT-23 (1 IN, 2 GND, 3 EN, 4 NC, 5 OUT) placed on a 3-pad SOT-23 footprint: pins 4 and 5 have no pad, so the output net never reaches copper and the rail it feeds is unconnected on the board. "Update PCB from schematic" warns about the missing pads, but only in a dialog nobody re-reads.

**How to check.** For each part with a footprint on the board, the pin numbers of the symbol against the pad numbers of the footprint, one finding per part. It is an error when a pin without a pad is wired to another pin, else a warning. A pin of type no-connect that is wired to nothing needs no pad. Pads that count are numbered and on copper; bare holes and fiducials do not. Shell, shield and mounting pads (`MP`, `SH` per KLC S3.7, or KiCad's mechanical property) may go without a pin, and so may a pad given a net on the board by hand. A pin number drawn twice in one unit on two nets is an error, unless the symbol says its repeated pins are jumpers. A unit that is not placed is `LIB-14`.

**Fix.** Pick the footprint that matches the symbol's package, or fix the numbering in one of them; give the exposed pad a pin.

**References.** KLC S3.7 (pin numbering for specialized pads), S4.3 (pin stacking), F4.3 (connected copper elements share a pad number); KiCad PCB "Update PCB From Schematic (forward annotation)" ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#forward-annotation)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-16` reports on it.

### `lib-16_pins_and_pads`

<div class="berc-sheet" markdown>
![The test schematic lib-16_pins_and_pads](../../assets/schematics/lib-16_pins_and_pads.svg#only-light){ width="1419" }
![The test schematic lib-16_pins_and_pads](../../assets/schematics/lib-16_pins_and_pads-dark.svg#only-dark){ width="1419" }
</div>

```text
  error      LIB-16 #ca5    U1 on footprint Package_TO_SOT_SMD:SOT-23: no pad for U1.5 (OUT)
                            part U1, pin U1.5
                            footprint = Package_TO_SOT_SMD:SOT-23 (pcb lib-16_pins_and_pads.kicad_pcb)
                            fix: pick the footprint of the symbol's package, or make the pin and pad numbers match in the library; give an exposed pad a pin
  warning    LIB-16 #avc    U3 on footprint Fixture:DFN-3-1EP: no symbol pin for pad 4
                            part U3, pad U3.4
                            footprint = Fixture:DFN-3-1EP (pcb lib-16_pins_and_pads.kicad_pcb)
                            fix: pick the footprint of the symbol's package, or make the pin and pad numbers match in the library; give an exposed pad a pin
  warning    LIB-16 #pwy    U4 on footprint Fixture:DFN-2-1EP: no pad for U4.3 (GND); no symbol pin for pad EP
                            part U4, pin U4.3, pad U4.EP
                            footprint = Fixture:DFN-2-1EP (pcb lib-16_pins_and_pads.kicad_pcb)
                            fix: pick the footprint of the symbol's package, or make the pin and pad numbers match in the library; give an exposed pad a pin
```

LIB-16 also fires on the test schematics of other checks: `lib-11_diode_polarity`.

<!-- berc:generated-end -->
