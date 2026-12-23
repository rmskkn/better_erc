# `RATE-5` MOSFET power dissipation estimate

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on CFG-2, CFG-5, RPT-4 |

**Missing:** switching losses, dual FETs, parallel FETs to ground, gates with an unknown state.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The stated current through a MOSFET that switches a supply or a load to ground, its gate voltage when on, its on-resistance at that drive, its thermal resistance and its highest junction temperature.

**What it catches.** A MOSFET whose estimated dissipation (conduction I²·Rds(on), plus switching losses in a converter) raises its junction above the rated temperature with its package and copper.

**Why it matters.** Rds(on) is quoted at 10 V gate drive and 25 °C; at 3.3 V drive and a hot junction it can be several times higher, and dissipation rises with it. A small SOT-23 FET that switches 2 A "easily" on the datasheet's front page runs at well above 100 °C on a real board. The FET then fails, or its Rds(on) runs away.

**Example.** An SOT-23 load switch with 50 mΩ at 4.5 V gate drive carrying 2 A: 0.2 W, and with Rds(on) rising about 1.5× at a hot junction, 0.3 W; at a junction-to-ambient resistance around 200 °C/W (typical for SOT-23 on modest copper, compare SPRA953) that is 60 °C above ambient.

**How to check.** The current is `current` under `[nets.NET]` in the project file: of the rail behind a high-side switch, or of the drain net of a low-side one. The gate voltage comes from the pins and resistors that drive the gate. The on-resistance is the datasheet's maximum at the highest gate voltage it is specified for that the drive reaches, times `hot_ohms` (1.5) for a hot junction. The AO3400A, for one, goes from 26.5 mΩ at 25 °C to 38 mΩ at 125 °C, a factor of 1.43 at the maximum and 1.56 at the typical value.

I²·R times the thermal resistance from junction to ambient, on top of the hottest `ambient` of the project (25 °C when none is stated, a chosen value), must not exceed the highest junction temperature. The thermal resistance holds for the datasheet's board, often a square inch of copper, so a small footprint gets hotter than this says.

Switching losses are not counted, so a converter's MOSFETs are left out. The check says nothing about a gate whose level is not fully known, about a package with two MOSFETs, about MOSFETs in parallel from one net to ground, whose share of the current is not known, or about a MOSFET without these figures in the part database.

**Fix.** A FET with lower Rds(on) at the actual gate drive, more gate drive, a larger package or more copper.

**References.** SPRA953 §1 (RθJA depends strongly on the PCB); SLVA477 §2 (peak switch current in a buck converter); AO3400A datasheet, electrical characteristics (RDS(ON) at TJ = 125 °C); AoE3 chapter 3 (FET switches) and chapter 9.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-5"]`, or for one run with `--set RATE-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-5.ambient` | 25 °C | the ambient temperature when the project file states none |
| `RATE-5.hot_ohms` | 1.5 | the on-resistance of a MOSFET with a hot junction over the one at 25 °C |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-5` reports on it.

### `rate-5_mosfet_heat`

<div class="berc-sheet" markdown>
![The test schematic rate-5_mosfet_heat](../../assets/schematics/rate-5_mosfet_heat.svg#only-light){ width="2753" }
![The test schematic rate-5_mosfet_heat](../../assets/schematics/rate-5_mosfet_heat-dark.svg#only-dark){ width="2753" }
</div>

```text
  warning    RATE-5 #6n0    Q1 (AO3401A) carries the 3 A of +5V_A with 5 V at its gate: up to 60 mΩ, 1.5 times that when hot, turn into 810 mW, and at 60 °C ambient that puts its junction at about 161 °C, above the 150 °C it may reach (estimate)
                            net /GATE1, part Q1
                            related: net +5V, net +5V_A, pin U1.3
                            Q1 type = P-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            Q1 on-resistance from 4.5 V at the gate = 60 mΩ (datasheet AO3401A p. 2)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q1 thermal resistance = 125 °C/W (datasheet AO3401A p. 1, SOT-23, steady state, 1 in² of 2 oz copper)
                            Q1 highest junction temperature = 150 °C (datasheet AO3401A p. 1)
                            ambient = 60 °C (project rate-5_mosfet_heat.berc.toml intent.ambient)
                            +5V_A current = 3 A (project rate-5_mosfet_heat.berc.toml nets."+5V_A".current)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:5cae7bf407c98ea8
  warning    RATE-5 #5rr    Q3 (AO3400A) carries the 4 A of /DRAIN3 with 3.3 V at its gate: up to 48 mΩ, 1.5 times that when hot, turn into 1.15 W, and at 60 °C ambient that puts its junction at about 204 °C, above the 150 °C it may reach (estimate)
                            net /GATE3, part Q3
                            related: net /DRAIN3, net GND, pin U1.5
                            Q3 type = N-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q3 on-resistance from 2.5 V at the gate = 48 mΩ (datasheet AO3400A p. 2, at 2.5 V)
                            on-resistance when hot = 1.5 (assumed RATE-5.hot_ohms)
                            Q3 thermal resistance = 125 °C/W (datasheet AO3400A p. 1, SOT-23, steady state, 1 in² of 2 oz copper)
                            Q3 highest junction temperature = 150 °C (datasheet AO3400A p. 1)
                            ambient = 60 °C (project rate-5_mosfet_heat.berc.toml intent.ambient)
                            /DRAIN3 current = 4 A (project rate-5_mosfet_heat.berc.toml nets."/DRAIN3".current)
                            fix: a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it
                            input in1:dc715cab5822aa1b
```

<!-- berc:generated-end -->
