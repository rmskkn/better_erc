# `PAS-4` Hold-up or backup capacitor whose own leakage drains what it holds

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-2, RPT-26 |

**Missing:** sample-and-hold and peak detectors; the backup current of parts other than STM32G0B1; the hold time wanted.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data, passive technology.

<!-- berc:facts-end -->

**Looks at.** The backup supply pins with a current in the part data (`backup_current`), the capacitors of 10 mF or more that keep them up, and the leakage that the maker of these specifies.

**What it catches.** A capacitor that must hold a voltage for a long time (an RTC's VBAT supercapacitor, a memory hold-up, a sample-and-hold or peak detector capacitor, a timer's storage capacitor) whose own leakage or self-discharge is comparable to the current it is meant to supply or the droop allowed.

**Why it matters.** The hold time is computed as `C × ΔV / Iload`; the capacitor's leakage adds to `Iload`. A supercapacitor's leakage current after charging is microamps, the same order as an RTC's backup current; an electrolytic's is similar. The board then keeps time for hours instead of days.

**Example.** A 0.1 F supercapacitor on a 1 µA RTC backup pin for a computed day of hold-up: with a few µA of leakage it lasts a few hours.

**How to check.** Find the capacitors on the net of the pin, or behind a resistor from it, and the highest voltage that charges them, also through a diode. A pin that a battery or a connector may supply is not judged. Compare the leakage at that voltage and the highest ambient with the current of the pin: above `load_share` (20 %) of it the capacitor is reported.

The check is quiet if the part data gives no backup current, or the capacitor has no leakage figure. For a part whose order code says nothing, state it in a [part file](../../part-series.md). Hold capacitors of sample-and-hold circuits and peak detectors are not judged: the droop they may have is not stated anywhere.

The defaults of `load_share` and `farads_min` are chosen values: no source states them.

**Fix.** A lower-leakage part (a lithium cell, a low-leakage supercapacitor series, a film or C0G capacitor for sample-and-hold), or a hold time computed with the leakage included.

**References.** EAT-SC (supercapacitor leakage and self-discharge); ADI-BLD (sample-and-hold capacitor choice).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-4"]`, or for one run with `--set PAS-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-4.load_share` | 0.2 | the highest leakage as a share of the current the capacitor has to supply |
| `PAS-4.farads_min` | 0.01 F | the smallest capacitor taken for a backup supply rather than for decoupling |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-4` reports on it.

### `pas-4_backup_leakage`

<div class="berc-sheet" markdown>
![The test schematic pas-4_backup_leakage](../../assets/schematics/pas-4_backup_leakage.svg#only-light){ width="2777" }
![The test schematic pas-4_backup_leakage](../../assets/schematics/pas-4_backup_leakage-dark.svg#only-dark){ width="2777" }
</div>

```text
  warning    PAS-4 #0r9     C1 at U1.4 (VBAT) may leak 1.98 µA at 3.3 V and 25 °C, and more when hot, and the pin draws 210 nA: the capacitor is empty 10.4 times as soon as the load alone would empty it
                            part C1, pin U1.4
                            C1 leakage (Mpn1) = 1.98 µA, 3 µA at the rated voltage, taken at 3.3 V (partdb builtin:kyocera-avx/scm.toml SCMQ14C474 leakage)
                            hottest ambient = 25 °C (derived room temperature, as `intent.ambient` of the project file is not set)
                            U1 backup current = 210 nA (datasheet DS13560 table 35 p. 76, 3.0 V, 25 °C, RTC on a low-speed crystal)
                            fix: a lithium cell or a capacitor with less leakage, or a hold time computed with the leakage in it
                            input in1:871643852278b185
```

<!-- berc:generated-end -->
