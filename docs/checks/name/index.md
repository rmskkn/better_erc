# NAME checks

The `NAME` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Names are the schematic's documentation and better_erc's input at once: the power structure (`NET-5`) reads rail voltages from net names, polarity checks (`LOGIC-8`) read active-low markers, and reviewers read both.

References used throughout:

- **KiCad Eeschema** · KiCad, *Schematic Editor* 10.0 documentation: "Annotation tool" (numbering per sheet), "Net name assignment rules", "Text markup" (overbar `~{...}`). [docs.kicad.org/10.0/en/eeschema/eeschema.html](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)
- **KiCad Pcbnew** · KiCad, *PCB Editor* 10.0 documentation, "Routing differential pairs" (pair suffixes). [docs.kicad.org/10.0/en/pcbnew/pcbnew.html](https://docs.kicad.org/10.0/en/pcbnew/pcbnew.html)
- **Wikipedia, Logic level** · active-high and active-low, and the usual notations for an active-low name. [en.wikipedia.org/wiki/Logic_level](https://en.wikipedia.org/wiki/Logic_level)
- **Wikipedia, Reference designator** · prefixes and their standards (IEEE 315-1975, ASME Y14.44-2008). [en.wikipedia.org/wiki/Reference_designator](https://en.wikipedia.org/wiki/Reference_designator)
- **SparkFun serial** · SparkFun, *Serial Communication* ("Rules and wiring": TX to RX). [learn.sparkfun.com/tutorials/serial-communication](https://learn.sparkfun.com/tutorials/serial-communication/all)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`NAME-1` Inconsistent naming of inverted signals: suggest one notation](name-1.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-2` Inconsistent naming of differential pairs: suggest one notation](name-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-3` Power net names without voltage when it's clearly fixed (DC-DC or LDO output, USB 2, Type-C with 5k1)](name-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-4` UART: suggest `X_TX_Y_RX` style names](name-4.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-5` Gaps in designator series on rev A or standalone ≈ NAME-6](name-5.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-6` Suggest per page designators; highlight missing ones](name-6.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-7` No nets found in strict mode: suggest `+xVy` power names and non-strict mode](name-7.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-8` Fixed-voltage name on a net that is not fixed: a header `+5V` that is the receptacle VBUS, 5 to 20 V after PD ≈ RAIL-3](name-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-9` IO numbering out of order against the part's pins (IO1 on GPIO5 while IO2 is on GPIO4)](name-9.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-10` Active-low signal without a marker in its name (`_N`, `#`, `~`): reviewers and LOGIC-8 cannot see the polarity](name-10.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-11` Negative rail named without its sign (`5V_NEG` vs `-5V`), or with a sign the tool does not parse](name-11.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-12` Unannotated or duplicate reference designators](name-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`NAME-13` Power net name not in the `+<voltage>_<source or group>` form (`+3V3_LDO`, `+1V8_REF`) where the board has more than one rail of that voltage ≈ NAME-3](name-13.md) | suggestion | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
