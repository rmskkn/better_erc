# `SER-17` Transceiver logic side on a different rail than the MCU pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, rail voltages, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The logic supply of each transceiver (VIO, or VCC without one), the supply of the MCU pins on its logic lines, and the levels both sides take.

**What it catches.** A transceiver (CAN, RS-485, RS-232, Ethernet PHY strap side) whose logic supply (VIO, VL, VCC1) is on a different rail than the MCU bank its TXD/RXD pins talk to.

**Why it matters.** The logic supply sets the RXD output high and the TXD input thresholds. VIO at 5 V drives 5 V into a 3.3 V pin that may not be 5 V tolerant, and backfeeds the MCU rail through its clamp diodes; VIO at 1.8 V next to a 3.3 V MCU gives RXD highs below the MCU's VIH. A 5 V-only transceiver without VIO has TTL inputs (3.3 V in is fine) but drives RXD to 5 V.

**Example.** A TCAN1042HV with VIO tied to the 5 V CAN supply because "the V means 5 V", talking to an STM32H7 on a pin that is not 5 V tolerant: RXD drives 5 V into the MCU. TI notes that the non-V variants drive RXD to VCC, so they need a 5 V tolerant input.

**How to check.** For each logic pin of a transceiver, take the rail of its VIO pin (or its VCC if it has none) and the rail of the MCU pin on the same line (`NET-5`, `NET-7`). Where the two voltages differ by more than 10 % (`voltage_tolerance`), judge the level each input gets, as `LVL-2` and `LVL-10` do. A line is wrong when the level is below the high threshold of the input, above its absolute maximum, or, without that figure, above its supply; the last case is an estimate.

These are right: TTL inputs that a 3.3 V MCU drives, an MCU pin whose part data says that it takes the voltage, a divider on RXD, and a translator between the two parts.

This check owns every level fault between the output of a transceiver or an MCU, SoC or FPGA and an input of the other, so `LVL-2` and `LVL-10` leave those lines out. A transceiver and an MCU give one finding, whatever the number of lines. A transceiver beside any other part, and a line that only a pull-up holds high, are `LVL-2`'s and `LVL-10`'s. The 10 %, and the 1 mA and 100 Ω that excuse a level (as in `LVL-10`), are chosen values.

**Fix.** VIO from the MCU's IO rail; a transceiver with a VIO pin when the bus supply differs from the logic.

**References.** TCAN1042H §9.3.7 (Digital Inputs and Outputs, VCC-only and VIO variants); SLLA337 §1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-17"]`, or for one run with `--set SER-17.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-17.voltage_tolerance` | 0.1 | how far the two supplies, or a level and the supply of the pin it reaches, may differ and still count as one voltage, as a fraction |
| `SER-17.ttl_high` | 2 V | the high threshold of an input with TTL levels: the most a part without data is taken to need |
| `SER-17.own_clamp_current` | 0.001 A | the current through a series resistor or divider that an input's own clamp diode takes without a finding |
| `SER-17.clamp_resistor` | 100 ohm | the least series resistance in front of a clamp diode on the board |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-17` reports on it.

### `ser-17_logic_supply`

<div class="berc-sheet" markdown>
![The test schematic ser-17_logic_supply](../../assets/schematics/ser-17_logic_supply.svg#only-light){ width="2961" }
![The test schematic ser-17_logic_supply](../../assets/schematics/ser-17_logic_supply-dark.svg#only-dark){ width="2961" }
</div>

```text
  error      SER-17 #j8y    The logic side of U2 is on +5V (5 V), the pins of U1 on +3V3 (3.3 V): U1.4 gets 5 V and takes 3.3 V (estimate)
                            net /CAN1_RX, net /CAN1_TX, part U1, part U2
                            related: net +3V3, net +5V, pin U1.4, pin U2.1
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U2.4 supply = +5V (derived the part's only supply)
                            U1.4 supply = +3V3 (derived the part's only supply)
                            U1.4 highest level = 3.3 V (assumed an input without part data takes no more than its supply)
                            fix: the transceiver's logic supply (VIO) from the MCU's I/O rail; a transceiver with a VIO pin where it has none
                            input in1:a3210dead7030f62
  error      SER-17 #747    The logic side of U6 is on +5V (5 V), the pins of U5 on +3V3 (3.3 V): U5.4 gets 5 V and takes 3.3 V (estimate)
                            net /CAN3_RX, part U5, part U6
                            related: net +3V3, net +5V, pin U5.4
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U6.4 supply = +5V (derived the part's only supply)
                            U5.4 supply = +3V3 (derived the part's only supply)
                            U5.4 highest level = 3.3 V (assumed an input without part data takes no more than its supply)
                            fix: the transceiver's logic supply (VIO) from the MCU's I/O rail; a transceiver with a VIO pin where it has none
                            input in1:a3210dead7030f62
  error      SER-17 #stt    The logic side of U10 is on +1V8 (1.8 V), the pins of U9 on +3V3 (3.3 V): U9.4 gets 1.8 V and reads a high from 2 V (estimate)
                            net /CAN5_RX, part U9, part U10
                            related: net +1V8, net +3V3, pin U9.4
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U10.4 supply = +1V8 (derived I/O supply by its pin name)
                            U9.4 supply = +3V3 (derived the part's only supply)
                            U9.4 high threshold = 2 V (assumed CMOS input: low below 0.3, high above 0.7 of the supply)
                            fix: the transceiver's logic supply (VIO) from the MCU's I/O rail; a transceiver with a VIO pin where it has none
                            input in1:79fbf1f0022a0804
```

SER-17 also fires on the test schematics of other checks: `pas-15_capacitors_that_reverse`.

<!-- berc:generated-end -->
