# `RATE-29` Zero-ohm jumper or bridge carrying more than its current rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, CFG-2, CFG-7, RPT-2 |

**Missing:** parallel jumpers, solder jumpers, net ties.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** Each 0 Ω resistor in series with a supply whose current the project file states. The current is compared with the lowest rated current among its MPNs in the parts snapshot. Without one, it is compared with the usual rating of the case: `rated_0201` up to 0201, `rated_0402` for 0402 and 0603, and `rated_0805` for larger cases. The defaults of 0.5 A, 1 A and 2 A are what Panasonic (ERJ-U and ERJ-S) and Yageo (AF) state. A finding that rests on the case is an estimate. The check is quiet without a stated current or a known case, and where two jumpers in parallel share the current.

**What it catches.** A 0 Ω resistor used as a jumper, option link or net bridge in a power path whose current exceeds the jumper's rating for its case size.

**Why it matters.** Zero-ohm chips are not zero: they are specified below 20 to 100 mΩ, and rated by current per case size, for example 1 A for 0402 and 0603 and 2 A from 0805 up (Panasonic, Yageo), or 1.5 A for 0402 to 7 A for 2512 (Vishay CRCW). Above it they heat, drop voltage and eventually open, usually on the rail that matters most.

**Example.** A 0402 0 Ω as the option link between a 5 V input and a 2 A USB host port.

**How to check.** State the current of the rail with `nets.NET.current` in the project file, and compare it with the jumper rating of the series for the case. For jumpers in parallel, divide the current among them. Check solder jumpers and net ties by their copper width.

**Fix.** A larger case, two in parallel, a wide-terminal jumper, or a copper bridge or solder jumper.

**References.** Keys of the [PAS page](../pas/index.md) reference list: V-CRCW; P-ERJS; Y-AF; R-LTR.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-29"]`, or for one run with `--set RATE-29.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-29.rated_0201` | 0.5 A | what a 0 Ω chip of case 0201 or smaller is rated for when its part number does not say |
| `RATE-29.rated_0402` | 1 A | what a 0 Ω chip of case 0402 or 0603 is rated for when its part number does not say |
| `RATE-29.rated_0805` | 2 A | what a 0 Ω chip of case 0805 or larger is rated for when its part number does not say |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-29` reports on it.

### `rate-29_zero_ohm_current`

<div class="berc-sheet" markdown>
![The test schematic rate-29_zero_ohm_current](../../assets/schematics/rate-29_zero_ohm_current.svg#only-light){ width="2749" }
![The test schematic rate-29_zero_ohm_current](../../assets/schematics/rate-29_zero_ohm_current-dark.svg#only-dark){ width="2749" }
</div>

```text
  warning    RATE-29 #c40   0 Ω resistor R1 between +5V and +5V_A carries the 2 A of +5V_A, and a 0 Ω chip of case 0402 is usually rated for 1 A (estimate)
                            net +5V, net +5V_A, part R1
                            +5V_A current = 2 A (project rate-29_zero_ohm_current.berc.toml nets."+5V_A".current)
                            usual rating of a 0402 jumper = 1 A (assumed RATE-29.rated_0402)
                            fix: a larger case, a jumper with a higher rated current, or a copper bridge or solder jumper
                            input in1:5f9d2bd43daa88d5
  warning    RATE-29 #h2v   0 Ω resistor R2 between +5V and +5V_B carries the 2.5 A of +5V_B, and it is rated for 2 A
                            net +5V, net +5V_B, part R2
                            +5V_B current = 2.5 A (project rate-29_zero_ohm_current.berc.toml nets."+5V_B".current)
                            JUMPER-0805-2A rated current = 2 A (partdb parts.lock.toml JUMPER-0805-2A rated_current (manual))
                            fix: a larger case, a jumper with a higher rated current, or a copper bridge or solder jumper
                            input in1:d8191574f6ec4edb
```

<!-- berc:generated-end -->
