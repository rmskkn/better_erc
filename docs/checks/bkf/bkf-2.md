# `BKF-2` General case: IO across two power domains

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-7 |

**Missing:** op-amps, analog switches, transceivers and translators without part data.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, power states, signal following. **Folds in:** [`BKF-1`](bkf-1.md), [`LEAK-2`](../leak/leak-2.md).

<!-- berc:facts-end -->

**Looks at.** Which rails can be off while others are on (`NET-8`), the pins and pull-ups on each signal line, and what the part data says of a pin without supply.

**What it catches.** A line between two power domains that feeds the one that is off, where no side certainly drives: the general form of `BKF-1`, for pins that go both ways and for pull-ups to a rail that stays on. An output of the part that is off has the clamp diode too, so a pull-up on it counts.

**Why it matters.** The protection diodes of the off side do not care about pin direction. Whatever holds the net high (an output, a pull-up, a bus) feeds the off rail through them, limited only by the series resistance. On the off side the rail creeps up to a level where some parts run and others do not.

**Example.** Two microcontrollers share a parallel bus, and the second one is on a rail that the first switches off to save power. The pins of the first stay high after the last transfer, so the second one runs on at 2.6 V through its clamp diodes, and the current drawn in standby is several milliamps instead of microamps.

**How to check.** As for `BKF-1`, with the same rule for clamp diodes and the same limit `off_current_max`. Two cases are left for this check: a part whose lines into the rail all go both ways, such as two controllers with a shared data bus, is one finding for each part and rail. Lines that only pull-ups or dividers hold high are one finding for each pair of rails. A pin tied to a rail without a resistor is `BKF-7`'s, a pin on a connector `BKF-9`'s, and a rail that nothing supplies `RAIL-1`'s.

**Fix.** Keep the two domains on together, isolate with Ioff buffers or switches, or add enough series resistance that the clamp current stays below what the off rail's leakage drains (and below the part's injection limit).

**References.** SLAA689 §1, §3.1.2 "Power Supplies With Limited Current-Sinking Capability" (injected current lifts the rail); AN4899 §6.2 "Cross-voltage domains leakage", §6.3 "Voltage protection when no VDD is supplied".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BKF-2"]`, or for one run with `--set BKF-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BKF-2.off_current_max` | 0.0001 A | the current a line may push into a rail that is off: the leakage that logic with Ioff is allowed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-2` reports on it.

### `bkf-2_lines_across_domains`

<div class="berc-sheet" markdown>
![The test schematic bkf-2_lines_across_domains](../../assets/schematics/bkf-2_lines_across_domains.svg#only-light){ width="2660" }
![The test schematic bkf-2_lines_across_domains](../../assets/schematics/bkf-2_lines_across_domains-dark.svg#only-dark){ width="2660" }
</div>

```text
  error      BKF-2 #5vh     U2 can feed +3V3_A, which is off when U2.3 (PA0) switches off U3.3 (EN): U2.5 (PA2) and U2.6 (PA3) share lines with U5, whose pins have clamp diodes to +3V3_A, with no resistor in the way (estimate) (also LEAK-2)
                            net +3V3_A, part U2
                            related: net +3V3, part U3, part U5, pin U2.3, pin U2.5, pin U2.6, pin U3.3, pin U5.3, pin U5.4
                            +3V3_A off = U2.3 (PA0) switches off U3.3 (EN) (derived power state `+3V3_A off`)
                            U5.4 clamp diode = to +3V3_A (assumed a CMOS pin has a clamp diode to its supply)
                            U5.4 supply = +3V3_A (derived the part's only supply)
                            +3V3 voltage = 3.3 V (sch bkf-2_lines_across_domains.kicad_sch)
                            off_current_max = 100 µA (derived BKF-2 default)
                            fix: both parts on supplies that go off together, a bus switch with Ioff on the lines, or firmware that holds them low while the rail is off
                            input in1:8ab850cb04b68f6c
  error      BKF-2 #d4r     resistors to +3V3 feed +3V3_A, which is off when U2.3 (PA0) switches off U3.3 (EN): they hold U10.4 (Y) high, which have clamp diodes to +3V3_A, up to 553.191 µA a line (estimate)
                            net +3V3, net +3V3_A
                            related: part U2, part U3, part U10, pin U2.3, pin U3.3, pin U10.4
                            +3V3_A off = U2.3 (PA0) switches off U3.3 (EN) (derived power state `+3V3_A off`)
                            U10.4 clamp diode = to +3V3_A (assumed a CMOS pin has a clamp diode to its supply)
                            U10.4 supply = +3V3_A (derived the part's only supply)
                            +3V3 voltage = 3.3 V (sch bkf-2_lines_across_domains.kicad_sch)
                            off_current_max = 100 µA (derived BKF-2 default)
                            fix: pull-ups to the rail that is switched, or resistors large enough to keep the current below the leakage of that rail
                            input in1:1fd9e923cda28d9e
  error      BKF-2 #x5c     resistors to +3V3 feed +3V3_C, which is off when U2.4 (PA1) switches off U4.3 (EN): they hold U6.3 (A) high, which have clamp diodes to +3V3_C, up to 553.191 µA a line (estimate)
                            net +3V3, net +3V3_C
                            related: part U2, part U4, part U6, pin U2.4, pin U4.3, pin U6.3
                            +3V3_C off = U2.4 (PA1) switches off U4.3 (EN) (derived power state `+3V3_C off`)
                            U6.3 clamp diode = to +3V3_C (assumed a CMOS pin has a clamp diode to its supply)
                            U6.3 supply = +3V3_C (derived the part's only supply)
                            +3V3 voltage = 3.3 V (sch bkf-2_lines_across_domains.kicad_sch)
                            off_current_max = 100 µA (derived BKF-2 default)
                            fix: pull-ups to the rail that is switched, or resistors large enough to keep the current below the leakage of that rail
                            input in1:6798c0c1390e3c91
```

BKF-2 also fires on the test schematics of other checks: `bkf-7_fed_through_signals`, `lvl-1_foreign_pull_ups`, `pas-27_array_neighbours`, `rail-15_enable_levels`, `rf-8_dc_feeds`.

<!-- berc:generated-end -->
