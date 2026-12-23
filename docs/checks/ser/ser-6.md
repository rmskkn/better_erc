# `SER-6` Not the whole bus is connected to a device

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The clock, data and chip-select pins of each SPI slave, what they reach (also through series parts, switches and translators), and the same pins of the other slaves on the bus.

**What it catches.** An SPI slave with its clock, data input or data output open while another slave of the same bus has that line connected. Also a slave on a bus whose chip select nothing drives: open, or with only its pull-up.

**Why it matters.** It is the per-device side of `SER-5`: the MCU has MISO, three slaves share it, the fourth slave's SDO pin is left open. The bus works for three devices and the fourth reads 0xFF; nobody suspects the schematic because the bus "works".

**Example.** Two sensors on one SPI bus: the second one's `SDO` pin is left open because on the breakout board it was the I2C address strap, so in SPI mode its data never reaches MISO.

**How to check.** SPI slaves that share a clock or data net form a bus. For each line of the bus, a slave whose pin reaches no other chip, connector or test point is reported when another slave's pin does. Pins of the same line on other slaves do not count as the other end. A line that no slave has is `SER-5`'s, one finding for the bus. A chip select is judged per device: it is reported when the clock and a data line are connected and nothing can drive the select. It is not reported on a part that has an I2C side too, where an idle select chooses that mode, and one held low is `SER-2`'s. Pins with a no-connect flag, inputs held by a resistor and the data outputs of a daisy chain are left out. The finding is an estimate, as the pin may be left open on purpose.

**Fix.** Wire the missing pin; for dual-mode parts (I2C/SPI) check the pin names for the mode used. If the line is not used, put a no-connect flag on the pin.

**References.** Wikipedia, Serial Peripheral Interface "Multidrop configuration".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-6` reports on it.

### `ser-6_device_left_out`

<div class="berc-sheet" markdown>
![The test schematic ser-6_device_left_out](../../assets/schematics/ser-6_device_left_out.svg#only-light){ width="2528" }
![The test schematic ser-6_device_left_out](../../assets/schematics/ser-6_device_left_out-dark.svg#only-dark){ width="2528" }
</div>

```text
  error      SER-6 #z5j     U4.4 (SDO) reaches no other part, while U2.2 (SO/IO_{1}), U3.4 (SDO) and U5.2 (SO/IO_{1}) on the same SPI bus has its data output connected: nothing reads what the slave answers (estimate)
                            pin U4.4
                            related: pin U2.2, pin U3.4, pin U5.2
                            U4.4 (SDO) = meant to be used (assumed a bus pin without a no-connect flag is in use)
                            fix: connect the pin to the bus, or put a no-connect flag on it if the line is not used
  error      SER-6 #f3r     U5.6 (SCLK) reaches no other part, while U2.6 (SCLK), U3.2 (SCLK), U4.2 (SCLK) and U7.2 (SCLK) on the same SPI bus has its clock connected: the slave gets no clock (estimate)
                            pin U5.6
                            related: pin U2.6, pin U3.2, pin U4.2, pin U7.2
                            U5.6 (SCLK) = meant to be used (assumed a bus pin without a no-connect flag is in use)
                            fix: connect the pin to the bus, or put a no-connect flag on it if the line is not used
  error      SER-6 #pkt     U6.1 (CS) reaches nothing that can select it, while the clock and data of its SPI bus are connected: the slave never answers (estimate)
                            pin U6.1
                            U6.1 (CS) = meant to be used (assumed a bus pin without a no-connect flag is in use)
                            fix: connect the chip select to the controller
```

SER-6 also fires on the test schematics of other checks: `lvl-15_mosfet_on_fast_lines`.

<!-- berc:generated-end -->
