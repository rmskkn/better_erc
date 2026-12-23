# `CLK-16` RTC in use with VBAT floating, no backup source, or no 32 kHz crystal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-12, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The VBAT pin of each microcontroller, what supplies it, and what is on the input of its 32 kHz oscillator. A battery that supplies nothing but VBAT shows that the RTC is in use, also where a diode brings a rail to VBAT beside it. So does `keeps_time = true` under `[intent]` in the [project file](../../project-file.md).

**What it catches.** A design that uses the RTC (timestamps, wake-up, calendar) while VBAT is unconnected, tied to nothing that holds it across power loss, or the RTC has no 32.768 kHz crystal.

**Why it matters.** VBAT powers the RTC and backup registers when VDD is off; ST recommends tying VBAT to VDD when no battery is used (AN5096 §1.1.1), and a floating VBAT leaves the backup domain undefined. Without an LSE crystal the RTC runs from an internal RC oscillator that is off by percent: minutes to hours per day.

**Example.** A data logger that timestamps on an STM32 RTC with VBAT on a test point only: every power cycle resets the clock to 2000-01-01, and on the LSI the time drifts by minutes or more a day while powered.

**How to check.** with the RTC in use, a 32 kHz oscillator input without a crystal or another clock source is a finding (`NET-12`).

If the project file says that the product keeps the time, a VBAT that only a converter's rail supplies is a finding too. It is not one with a battery or a supercapacitor behind the rail or on VBAT. A board with an RTC part of its own keeps the time there. An unconnected VBAT is reported by `RAIL-1`.

`supercap_min` is a chosen value: far more than a bypass capacitor has, and less than the smallest usual supercapacitor.

**Fix.** A coin cell, a supercap or VDD on VBAT, and a 32.768 kHz crystal (`CLK-11`).

**References.** AN5096 §1.1.1, §2.5; Wikipedia, Real-time clock.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-16"]`, or for one run with `--set CLK-16.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-16.supercap_min` | 0.01 F | the least capacitance on VBAT that counts as a backup source |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-16` reports on it.

### `clk-16_rtc_without_crystal`

<div class="berc-sheet" markdown>
![The test schematic clk-16_rtc_without_crystal](../../assets/schematics/clk-16_rtc_without_crystal.svg#only-light){ width="1287" }
![The test schematic clk-16_rtc_without_crystal](../../assets/schematics/clk-16_rtc_without_crystal-dark.svg#only-dark){ width="1287" }
</div>

```text
  warning    CLK-16 #b7j    BT1 backs up the RTC of U1, which has no 32.768 kHz crystal on U1.3 PC14
                            pin U1.3
                            related: part BT1, pin U1.1
                            U1.1 VBAT backup source = BT1 (derived battery that supplies nothing else)
                            fix: a 32.768 kHz crystal on the low-speed oscillator pins; the internal RC oscillator is off by percent
  warning    CLK-16 #y3j    BT4 backs up the RTC of U6, which has no 32.768 kHz crystal on U6.3 PC14
                            pin U6.3
                            related: part BT4, pin U6.1
                            U6.1 VBAT backup source = BT4 (derived battery that supplies nothing else)
                            fix: a 32.768 kHz crystal on the low-speed oscillator pins; the internal RC oscillator is off by percent
```

### `clk-16_time_lost`

<div class="berc-sheet" markdown>
![The test schematic clk-16_time_lost](../../assets/schematics/clk-16_time_lost.svg#only-light){ width="774" }
![The test schematic clk-16_time_lost](../../assets/schematics/clk-16_time_lost-dark.svg#only-dark){ width="774" }
</div>

```text
  warning    CLK-16 #gg3    the product keeps the time, but only /+3V3 supplies U1.1 VBAT: the RTC loses it when the power goes
                            pin U1.1
                            related: net /+3V3
                            keeps time = yes (project clk-16_time_lost.berc.toml intent.keeps_time)
                            fix: a coin cell or a supercapacitor on VBAT, or an RTC part with one
  warning    CLK-16 #2p4    the product keeps the time, but the RTC of U1 has no 32.768 kHz crystal on U1.3 PC14
                            pin U1.3
                            related: pin U1.1
                            keeps time = yes (project clk-16_time_lost.berc.toml intent.keeps_time)
                            fix: a 32.768 kHz crystal on the low-speed oscillator pins; the internal RC oscillator is off by percent
```

CLK-16 also fires on the test schematics of other checks: `pas-4_backup_leakage`.

<!-- berc:generated-end -->
