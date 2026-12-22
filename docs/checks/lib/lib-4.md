# `LIB-4` Wrong pin electrical type

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, IMP-9, IMP-10 |

**Data it needs:** graph, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** Pin electrical types, and the role of each pin the part data states: exposed pads, supply pins, regulator outputs, inputs with thresholds, and the GPIOs in the MCU vendor's pin table.

**What it catches.** A symbol pin whose electrical type does not match its function: a supply input typed passive, a linear regulator's output typed passive, a logic input typed passive or output, an exposed pad typed as an output, an MCU GPIO typed input.

**Why it matters.** ERC and most of better_erc's checks reason over pin types. "Input power pin not driven" only fires when the pin is typed power input; "two outputs on one net" only when both are typed output; an open-drain pin typed output makes a wired-OR bus look like a conflict, and the reviewer starts ignoring the noise. A wrong type is therefore a hole in every check that depends on it, not just a cosmetic error.

**Example.** An LDO symbol with its `OUT` pin typed passive: the rail it feeds has no power output on it, so every part on that rail reports "power input not driven" and the designer adds `PWR_FLAG` symbols until it is quiet, which also hides the real undriven rail next to it. The opposite case: a sensor's `INT` open-drain output typed output, shared with a second sensor's `INT`: ERC reports an output conflict on a correct circuit.

**How to check.** Only pins whose role the part data or the MCU pin table states count; a pin name alone is no proof. Types that fit: power input or power output for a supply pin; power output for the output of a linear regulator; input, bidirectional, tri-state or open collector/emitter for an input with thresholds; bidirectional or tri-state for a GPIO; power input, passive, free or unspecified for an exposed pad, and no-connect where the pad may stay open. One of several stacked pins (same name, same net) carries the type for all. Pins with an alternate function chosen on the sheet are left out. One finding covers all parts drawn with the same library symbol.

**Fix.** Correct the type in the library symbol: power input and power output for supply pins, open collector/open emitter for open-drain outputs, bidirectional for programmable MCU IOs.

**References.** KLC S4.4 (pin electrical type); KiCad ERC "Input Power pin not driven by any Output Power pins" and the pin conflicts map.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-4` reports on it.

### `lib-4_pin_types`

<div class="berc-sheet" markdown>
![The test schematic lib-4_pin_types](../../assets/schematics/lib-4_pin_types.svg#only-light){ width="2364" }
![The test schematic lib-4_pin_types](../../assets/schematics/lib-4_pin_types-dark.svg#only-dark){ width="2364" }
</div>

```text
  warning    LIB-4 #hxm     symbol Regulator_Switching:Buck_EN_Passive_Test types U1.4 (EN) and U2.4 (EN) as passive, but the part data makes it a logic input
                            part U1, part U2, pin U1.4, pin U2.4
                            U1.4 = a logic input (DS44123 p. 4 and 5) (partdb builtin:diodes/ap64060.toml AP64060)
                            U2.4 = a logic input (DS44123 p. 4 and 5) (partdb builtin:diodes/ap64060.toml AP64060)
                            fix: type the pin input in the library, bidirectional if it drives
  warning    LIB-4 #t3k     symbol Driver_Motor:DRV8833_Pad_Output_Test types U3.17 (PPAD) as output, but the part data makes it an exposed pad
                            part U3, pin U3.17
                            U3.17 = an exposed pad (SLVSAR1E p. 3) (partdb builtin:ti/drv8833.toml DRV8833)
                            fix: type the pad power_in or passive in the library
  warning    LIB-4 #dzq     symbol 74xGxx:2G08_VCC_Passive_Test types U4.8 (VCC) as passive, but the part data makes it a supply pin
                            part U4, pin U4.8
                            U4.8 = a supply pin (SCES198N table 6.1 p. 4, table 6.3 p. 5) (partdb builtin:ti/sn74lvc2g08.toml SN74LVC2G08)
                            fix: type the pin power_in in the library
```

<!-- berc:generated-end -->
