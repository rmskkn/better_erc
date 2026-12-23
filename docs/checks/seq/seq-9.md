# `SEQ-9` Output capacitors not discharged at power-off for a part that needs a full power-on reset

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-8 |

**Missing:** parts without `power_off_volts`, load switches without `output_discharge`, the current of the loads.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, part data, signal following, power states.

<!-- berc:facts-end -->

**Looks at.** The supplies that firmware switches off, their capacitors and resistors to ground, the discharge inside the switch, and the voltage that a part's supply has to fall below (the part database, or the SD specification for a card in a socket).

**What it catches.** A switched rail feeding a part that needs its supply to fall below a low voltage (often a few hundred mV) before it powers up again, with no active or resistive discharge of the rail's capacitors.

**Why it matters.** With the switch off and only a sleeping load, the rail decays slowly; a quick off-on (a watchdog power cycle, a user replugging) starts the part from a half-powered state where its internal POR never fired. It boots with stale registers or not at all, and the "power cycle fixes it" recovery does not.

**Example.** A cellular modem on a rail switched by a PMOS, 100 µF bulk, a few µA in off state: the firmware's "power cycle the modem for 100 ms" leaves the rail at 2 V, and the modem stays hung. A load switch with quick output discharge (TPS22918 QOD) pulls it to 0 V in milliseconds.

**How to check.** Two kinds of parts have a known limit: a card in a socket (0.5 V in the SD specification) and a part with `power_off_volts` in the [part database](../../part-database.md). Take those behind a transistor, load switch or regulator that a pin of a programmable part switches. The capacitors on the rail discharge through the resistors to ground and through the switch's own `output_discharge`. The finding is there when no such path exists, or when the voltage takes longer than `off_time` to fall to the limit. The current of the loads is not counted, as it is not known in this state. A transistor has no discharge of its own. A load switch or regulator without the figure in the part database is not judged, and neither is a rail that another transistor pulls to ground. The result is a candidate for review: how long firmware keeps the supply off is not in the schematic. `off_time` (0.1 s) is a chosen value.

**Fix.** A load switch with quick output discharge, a discharge FET driven by the inverted enable, or a resistor sized for the needed time; a long enough off time in firmware.

**References.** SD Physical Layer Simplified Specification 9.10 §6.4.1.3 and §6.4.1.5 (below 0.5 V for at least 1 ms); SCPS201F table 7-2 (TCA9535); SLVA883 §3.3 (quick output discharge); TPS22918 §8.3.2 (QOD).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SEQ-9"]`, or for one run with `--set SEQ-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SEQ-9.card_off_volts` | 0.5 V | the voltage the supply of an SD card has to fall below in a power cycle (SD Physical Layer Simplified Specification 9.10 section 6.4.1.3) |
| `SEQ-9.off_time` | 0.1 s | how long firmware is taken to keep a supply off in a power cycle |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-9` reports on it.

### `seq-9_switched_supplies`

<div class="berc-sheet" markdown>
![The test schematic seq-9_switched_supplies](../../assets/schematics/seq-9_switched_supplies.svg#only-light){ width="3401" }
![The test schematic seq-9_switched_supplies](../../assets/schematics/seq-9_switched_supplies-dark.svg#only-dark){ width="3401" }
</div>

```text
  suggestion SEQ-9 #44r     /VDD_CARD1 keeps the charge of C1 (10 µF) when Q1 switches it off, and nothing but its loads discharges it: J1.4 (VDD) has to fall below 500 mV for a full power-on reset, which a short off time may not reach
                            net /VDD_CARD1, part Q1
                            related: part C1, part J1, pin J1.4
                            Q1 switches /VDD_CARD1 = by a pin (derived U1.3 (PA0) drives Q1.1 (G))
                            J1 off voltage = 500 mV (derived SEQ-9 default)
                            fix: a load switch with output discharge, a transistor that discharges the rail while the switch is off, or a resistor to ground sized for the off time
  suggestion SEQ-9 #sss     /VDD_CARD3 keeps the charge of C3 (10 µF) when Q3 switches it off, and it takes 1887 ms to discharge through R4: J3.4 (VDD) has to fall below 500 mV for a full power-on reset, which a short off time may not reach
                            net /VDD_CARD3, part Q3
                            related: part C3, part J3, part R4, pin J3.4
                            Q3 switches /VDD_CARD3 = by a pin (derived U1.5 (PA2) drives Q3.1 (G))
                            J3 off voltage = 500 mV (derived SEQ-9 default)
                            discharge by R4 = 100 kΩ (derived the resistors from the rail to ground)
                            off_time = 100 ms (derived SEQ-9 default)
                            fix: a load switch with output discharge, a transistor that discharges the rail while the switch is off, or a resistor to ground sized for the off time
  suggestion SEQ-9 #0bk     /VDD_EXP keeps the charge of C2 (10 µF) when Q2 switches it off, and nothing but its loads discharges it: U2.1 (VCC) has to fall below 700 mV for a full power-on reset, which a short off time may not reach
                            net /VDD_EXP, part Q2
                            related: part C2, part U2, pin U2.1
                            Q2 switches /VDD_EXP = by a pin (derived U1.4 (PA1) drives Q2.1 (G))
                            U2 off voltage = 700 mV (partdb builtin:ti/tca9535.toml TCA9535)
                            fix: a load switch with output discharge, a transistor that discharges the rail while the switch is off, or a resistor to ground sized for the off time
```

SEQ-9 also fires on the test schematics of other checks: `mem-12_card_power`.

<!-- berc:generated-end -->
