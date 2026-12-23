# `BKF-1` Power backfeed through IO

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-7 |

**Missing:** op-amp outputs as the driver; op-amps, analog switches, transceivers and translators without part data.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, power states, signal following. **Folds in:** [`LEAK-2`](../leak/leak-2.md).

<!-- berc:facts-end -->

**Looks at.** Which rails can be off while others are on (`NET-8`), the outputs and inputs on each signal line with the resistors between them, and what the part data says of a pin without supply.

**What it catches.** An output of a powered part driving an input of a part whose supply can be off, where the input has a clamp diode to that supply; the suggestion is a buffer whose inputs and outputs are rated for that (Ioff, partial power down).

**Why it matters.** Most CMOS inputs have a clamp diode to their own VCC. With that VCC off, a high on the input forward-biases the diode and the driver supplies the whole dead domain through it: the rail rises to the high level minus a diode drop, parts on it start in an undefined state, and the driving pin sources milliamps it was never sized for. When the rail is switched on again, a part that started half-way may not reset.

**Example.** An MCU's UART TX into a GPS module on a switched `+3V3_GPS` rail: with the GPS off, TX idles high and lifts the GPS rail to up to a diode drop below 3.3 V through the module's RX clamp. The module never sees a clean power-on and comes up without a fix until the whole board is power-cycled.

**How to check.** For each line, take the level that an output on a rail that is on (`NET-8`) puts on an input whose rail is off then. The input has no clamp diode when the part data calls it fail-safe, or gives its absolute maximum in volts instead of relative to the supply. Without data, a digital input of an MCU, SoC, FPGA, memory, generic IC, or HC, HCT, AC or ACT logic part is assumed to have one, and the finding is an estimate. Other parts without data are not judged.

The current is the level less 0.7 V over the resistance of the line, with the rail that is off at 0 V. A line up to `off_current_max` (100 µA, what logic with Ioff is allowed to leak) is no backfeed. The lines from one part into one rail are one finding, with the pins it can drive both ways included. Where all of the lines go both ways, the finding is `BKF-2`'s. The lines of an I2C bus are `BKF-8`'s and `I2C-11`'s.

**Fix.** A buffer with Ioff (74LVC1G125, 74LVC1G07 class) powered from the receiving side's rail, or drive the pin low (or high-impedance) before the rail goes off (`LEAK-2`).

**References.** SZZA036 §4.6.20 "Ioff Input/Output Power-Off Leakage Current" (and the families that have it), §4.4.2 "Input Voltage, VI" (clamp diodes to VCC); SSZTAP0; SLAA689 §1 "Important Side Effects of the ESD Diodes During Power Cycling".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BKF-1"]`, or for one run with `--set BKF-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BKF-1.off_current_max` | 0.0001 A | the current a line may push into a rail that is off: the leakage that logic with Ioff is allowed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-1` reports on it.

### `bkf-1_switched_domain`

<div class="berc-sheet" markdown>
![The test schematic bkf-1_switched_domain](../../assets/schematics/bkf-1_switched_domain.svg#only-light){ width="2670" }
![The test schematic bkf-1_switched_domain](../../assets/schematics/bkf-1_switched_domain-dark.svg#only-dark){ width="2670" }
</div>

```text
  error      BKF-1 #s7q     U2 feeds +3V3_A, which is off when U2.3 (PA0) switches off U3.3 (EN): U2.5 (PA2), U2.6 (PA3) and U2.7 (PA4) drive U5, whose pins have clamp diodes to +3V3_A, with no resistor in the way (estimate) (also LEAK-2)
                            net +3V3_A, part U2
                            related: net +3V3, part U3, part U5, pin U2.3, pin U2.5, pin U2.6, pin U2.7, pin U3.3, pin U5.3, pin U5.4, pin U5.5
                            +3V3_A off = U2.3 (PA0) switches off U3.3 (EN) (derived power state `+3V3_A off`)
                            U5.5 clamp diode = to +3V3_A (assumed a CMOS pin has a clamp diode to its supply)
                            U5.5 supply = +3V3_A (derived the part's only supply)
                            +3V3 voltage = 3.3 V (sch bkf-1_switched_domain.kicad_sch)
                            off_current_max = 100 µA (derived BKF-1 default)
                            fix: a buffer with Ioff on the lines, or firmware that drives them low before the rail goes off
                            input in1:1cbe86eb194e26b7
```

BKF-1 also fires on the test schematics of other checks: `pin-16_sagging_inputs`, `seq-7_supply_order`.

<!-- berc:generated-end -->
