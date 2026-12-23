# `BKF-10` Level shifter whose pull-ups feed an unpowered target

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-4, NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Translators whose part data gives their lines internal pull-ups, the default level of their output enable, and the connectors their lines go to.

**What it catches.** A translator or buffer with internal pull-ups (TXS010x class: 10 kΩ per line, on while OE is high) whose target side faces a device that may be off while the translator is powered and enabled.

**Why it matters.** The pull-ups go to the translator's own supply for that side, which this board powers. With the target off, each line is held high through 10 kΩ into the target's input clamps: the target is fed through its signal pins.

**Example.** A TXS0102 connects an MCU to the SWD lines of a device under test. With OE high, its internal pull-ups hold the target's lines high and feed an unpowered target (and they load any ADC input on the same lines). Push-pull translators with a DIR per line have no such pull-ups.

**How to check.** Take the translators with internal pull-ups (`NET-7`, part database) whose outputs are on from power-up: no output enable, or one tied or pulled to its active level. Follow their lines through at most two series parts to a connector. A connector with no contact on a rail, also not through a ferrite, a fuse, a switch or a resistor up to `supply_ohms_max` (10 Ω), brings the device behind it no supply. That device has one of its own and may be off, so the finding is an estimate. A target on the same board whose rail is switched off is not judged. `supply_ohms_max` (10 Ω) is a chosen value.

**Fix.** Keep OE low while the target is off (the TXS0102 disables its pull-ups with OE low), or use a translator without internal pull-ups and with Ioff.

**References.** TXS0102 §7.3.5 "Pullup or Pulldown Resistors on I/O Lines" (internal 10 kΩ, disabled with OE low), §7.3.4 "Enable and Disable", §5.5 (Ioff).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BKF-10"]`, or for one run with `--set BKF-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BKF-10.supply_ohms_max` | 10 ohm | the largest resistor between a rail and a connector contact that still makes it a supply contact |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-10` reports on it.

### `bkf-10_translator_pull_ups`

<div class="berc-sheet" markdown>
![The test schematic bkf-10_translator_pull_ups](../../assets/schematics/bkf-10_translator_pull_ups.svg#only-light){ width="2299" }
![The test schematic bkf-10_translator_pull_ups](../../assets/schematics/bkf-10_translator_pull_ups-dark.svg#only-dark){ width="2299" }
</div>

```text
  warning    BKF-10 #2s1    U2 pulls U2.7 (B1) and U2.8 (B2) up to +3V3 inside, and J2 takes them off the board without a supply: a device there that is off is fed through its signal pins (U2.6 (OE) on +1V8 turns its outputs on from power-up) (estimate)
                            part J2, part U2
                            related: net +1V8, net +3V3, pin U2.6, pin U2.7, pin U2.8
                            U2 pull-ups = SCES640L section 7.3.5 p. 17, off with OE low (partdb builtin:ti/txs0102.toml TXS0102)
                            supply behind J2 = its own (assumed a device on a connector without a supply contact has a supply of its own)
                            fix: the output enable held off until the device behind the connector has its supply, or a translator without internal pull-ups whose pins stand a voltage without supply
                            input in1:75f28327f0ee1fcd
  warning    BKF-10 #fe3    U3 pulls U3.7 (B1) and U3.8 (B2) up to +3V3 inside, and J3 takes them off the board without a supply: a device there that is off is fed through its signal pins (U3.6 (OE) on /OE_3 turns its outputs on from power-up) (estimate)
                            part J3, part U3
                            related: net +3V3, net /OE_3, pin U3.6, pin U3.7, pin U3.8
                            U3 pull-ups = SCES640L section 7.3.5 p. 17, off with OE low (partdb builtin:ti/txs0102.toml TXS0102)
                            supply behind J3 = its own (assumed a device on a connector without a supply contact has a supply of its own)
                            fix: the output enable held off until the device behind the connector has its supply, or a translator without internal pull-ups whose pins stand a voltage without supply
                            input in1:75f28327f0ee1fcd
```

BKF-10 also fires on the test schematics of other checks: `lvl-11_loaded_shifters`, `lvl-13_output_enables`, `lvl-1_foreign_pull_ups`.

<!-- berc:generated-end -->
