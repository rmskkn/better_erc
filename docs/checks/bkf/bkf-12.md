# `BKF-12` Pull-up from a rail that can be off onto a bus that stays on

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8 |

**Missing:** a controller's internal pull-ups; lines without a known open-drain pin.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, power states. **Folds in:** [`BKF-7`](bkf-7.md).

<!-- berc:facts-end -->

**Looks at.** Pull-ups and their rails, which rails can be off while others are on, and the pins on each line with their supplies.

**What it catches.** A pull-up to a rail that can be off on a line that two or more parts with a supply still use: an interrupt or another line that one of them only pulls low, or an I2C bus. A segment behind a translator that stays on is `I2C-19`'s.

**Why it matters.** With its rail off, the pull-up turns into a load: the line's high feeds the dead rail through the resistor and whatever is on that rail, so the line drags towards the rail's resting voltage. An open-drain line with its only pull-up on the dead rail simply reads low.

**Example.** An open-drain `INT_N` shared by an always-on PMIC and a sensor, pulled up with 10 kΩ to the sensor's switched `+3V3_SENS`: with sensors off, the line reads low, and the MCU, which wakes on `INT_N` low, never sleeps.

**How to check.** For each line with a pull-up, the power states with that rail off. The line counts as used when two parts on it keep their supply and one of them has an open-drain output, or when it is an I2C line; with only the controller left, nobody needs it. With the rail at 0 V, the line must keep the share `high_min` of its usual high level, so a stronger pull-up to a rail that stays on is right. Dividers and lines that a powered push-pull output holds are left out. An internal pull-up of a controller is not counted.

**Fix.** Pull up to an always-on rail (the one of the line's receiver), and isolate the switched devices.

**References.** AN4899 §6.2 "Cross-voltage domains leakage"; catalogue `I2C-19` and its [detail section](../i2c/i2c-19.md).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BKF-12"]`, or for one run with `--set BKF-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BKF-12.high_min` | 0.7 | the smallest share of its usual high level that a line still needs with the rail of a pull-up at 0 V: the high threshold of a CMOS input |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-12` reports on it.

### `bkf-12_pull_ups_to_switched_rail`

<div class="berc-sheet" markdown>
![The test schematic bkf-12_pull_ups_to_switched_rail](../../assets/schematics/bkf-12_pull_ups_to_switched_rail.svg#only-light){ width="2650" }
![The test schematic bkf-12_pull_ups_to_switched_rail](../../assets/schematics/bkf-12_pull_ups_to_switched_rail-dark.svg#only-dark){ width="2650" }
</div>

```text
  warning    BKF-12 #9gs    /A_SCL and /A_SDA: R1 and R2 pull up to +3V3_SENS, which is off when U2.3 (PA0) switches off U3.3 (EN), while U2.5 (PA2), U2.6 (PA3), U6.3 (SCL) and U6.4 (SDA) still use the line: nothing else pulls it up, so it reads low
                            net +3V3_SENS, net /A_SCL, net /A_SDA
                            related: part R1, part R2, part U2, part U3, pin U2.3, pin U2.5, pin U2.6, pin U3.3, pin U6.3, pin U6.4
                            U2.5 supply = +3V3 (derived the part's only supply)
                            U6.3 supply = +3V3 (derived the part's only supply)
                            U2.6 supply = +3V3 (derived the part's only supply)
                            U6.4 supply = +3V3 (derived the part's only supply)
                            +3V3_SENS off = +3V3_SENS off (derived power state `+3V3_SENS off`)
                            +3V3_SENS while off = 0 V (derived a rail without supply is held low by what it feeds)
                            fix: pull up to a rail that stays on, that of the line's receiver, and isolate the parts that switch off
                            input in1:faf31d7eb14e2b14
  warning    BKF-12 #qvt    /INT_N: R5 pulls up to +3V3_SENS, which is off when U2.3 (PA0) switches off U3.3 (EN), while U2.4 (PA1) and U4.3 (INT) still use the line: nothing else pulls it up, so it reads low
                            net +3V3_SENS, net /INT_N
                            related: part R5, part U2, part U3, pin U2.3, pin U2.4, pin U3.3, pin U4.3
                            U2.4 supply = +3V3 (derived the part's only supply)
                            U4.3 supply = +3V3 (derived the part's only supply)
                            +3V3_SENS off = +3V3_SENS off (derived power state `+3V3_SENS off`)
                            +3V3_SENS while off = 0 V (derived a rail without supply is held low by what it feeds)
                            fix: pull up to a rail that stays on, that of the line's receiver, and isolate the parts that switch off
                            input in1:faf31d7eb14e2b14
```

BKF-12 also fires on the test schematics of other checks: `lvl-1_foreign_pull_ups`.

<!-- berc:generated-end -->
