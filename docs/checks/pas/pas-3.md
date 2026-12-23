# `PAS-3` Capacitor leakage comparable to the charging current of a soft-start, tracking or timing pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-5, RPT-26 |

**Missing:** charge currents of parts other than ADP7118 and LV14360.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data, passive technology.

<!-- berc:facts-end -->

**Looks at.** The charge current of the pin and the voltage that the ramp has to reach (`source_current` and `ramp_end` of the part data), the leakage that the capacitor's maker specifies, and the project's highest ambient temperature.

**What it catches.** A soft-start (SS, TR/SS), tracking or timing capacitor charged by a small internal current source (1 to 10 µA is common) whose leakage is a sizeable fraction of that current: the ramp is slow and unpredictable, and when leakage reaches the current the pin never gets to its threshold.

**Why it matters.** A capacitor charged by a current source settles where the source current equals the leakage. The ADP7118's SS pin is charged by 1.15 µA and its start-up time is `tSTART-UP + 0.6 V × CSS / ISS`; a wet aluminium or polymer capacitor with a microamp of leakage at that voltage stretches the start-up by orders of magnitude or stops it. The regulator then never reaches regulation or never asserts power-good, and only on some boards or only when hot.

**Example.** A 10 µF electrolytic on a converter's SS pin (2 µA source) to get a slow start for a large load: its specified leakage of 3 µA means the pin stops below the soft-start end voltage, and the output stays low.

**How to check.** Take the leakage of the capacitors at the pin, at the end voltage of the ramp and at `ambient` of `[intent]`, or at 25 °C if the project states no ambient. From half of the charge current (`stall_share`) it is an error, because the ramp may stall. From a tenth (`slow_share`) it is a warning.

The leakage is the most that the maker allows. For an electrolytic capacitor this limit has a floor of about a microamp, and the maker gives no lower limit for a lower voltage. The check is quiet if the part data gives no charge current or no end voltage, if an output or a connector drives the pin, and on a capacitor without a leakage figure.

The defaults of `stall_share` and `slow_share` are chosen values: no source states them.

**Fix.** A ceramic (X7R or C0G) soft-start capacitor; for very long ramps a different soft-start method (a slower reference, an RC on the enable, or a sequencer).

**References.** ADP7118 Rev. H, specification table (soft-start source current 1.15 µA) and "Soft Start" (`SSTIME` equation); KEM-POLY; PAN-FR; NIC-POLY (leakage of electrolytics and polymers).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-3"]`, or for one run with `--set PAS-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-3.stall_share` | 0.5 | leakage as a share of the charge current from which the ramp may stall, an error |
| `PAS-3.slow_share` | 0.1 | leakage as a share of the charge current from which the ramp is too slow, a warning |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-3` reports on it.

### `pas-3_soft_start_leakage`

<div class="berc-sheet" markdown>
![The test schematic pas-3_soft_start_leakage](../../assets/schematics/pas-3_soft_start_leakage.svg#only-light){ width="2794" }
![The test schematic pas-3_soft_start_leakage](../../assets/schematics/pas-3_soft_start_leakage-dark.svg#only-dark){ width="2794" }
</div>

```text
  error      PAS-3 #8r4     C1 at U1.5 (SS) may leak 3 µA at 600 mV and 25 °C, and more when hot, and 1.15 µA charge it: the ramp may never reach 600 mV
                            part C1, pin U1.5
                            C1 leakage (Mpn1) = 3 µA, the maker's lowest limit, 3 µA (datasheet Nichicon data sheet: Aluminum electrolytic capacitors UWT, chip type, wide temperature range, 105 °C, p. 1)
                            hottest ambient = 25 °C (derived room temperature, as `intent.ambient` of the project file is not set)
                            U1 pin current = 1.15 µA (datasheet ADP7118 table 1 p. 3)
                            fix: a ceramic capacitor, X7R or C0G; for a longer ramp another way to delay the start, such as an RC at the enable pin
                            input in1:50fa4ce89e2c0c68
  warning    PAS-3 #8kx     C2 at U2.5 (SS) may leak 500 nA at 600 mV and 25 °C, and more when hot, and 1.15 µA charge it: the ramp to 600 mV may take 1.8 times as long
                            part C2, pin U2.5
                            C2 leakage (Mpn1) = 500 nA, the maker's lowest limit, 500 nA (datasheet KEMET data sheet: Tantalum surface mount capacitors, standard tantalum, T491 industrial grade MnO2, T2005 (8 Jul 2026), p. 2-3, the lowest limit from the ratings table)
                            hottest ambient = 25 °C (derived room temperature, as `intent.ambient` of the project file is not set)
                            U2 pin current = 1.15 µA (datasheet ADP7118 table 1 p. 3)
                            fix: a ceramic capacitor, X7R or C0G; for a longer ramp another way to delay the start, such as an RC at the enable pin
                            input in1:e8a808a63f9eff9a
```

<!-- berc:generated-end -->
