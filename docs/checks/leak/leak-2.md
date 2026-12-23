# `LEAK-2` Pins that cannot be high in some power states

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-8, NET-7 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, power states, signal following.

<!-- berc:facts-end -->

**Looks at.** Which rails can be off while others are on (`NET-8`), the pins of each part that can drive a line high, and the pins with clamp diodes at the other end.

**What it catches.** Pins whose line leads into another power domain that can be off while the pin's own domain is on; the pin must be low or high-impedance whenever that other domain is off. The check lists them all, also those behind a resistor large enough for `BKF-1` and `BKF-2` to be quiet.

**Why it matters.** Every such pin is a rule for firmware: "drive low before turning off the sensor rail". Break it and the pin powers the dead domain through its input clamps, which is both a leak and a backfeed. The rule lives in nobody's head after the designer moves on, so the list is the deliverable.

**Example.** An MCU with SPI to a flash on a switched `+3V3_MEM` rail: in sleep the rail is off, so SCK, MOSI and CS must all be low (CS is often left high "to deselect", which powers the flash through its CS pin clamp and costs hundreds of microamps).

**How to check.** For each part and each rail that can be off while the part runs, list the pins that lead to a pin with a clamp diode to that rail, by the rule of `BKF-1`. When `BKF-1` or `BKF-2` reports the same part and rail, its finding names these pins and takes this one in. With those checks disabled the list stays. The lines of an I2C bus are left to `BKF-8` and `I2C-11`.

**Fix.** A firmware rule per pin, documented in the pin map; or isolate the signals with Ioff buffers (`BKF-1`).

**References.** AN4899 §6.2 "Cross-voltage domains leakage" (Figure 15); SLAA689 §1 "Important Side Effects of the ESD Diodes During Power Cycling"; catalogue `BKF-2`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LEAK-2` reports on it.

### `leak-2_pins_into_other_domains`

<div class="berc-sheet" markdown>
![The test schematic leak-2_pins_into_other_domains](../../assets/schematics/leak-2_pins_into_other_domains.svg#only-light){ width="2755" }
![The test schematic leak-2_pins_into_other_domains](../../assets/schematics/leak-2_pins_into_other_domains-dark.svg#only-dark){ width="2755" }
</div>

```text
  suggestion LEAK-2 #r4x    U2 must hold U2.5 (PA2), U2.6 (PA3) and U2.7 (PA4) low or high-impedance while +3V3_A is off, which is when U2.3 (PA0) switches off U3.3 (EN): they lead to U5, whose pins have clamp diodes to +3V3_A (estimate)
                            net +3V3_A, part U2
                            related: net +3V3, part U3, part U5, pin U2.3, pin U2.5, pin U2.6, pin U2.7, pin U3.3, pin U5.3, pin U5.4, pin U5.5
                            +3V3_A off = U2.3 (PA0) switches off U3.3 (EN) (derived power state `+3V3_A off`)
                            U5.5 clamp diode = to +3V3_A (assumed a CMOS pin has a clamp diode to its supply)
                            U5.5 supply = +3V3_A (derived the part's only supply)
                            +3V3 voltage = 3.3 V (sch leak-2_pins_into_other_domains.kicad_sch)
                            fix: the level of each pin in that power state written into the firmware's pin map, or buffers with Ioff on the lines
                            input in1:eb8ba3db401cc778
  suggestion LEAK-2 #3fs    U2 must hold U2.8 (PA5) low or high-impedance while +3V3_C is off, which is when U2.4 (PA1) switches off U4.3 (EN): they lead to U6, whose pins have clamp diodes to +3V3_C (estimate)
                            net +3V3_C, part U2
                            related: net +3V3, part U4, part U6, pin U2.4, pin U2.8, pin U4.3, pin U6.3
                            +3V3_C off = U2.4 (PA1) switches off U4.3 (EN) (derived power state `+3V3_C off`)
                            U6.3 clamp diode = to +3V3_C (assumed a CMOS pin has a clamp diode to its supply)
                            U6.3 supply = +3V3_C (derived the part's only supply)
                            +3V3 voltage = 3.3 V (sch leak-2_pins_into_other_domains.kicad_sch)
                            fix: the level of each pin in that power state written into the firmware's pin map, or buffers with Ioff on the lines
                            input in1:61551d5a00d3e26c
```

LEAK-2 also fires on the test schematics of other checks: `bkf-1_switched_domain`.

<!-- berc:generated-end -->
