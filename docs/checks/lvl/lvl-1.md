# `LVL-1` Pull-up, divider or other circuitry to a different voltage level

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, IMP-10 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin thresholds, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Lines of IC pins with a resistor to a rail: the level that the resistors give while nothing drives, against the absolute maximum, the high threshold and the supply of each pin. Pin data comes from the part database; without a limit for a pin the check is quiet on it.

**What it catches.** A pull-up, pull-down divider, LED or other passive network on a pin that ends on a rail other than the one that powers that pin's IO bank: a 3.3 V pull-up on a 1.8 V pin, a divider from 5 V into a 3.3 V ADC input, a pull-up to the far side's rail on the near side of a translator.

**Why it matters.** The pin's ESD diode to its own supply clamps the higher level, so current flows from the higher rail through the resistor into the lower rail. That back-powers the lower domain when it is off, lifts it when it is lightly loaded, and puts the pin above its absolute maximum. A pull-up on a push-pull output to a higher rail also drives current back through the output's P-channel FET whenever the output is high (SCEA035A §3.2). The level itself "works" on the bench, which is why it survives review.

**Example.** A LAN8720A PHY run with VDDIO = 1.8 V, its `nRST` pulled up with 10 kΩ to `+3V3` because the reference schematic used a 3.3 V VDDIO: 150 µA flow into the 1.8 V rail through the input clamp, and the pin sits above VDDIO + 0.3 V for its whole life.

**How to check.** For every signal, solve the network of its resistors, ferrites and fuses with each rail at its voltage (`NET-5`). Three results are findings:

- The level is above the absolute maximum of an input or two-way pin, and at least `current_min` (10 µA) can flow into it. A clamp on the board behind `clamp_resistor` (100 Ω) or more is accepted, as in `LVL-10`.
- The level is more than `above_supply` (0.3 V) above the supply of a push-pull output, and at least `current_min` flows back: a warning.
- The level is more than `above_supply` above the supply of a translator's pin with a pull-up inside, which carries at least `current_min` back into that supply: a warning.
- The level is below the high threshold of an input that nothing else drives. A line with a resistor to ground is not judged this way.

The 10 µA, 0.3 V and 100 Ω are chosen values.

The supply of a pin on a part with several comes from part data (`NET-7`). Not judged: lines of open-drain outputs and I2C (`LVL-2`, `LVL-10`), a driver that is itself too high for the input (`LVL-10`), enables of converters (`RAIL-15`), dividers into an ADC (`ANA-13`, `ANA-20`), and LEDs or other parts that are not resistors.

**Fix.** Pull to the pin's own bank rail; across domains use a translator, an open-drain buffer with the pull-up on the receiving side, or a divider sized for the lower side.

**References.** SCEA035A §3.2; AN4899 §6.2; Wikipedia, Logic level.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-1"]`, or for one run with `--set LVL-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-1.current_min` | 0.00001 A | the least current from the higher rail into the pin's supply that counts |
| `LVL-1.above_supply` | 0.3 V | how far a pull-up may go above the supply of a push-pull output |
| `LVL-1.clamp_resistor` | 100 ohm | the least series resistance in front of a clamp diode on the board |
| `LVL-1.ttl_high` | 2 V | the high threshold taken at most for an input without one in the part data |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-1` reports on it.

### `lvl-1_foreign_pull_ups`

<div class="berc-sheet" markdown>
![The test schematic lvl-1_foreign_pull_ups](../../assets/schematics/lvl-1_foreign_pull_ups.svg#only-light){ width="2558" }
![The test schematic lvl-1_foreign_pull_ups](../../assets/schematics/lvl-1_foreign_pull_ups-dark.svg#only-dark){ width="2558" }
</div>

```text
  error      LVL-1 #tyc     R1 to +5V puts 5 V on U1.14 (SER), above the absolute maximum of 3.8 V
                            net /BUTTON_HIGH, part U1
                            related: net +3V3, net +5V, part R1, pin U1.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U1.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U1.14 absolute maximum = 3.8 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: the resistor to the rail that supplies the pin, or a divider sized for it
                            input in1:003cdc3e591fea85
  error      LVL-1 #9hr     R6 to +1V8 puts 1.8 V on U6.14 (SER), below the 2.31 V that the pin needs for a high
                            net /BUTTON_LOW, part U6
                            related: net +1V8, net +3V3, part R6, pin U6.14
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U6.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U6.14 high threshold = 2.31 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: the resistor to the rail that supplies the pin
                            input in1:33c7ec6626bbf078
  error      LVL-1 #grm     R3 to +5V puts 4.31 V on U3.14 (SER), above the absolute maximum of 3.8 V
                            net /DIVIDED_HIGH, part U3
                            related: net +3V3, net +5V, part R3, pin U3.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U3.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U3.14 absolute maximum = 3.8 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: the resistor to the rail that supplies the pin, or a divider sized for it
                            input in1:0ab66b69a26fbdc0
  warning    LVL-1 #12z     R13 to +3V3 puts 3.3 V on U13.4 (A1), above the 1.8 V behind the pull-up inside this pin: while the line is high, current flows back into that supply
                            net /OD_A, part U13
                            related: net +1V8, net +3V3, part R13, pin U13.4
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U13.4 supply = +1V8 (partdb builtin:ti/txs0102.toml TXS0102)
                            U13.4 supply of the pull-up inside = 1.8 V (partdb builtin:ti/txs0102.toml TXS0102)
                            fix: the resistor to the rail that supplies this side of the translator, or none beside the pull-up inside
                            input in1:ade7a341a18851c2
  warning    LVL-1 #fyk     R5 to +5V puts 5 V on U4.4 (Y), above the 3.3 V that supplies this output: while it is high, current flows back into its supply
                            net /STATUS, part U4
                            related: net +3V3, net +5V, part R5, pin U4.4
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U4.4 supply = +3V3 (derived the part's only supply)
                            fix: the resistor to the rail that supplies the output, an open-drain output, or a translator
                            input in1:a8a139da08e5d682
```

LVL-1 also fires on the test schematics of other checks: `mux-8_tolerant_pins`, `rf-8_dc_feeds`.

<!-- berc:generated-end -->
