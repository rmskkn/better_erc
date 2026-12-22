# `CLK-11` 32.768 kHz crystal with a CL or ESR the low-power oscillator cannot drive

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The load capacitance (CL), series resistance (ESR) and shunt capacitance (C0) of a 32 kHz crystal, and the limits of the low-speed oscillator it is on, from the part database.

**What it catches.** A 32 kHz crystal whose CL (12.5 pF types) or ESR needs more oscillator gain than the part's low-speed oscillator gives at the drive setting the firmware uses.

**Why it matters.** Low-speed oscillators have gm of a few µA/V to tens of µA/V (AN2867 §3.4) and selectable drive levels (STM32G0B1 Table 43, LSEDRV). A 12.5 pF crystal is robust but needs a higher drive; a 6-7 pF one is low power but sensitive to noise (AN2867 §4.1, Figure 12). Picking the crystal without checking means an RTC that stops in the cold, or more battery current than planned.

**Example.** A 12.5 pF, 70 kΩ ESR watch crystal on an STM32 with the LSE left at its lowest drive: gmcrit exceeds the low-drive Gm_crit_max, the LSE starts on most boards and not on some.

**How to check.** better_erc (`erc_checks/src/clk/clk_11.rs`) takes the crystals below 100 kHz and the part whose oscillator pins they are on. CL comes from the crystal's fields, value or part data, ESR from an `ESR` field or the part data, C0 from the part data. Three limits come from the part database (`CFG-5`), and each one the part gives is compared:

- `low_speed_cap_load`, the highest CL.
- `low_speed_esr`, the highest ESR.
- `low_speed_gm_crit`, the highest critical gain. The crystal's is gmcrit = 4 · ESR · (2πF)² · (C0 + CL)² (AN2867). Without a stated C0 the result is too low, never too high.

Where the oscillator has several drive levels, the highest is assumed. Set `drive` to `lowest` if the firmware leaves the oscillator at its lowest level. A figure that neither the crystal nor the oscillator states is not judged.

**Fix.** A crystal from the vendor's compatible list (AN2867 Table 7), or a higher drive setting.

**References.** AN2867 §4.1, Table 5, Table 7; STM32G0B1 Table 43.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-11"]`, or for one run with `--set CLK-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-11.drive` | `highest` | the drive level the firmware sets the low-speed oscillator to, where it has several: highest, or lowest, which many parts start with |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-11` reports on it.

### `clk-11_low_speed_crystal`

<div class="berc-sheet" markdown>
![The test schematic clk-11_low_speed_crystal](../../assets/schematics/clk-11_low_speed_crystal.svg#only-light){ width="2196" }
![The test schematic clk-11_low_speed_crystal](../../assets/schematics/clk-11_low_speed_crystal-dark.svg#only-dark){ width="2196" }
</div>

```text
  warning    CLK-11 #4j3    crystal Y1 is more than the low-speed oscillator of U1 at U1.3 (PC14-OSC32_IN) and U1.4 (PC15-OSC32_OUT) drives: critical gain of 2.18 µA/V where it takes at most 1.5 µA/V; it may not start, or stop in the cold
                            part U1, part Y1
                            related: pin U1.3, pin U1.4
                            U1 highest critical gain = 1.5 µA/V (partdb builtin:st/stm32f410-f479.toml STM32F410 to STM32F479)
                            Y1 CL = 12.5 pF (partdb builtin:ecs/ecx-327.toml ECS-.327-34B)
                            Y1 ESR = 70 kΩ (partdb builtin:ecs/ecx-327.toml ECS-.327-34B)
                            Y1 C0 = 1.05 pF (partdb builtin:ecs/ecx-327.toml ECS-.327-34B)
                            fix: a crystal with a lower load capacitance or series resistance, or a higher drive level where the part has one
                            input in1:0d4855efb6a9f63d
  warning    CLK-11 #bnj    crystal Y4 is more than the low-speed oscillator of U4 at U4.45 (P0.26/AIN0/XL2) and U4.46 (P0.27/AIN1/XL1) drives: series resistance of 90 kΩ where it takes at most 80 kΩ; it may not start, or stop in the cold
                            part U4, part Y4
                            related: pin U4.45, pin U4.46
                            U4 highest series resistance = 80 kΩ (partdb builtin:nordic/nrf51822.toml nRF51822)
                            Y4 CL = 9 pF (sch clk-11_low_speed_crystal.kicad_sch)
                            Y4 ESR = 90 kΩ (sch clk-11_low_speed_crystal.kicad_sch)
                            fix: a crystal with a lower load capacitance or series resistance, or a higher drive level where the part has one
                            input in1:fd168d6ae8d8c013
```

<!-- berc:generated-end -->
