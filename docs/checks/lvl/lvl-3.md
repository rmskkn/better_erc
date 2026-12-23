# `LVL-3` I2C thresholds may allow skipping a translator

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-4, NET-7 |

**Missing:** translators with internal pull-ups only; parts without VIH data.

**Data it needs:** graph, part classes, rails, rail voltages, pin thresholds.

<!-- berc:facts-end -->

**Looks at.** The translators between two I2C buses, the pull-up rails on both sides, and the VIH of every part on the higher side, from the part database.

**What it catches.** An I2C translator between two domains where every device on the higher side would accept the lower side's levels, so one bus at the lower voltage would do.

**Why it matters.** Translators cost a part, board space and a failure mode (`LVL-4`, `LVL-9`, `LVL-11`). Plain I2C inputs use VIH = 0.7 · VDD, which a 1.8 V pull-up never meets on a 3.3 V device, but many parts state a fixed VIH (SMBus-style 1.35 V, or "1.26 V independent of VDD" in sensors with a separate VDDIO) or have a VDDIO pin that can sit on the 1.8 V rail. With those, the translator is dead weight.

**Example.** A 1.8 V SoC talks to a 3.3 V PMIC whose SDA/SCL are specified with VIH(min) = 1.3 V and an open-drain output: pull the bus up to 1.8 V and drop the PCA9306. Before doing so, check every other device on that segment: one plain 0.7 · VDD device at 3.3 V keeps the translator.

**How to check.** For each I2C translator found by `NET-4`, an IC or a MOSFET per line, read VIH of every device on the high side (`NET-7`) and compare it with the low-side pull-up voltage minus `margin`. Also check that no high-side device needs its pull-up at its own VDD for some other reason (a 5 V tolerance limit on the low side is then irrelevant, as the bus never exceeds the low rail).

The check reports nothing when a part on the high side has no VIH in the part database, when that side has a connector or a second translator, or when a side has no pull-up resistors on the board. Isolators are left out. The `margin` of 0.1 is a chosen value.

**Fix.** Remove the translator, pull the whole bus to the lower rail, and note the threshold assumption in the schematic so a later part swap does not break it.

**References.** UM10204 Table 10 (VIH, note 1 on fixed levels); SMBus thresholds as in [I2C-12](../i2c/i2c-12.md); AN10441 §1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-3"]`, or for one run with `--set LVL-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-3.margin` | 0.1 | how far below the lower rail every high threshold must be, as a fraction of that rail |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-3` reports on it.

### `lvl-3_dead_weight_translators`

<div class="berc-sheet" markdown>
![The test schematic lvl-3_dead_weight_translators](../../assets/schematics/lvl-3_dead_weight_translators.svg#only-light){ width="2556" }
![The test schematic lvl-3_dead_weight_translators](../../assets/schematics/lvl-3_dead_weight_translators-dark.svg#only-dark){ width="2556" }
</div>

```text
  suggestion LVL-3 #m3q     Q1 and Q2 translates I2C from +1V8 (1.8 V) to +5V (5 V), but U4 reads 1.2 V as high: one bus at 1.8 V would do without Q1 and Q2
                            net /SCL_AUX_H, net /SDA_AUX_H, part Q1, part Q2
                            related: net +1V8, net +5V, part U4
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U4.5 VIH = 1.2 V (partdb builtin:ti/tps55288.toml TPS55288)
                            U4.6 VIH = 1.2 V (partdb builtin:ti/tps55288.toml TPS55288)
                            fix: pull the whole bus up to +1V8 and drop Q1 and Q2, with a note on the sheet that a later part must accept that level
                            input in1:7fd412d3b2c52ac9
  suggestion LVL-3 #dgm     U1 translates I2C from +1V8 (1.8 V) to +3V3 (3.3 V), but U2 reads 1.2 V as high: one bus at 1.8 V would do without U1
                            net /SCL_PWR_H, net /SDA_PWR_H, part U1
                            related: net +1V8, net +3V3, part U2
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U2.5 VIH = 1.2 V (partdb builtin:ti/tps55288.toml TPS55288)
                            U2.6 VIH = 1.2 V (partdb builtin:ti/tps55288.toml TPS55288)
                            fix: pull the whole bus up to +1V8 and drop U1, with a note on the sheet that a later part must accept that level
                            input in1:57d7df0987a458ee
```

<!-- berc:generated-end -->
