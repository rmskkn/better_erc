# `ERR-1` Part with a known hardware erratum that touches this circuit

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, NET-7 |

**Missing:** parts without errata in the part data; BCM2835 clock stretching.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The errata in the part data of each part, with the circuit that each one shows in, and that circuit on the board.

**What it catches.** A part whose manufacturer documents a hardware erratum, used in a way the erratum affects. Not every erratum of the part, only those whose trigger is visible in the schematic:

| Erratum | Circuit |
|---|---|
| RP2350-E9, input leakage | A switch takes a GPIO to a supply, and no resistor of 8.2 kΩ or less takes it back to ground |
| STM32G0B1, G0C1, G431, G474, H725, L412, L422, L451, L452, L462: transitions on PC13 disturb the LSE oscillator | A crystal on PC14 and PC15 while PC13 carries a signal, on the packages the errata sheet names |
| STM32F103xC/D/E, I2C analog filter locks the BUSY flag | The MCU is wired as an I2C controller; a suggestion, because firmware works around it |
| USB251xB, glitch on SDA and SCL during power-up | The hub shares its bus with another part, and nothing holds its reset low while the supply rises |

**Why it matters.** Errata sheets are read once, when the part is chosen, if at all. The bugs they describe look like design faults on the bench and cost days: the circuit is right by the datasheet and still fails. The fix is usually a resistor, a pin choice or a firmware rule, cheap if known at schematic time and a rework if not.

**Example.** A user button connects a GPIO of an RP2350 to 3.3 V and relies on the internal pull-down. RP2350 erratum E9: a Bank 0 pad with its input enabled leaks up to about 120 µA once its voltage is between VIL and VIH, and holds itself near 2.2 V; the internal pull-down is far too weak to overcome that, so after a release the button may keep reading "pressed". An external pull-down cures it.

**How to check.** Match the part number against the errata in the part data (`[[part.erratum]]`, see [The part database](../../part-database.md#errata)) and look for the circuit that the erratum needs. An erratum that a later stepping fixes is left out when the order code names that stepping, and reported when it names none. The USB and CAN peripherals of the STM32F103 that share one SRAM are `MUX-7`. The clock stretching of the BCM2835 is not in the part data yet.

**Fix.** The workaround the erratum gives (for E9: an external pull-down of 8.2 kΩ or less, or firmware that clears the pad's input enable between reads, which removes the leakage; fixed in silicon A3), a different pin or part, or a firmware rule recorded in the pin map.

**References.** RP2350 §D.5.1 "RP2350-E9"; ES0340 §2.9.7; ES0387 §2.2.9; ES0430 and ES0431 §2.2.8; ES0456 §2.2.9; ES0491 §2.2.6; ES0548 and ES0549 §2.2.6; DS80000627D module 3.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ERR-1` reports on it.

### `err-1_errata_in_the_circuit`

<div class="berc-sheet" markdown>
![The test schematic err-1_errata_in_the_circuit](../../assets/schematics/err-1_errata_in_the_circuit.svg#only-light){ width="2611" }
![The test schematic err-1_errata_in_the_circuit](../../assets/schematics/err-1_errata_in_the_circuit-dark.svg#only-dark){ width="2611" }
</div>

```text
  warning    ERR-1 #5j0     U1 has erratum RP2350-E9, which touches this circuit: U1.79 (GPIO2) and U1.80 (GPIO3) switched to a supply by SW1 and SW2 with no pull-down of 8.2 kΩ or less; once the switch opens, the input leaks up to 120 µA and can stay at about 2.2 V, which the internal pull-down does not overcome
                            part U1
                            related: part SW1, part SW2, pin U1.79, pin U1.80
                            U1 erratum = RP-008373-DS-4 section D.5.1 p. 1359 (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: an external pull-down of 8.2 kΩ or less, stepping A3 or later, or firmware that enables the input only while it reads the pin
                            input in1:0a4e737dcaadee31
  warning    ERR-1 #fxm     U4 has erratum 2.2.8, which touches this circuit: U4.2 (PC13), U4.3 (PC14-OSC32_IN) and U4.4 (PC15-OSC32_OUT) in use beside crystal Y4 at U4.3 (PC14-OSC32_IN) and U4.4 (PC15-OSC32_OUT); each edge on it disturbs the 32 kHz oscillator, and the clock runs wrong
                            part U4
                            related: part Y4, pin U4.2, pin U4.3, pin U4.4
                            U4 erratum = ES0430 section 2.2.8 p. 10 (partdb builtin:st/stm32g474.toml STM32G474)
                            fix: a signal on it that keeps its level while the crystal runs, or another pin for the signal
                            input in1:7626750ea6d4aa3f
  warning    ERR-1 #a2q     U7 has erratum module 3, which touches this circuit: U7.22 (SDA/SMBDATA/NON_REM1), U7.24 (SCL/SMBCLK/CFG_SEL0) and U7.26 (RESET_N) on a bus with U8, U9 and U10, and nothing holds U7.26 (RESET_N) low while the supply rises; while its supply rises it pulls the bus low for a moment, which can upset the state of the other parts there
                            part U7
                            related: part U8, part U9, part U10, pin U7.22, pin U7.24, pin U7.26
                            U7 erratum = DS80000627D module 3 p. 3 (partdb builtin:microchip/usb251xb.toml USB251xB)
                            fix: RESET_N held low through power-up: 100 kΩ to 3.3 V with 220 nF to ground, or a controller that drives it
                            input in1:45b0eb03e5734dd8
  suggestion ERR-1 #z0c     U10 has erratum 2.9.7, which touches this circuit: U10.58 (PB6) and U10.59 (PB7) wired as an I2C controller; after a power-on reset or an ESD event the analog filter can keep the BUSY flag set, and the controller sends no start condition; no reset clears it
                            part U10
                            related: pin U10.58, pin U10.59
                            U10 erratum = ES0340 section 2.9.7 p. 23 (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            fix: firmware that toggles SCL and SDA as open-drain outputs before it sets the peripheral up, then resets it with SWRST
                            input in1:4ab09055a75fe10e
```

<!-- berc:generated-end -->
