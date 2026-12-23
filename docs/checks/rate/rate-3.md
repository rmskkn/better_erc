# `RATE-3` Shunt power ratings

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2, CFG-5 |

**Missing:** fault current through a fuse or limiter, parallel high-side shunts, temperature derating.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** Each fitted resistor below `max_shunt` with two pins, the current that the project file states for its path, and its rated power: the lowest among its MPNs in the parts snapshot, else the `Power` field or the default for the board. A shunt in series with a supply carries the current stated for the rail behind it. A shunt from a load to ground carries its share of the current stated for the net on the load's side, divided among all the shunts on that net. The rated power has to be at least `derating.resistor_p` times I²R. The check is quiet without a stated current or a rating, and for parallel shunts in series with a supply. It also skips a resistor with a `Pworking` field, which [`RATE-2`](rate-2.md) checks.

**What it catches.** A current-sense shunt whose I²R at the maximum current (including fault current up to the limit or fuse) exceeds its rating.

**Why it matters.** Shunts carry the full load current and sit in the power path; an overloaded shunt drifts with temperature (so the measurement drifts), heats the board under the sense amplifier, and fails open, which removes the load's path or the ground reference. The fault current matters: a shunt in front of a current limiter carries the limit, not the nominal load.

**Example.** A 10 mΩ shunt in a 1206 package rated 0.5 W in an 8 A path: 0.64 W, over the rating at room temperature already; at a 10 A fault limit it is 1 W. A 2512 shunt rated 1 W or more, or 5 mΩ with more amplifier gain (`ANA-15`), fixes it.

**How to check.** State the maximum current of the path with `nets.NET.current` in the project file. Behind a current limiter or a fuse, state the current that it lets through in a fault, because the check does not read that limit itself. Then compare I²R with the rating from the MPN, derated for temperature.

`max_shunt` (1 Ω) and `derating.resistor_p` (2) are chosen values, not datasheet limits.

**Fix.** A larger or higher-rated shunt, a lower value with more gain, or a shunt with Kelvin terminals in a package meant for power.

**References.** TI INA181 datasheet (SBOS793H) §8.1.2 "RSENSE and Device Gain Selection" ([ti.com/lit/ds/symlink/ina181](https://www.ti.com/lit/ds/symlink/ina181.pdf)); Vishay thin film chip resistor datasheet (derating).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-3"]`, or for one run with `--set RATE-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-3.max_shunt` | 1 ohm | a resistor below this value is a current shunt |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-3` reports on it.

### `rate-3_shunt_power`

<div class="berc-sheet" markdown>
![The test schematic rate-3_shunt_power](../../assets/schematics/rate-3_shunt_power.svg#only-light){ width="2768" }
![The test schematic rate-3_shunt_power](../../assets/schematics/rate-3_shunt_power-dark.svg#only-dark){ width="2768" }
</div>

```text
  warning    RATE-3 #akr    shunt R1 (10 mΩ) carries the 8 A of +5V_A and dissipates 640 mW, above the 500 mW it is rated for
                            part R1
                            related: net +5V_A
                            +5V_A current = 8 A (project rate-3_shunt_power.berc.toml nets."+5V_A".current)
                            R1 rated power (Power) = 500 mW (sch rate-3_shunt_power.kicad_sch)
                            derating.resistor_p = 2 (derived default derating.resistor_p)
                            fix: a shunt with a higher power rating, or a lower resistance with more amplifier gain
                            input in1:1fc6e7084e76c9ae
  warning    RATE-3 #f9v    shunt R2 (50 mΩ) carries the 3 A of /LOAD2_S and dissipates 450 mW, and a margin of 2× does not fit the 500 mW it is rated for
                            part R2
                            related: net /LOAD2_S
                            /LOAD2_S current = 3 A (project rate-3_shunt_power.berc.toml nets."/LOAD2_S".current)
                            SHUNT-R05-HALFWATT rated power = 500 mW (partdb parts.lock.toml SHUNT-R05-HALFWATT power (manual))
                            derating.resistor_p = 2 (derived default derating.resistor_p)
                            fix: a shunt with a higher power rating, or a lower resistance with more amplifier gain
                            input in1:cd9ffd6311417779
  warning    RATE-3 #78s    shunt R3 (10 mΩ) carries 4 A of the 8 A of /LOAD3_S and dissipates 160 mW, and a margin of 2× does not fit the 250 mW it is rated for
                            part R3
                            related: net /LOAD3_S
                            /LOAD3_S current = 8 A (project rate-3_shunt_power.berc.toml nets."/LOAD3_S".current)
                            R3 rated power (Power) = 250 mW (sch rate-3_shunt_power.kicad_sch)
                            derating.resistor_p = 2 (derived default derating.resistor_p)
                            fix: a shunt with a higher power rating, or a lower resistance with more amplifier gain
                            input in1:4b73073b40c0d14c
  warning    RATE-3 #tw1    shunt R4 (10 mΩ) carries 4 A of the 8 A of /LOAD3_S and dissipates 160 mW, and a margin of 2× does not fit the 250 mW it is rated for
                            part R4
                            related: net /LOAD3_S
                            /LOAD3_S current = 8 A (project rate-3_shunt_power.berc.toml nets."/LOAD3_S".current)
                            R4 rated power (Power) = 250 mW (sch rate-3_shunt_power.kicad_sch)
                            derating.resistor_p = 2 (derived default derating.resistor_p)
                            fix: a shunt with a higher power rating, or a lower resistance with more amplifier gain
                            input in1:1edfa47cb8794648
```

<!-- berc:generated-end -->
