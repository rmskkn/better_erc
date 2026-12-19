# LIB checks

The `LIB` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **KLC** · KiCad Library Conventions, the rule set of the official KiCad libraries; rule numbers below (F4.4, S4.4, ...) are its own. Read from the source repository (klc.kicad.org sits behind a bot check). [gitlab.com/kicad/libraries/klc](https://gitlab.com/kicad/libraries/klc)
- **KiCad ERC** · KiCad 9 Schematic Editor manual, "List of ERC checks". [docs.kicad.org/9.0/en/eeschema](https://docs.kicad.org/9.0/en/eeschema/eeschema.html#list-of-erc-checks)
- **KiCad PCB** · KiCad 9 PCB Editor manual. [docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html)
- **IPC-7351B** · IPC, *Generic Requirements for Surface Mount Design and Land Pattern Standard*: land pattern sizes from the terminal dimensions and tolerances, courtyard excess.
- **SLUA271** · TI, *QFN and SON PCB Attachment*, Rev. C (2023). [ti.com/lit/an/slua271](https://www.ti.com/lit/an/slua271/slua271.pdf)
- **SLMA002** · TI, *PowerPAD Thermally Enhanced Package*, Rev. H (2018). [ti.com/lit/an/slma002](https://www.ti.com/lit/an/slma002/slma002.pdf)
- **Wikipedia, Footprint** · a short overview of footprints and land patterns. [en.wikipedia.org/wiki/Footprint_(electronics)](https://en.wikipedia.org/wiki/Footprint_%28electronics%29)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`LIB-1` Symbol pin names differ from the same part elsewhere in the database](lib-1.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-2` Global pinout database for common connectors, check against it](lib-2.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-3` MOSFET symbol pins not named G/D/S (other checks need them)](lib-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-4` Pin electrical type wrong (a power pin as passive, an output as input): the type-based checks go blind](lib-4.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-5` Pins missing or duplicated against the package's pin count](lib-5.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-6` Footprint does not match the MPN's package (an inductor on the wrong footprint, a diode in another case size)](lib-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LIB-7` Symbol pin name lacks a shared special function the pin has (`PF2` for a pin that is `PF2-NRST`): the reviewer and MUX-4 never see it](lib-7.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-8` Footprint pads too small or too large for the part's terminals (poor wetting, tombstoning, bridging)](lib-8.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-9` Footprint without a pin-1 or polarity mark on silk and fab layers](lib-9.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-10` Exposed or thermal pad not connected (where it is the ground or substrate), or connected when the datasheet says float](lib-10.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-11` Footprint pad to symbol pin mapping wrong for a polarized part (anode and cathode, pin 1 of a diode package) ≈ BOM-8](lib-11.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-12` Footprint without a courtyard ≈ LAY-3](lib-12.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-13` Units of one multi-unit symbol with different footprints, values or power nets](lib-13.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-14` Unit of a multi-unit symbol not placed: an unused gate or amplifier whose inputs float ≈ ANA-11](lib-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-15` Symbol with no power pins at all (hidden, or forgotten): the part is never checked for power ≈ WIRE-10](lib-15.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-16` Symbol pin without a footprint pad, pad without a pin, or a pin mapped to a pad twice](lib-16.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-17` Placed symbol differs from its library copy, or its footprint link is broken or fails the symbol's footprint filter](lib-17.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-18` Footprint built from a bottom-view drawing: the pinout is mirrored (regulators, transistors and connectors most often)](lib-18.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-19` Hidden symbol pin that is not grouped with a visible pin of the same meaning (an N.C. or a signal pin hidden under GND, a supply pin joining its net by name); strict: every hidden pin ≈ WIRE-10](lib-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-20` Board places a footprint other than the one its symbol's own `Footprint` field names (a library migration half done, or a deliberate per-instance override)](lib-20.md) | info | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-21` Symbol or its footprint in a library outside the project's allowed set (a vendor library migration not finished, a stock part that should be a local copy)](lib-21.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-22` Footprint's 3D model file missing or unreadable (a `${VAR}` nothing sets, no file at the path, not a STEP file the reader can parse)](lib-22.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-23` 3D model reaches out of the footprint's courtyard ≈ LAY-3](lib-23.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-24` Copper pad with no lead of the 3D model over it: the model is offset, turned or for another package](lib-24.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-25` 3D model scaled (a scale other than 1): drawn at a size the package is not](lib-25.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-26` 3D model file not in millimetres (metres, inches)](lib-26.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-27` 3D model turned by an angle that is not a multiple of 90°](lib-27.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-28` Footprint with copper pads and no 3D model shown (none, or every one hidden)](lib-28.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-29` Placed symbol carrying a `ki_` field (`ki_fp_filters`, `ki_keywords`): library-symbol properties that KiCad's schematic parity then reports as missing in the footprint](lib-29.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-30` Dropped, never reuse: the `mx3:` Datasheet link check; KiCad's datasheet handler now passes the Mpn fields to `mx3 d`](lib-30.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-31` Footprint's SMD or through-hole attribute disagrees with its pads (a QFN with thermal vias or a USB-C receptacle with shell pegs marked through-hole): wrong position files and BOM-3 mix ≈ BOM-3](lib-31.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
