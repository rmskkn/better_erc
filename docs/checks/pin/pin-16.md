# `PIN-16` No undervoltage lockout on a power input whose source can sag

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2, NET-7 |

**Missing:** hysteresis against the cable's drop; batteries other than lithium; a supervisor on the output.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, project file: connectors.cable_length.

<!-- berc:facts-end -->

**Looks at.** Power inputs with a cable of `cable_min` or more in the project file (`cable_length`), the step-down and linear regulators on them, their undervoltage lockout (`uvlo` in the [part data](../../part-database.md)) and what holds their enable.

**What it catches.** A regulator that is still on when its input has fallen below its own output voltage: its undervoltage lockout is lower, and no divider on its enable stops it earlier.

**What it leaves out.** Lithium batteries, which are `BAT-6`'s, and other batteries. A regulator without `uvlo` in its part data. An enable that an MCU, a supervisor or any other part holds. An input behind a load switch or an eFuse. Boost converters, which hold their output from a low input. The hysteresis is not compared with the drop along the cable.

**Why it matters.** As the source sags, the regulator runs out of headroom and its output follows the input down; the MCU sees a slow brown-out and may write corrupt flash. With a high-impedance source the regulator turning on pulls the input below its threshold, turns off, lets it recover and turns on again: a restart loop that looks like a firmware crash. Hysteresis bigger than the drop at turn-on is what stops it.

**Example.** A board on 3 m of thin cable from a 12 V supply: at turn-on the load current drops 1.5 V across the cable, the buck's UVLO hysteresis is only 0.3 V, and the board chatters on and off until the bulk capacitors happen to carry it through. An AP64060 with its EN tied to VIN has only its internal UVLO (about 3.8 V) to define when it starts: enough for a USB supply, a decision to revisit if the board ever runs from a cable or a battery.

**How to check.** Set `cable_length` under `[connectors.REF]` in the project file; without it the check does not run. The stop voltage is the highest falling lockout threshold, or the input voltage at which a divider on the enable reaches the enable's `vih`, whichever is higher. Compare it with the regulator's output voltage. The 1 m of `cable_min` is a chosen value.

**Fix.** An EN-pin divider (with hysteresis resistor) to set the start and stop voltages, a supervisor driving EN, or an eFuse with adjustable UVLO.

**References.** SLVA769A §1 (the need for UVLO, battery applications), §3 (hysteresis and UVLO "bouncing", long cables); `BAT-6` for the battery-drain side.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-16"]`, or for one run with `--set PIN-16.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-16.cable_min` | 1 m | the cable length from which its resistance lets the input sag |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-16` reports on it.

### `pin-16_sagging_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-16_sagging_inputs](../../assets/schematics/pin-16_sagging_inputs.svg#only-light){ width="4420" }
![The test schematic pin-16_sagging_inputs](../../assets/schematics/pin-16_sagging_inputs-dark.svg#only-dark){ width="4420" }
</div>

```text
  warning    PIN-16 #pmm    U1 stays on down to 2.8 V on +12V_A by its own undervoltage lockout, but makes +5V_A of 4.984 V: when the 3 m cable at J1.1 (Pin_1) lets the input sag, the output sags with it instead of switching off
                            net +12V_A, part U1
                            related: net +5V_A, pin J1.1
                            cable length = 3 m (project pin-16_sagging_inputs.berc.toml connectors.J1.cable_length)
                            U1 undervoltage lockout = 2.8 V (datasheet SLVSAG7F table 7.5 p. 5, falling input voltage)
                            +5V_A voltage = 4.984 V (derived the reference of U1 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R11, R12)
                            fix: a divider with hysteresis from the input to the enable, a supervisor on the enable, or an eFuse with an adjustable lockout, set above the output voltage plus the converter's headroom
                            input in1:2b8d577d5f6dfd10
  warning    PIN-16 #txh    U2 stays on down to 3.6 V on +12V_B by the divider R23 and R24 on its enable, but makes +5V_B of 4.984 V: when the 3 m cable at J2.1 (Pin_1) lets the input sag, the output sags with it instead of switching off
                            net +12V_B, part U2
                            related: net +5V_B, part R23, part R24, pin J2.1
                            cable length = 3 m (project pin-16_sagging_inputs.berc.toml connectors.J2.cable_length)
                            U2 undervoltage lockout = 2.8 V (datasheet SLVSAG7F table 7.5 p. 5, falling input voltage)
                            +5V_B voltage = 4.984 V (derived the reference of U2 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R21, R22)
                            U2 enable threshold = 900 mV (partdb builtin:ti/tps62130.toml TPS6213x)
                            fix: a divider with hysteresis from the input to the enable, a supervisor on the enable, or an eFuse with an adjustable lockout, set above the output voltage plus the converter's headroom
                            input in1:63f9f09ba5404534
```

PIN-16 also fires on the test schematics of other checks: `pas-16_ceramic_bulk`, `pin-14_ringing_inputs`.

<!-- berc:generated-end -->
