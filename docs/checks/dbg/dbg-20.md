# `DBG-20` No hardware way to reset or power-cycle bus peripherals after an MCU-only reset

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on `NET-8`, `NET-10` |

**Missing:** buses other than I2C, devices without part data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states, part data.

<!-- berc:facts-end -->

**Looks at.** The I2C buses with an MCU, SoC or FPGA, the reset, enable and shutdown pins of the devices on them, the power states of the board, and the I2C address and clock timeout (`i2c_timeout`) in the [part data](../../part-database.md).

**What it catches.** Peripherals on a bus (I2C above all) that have no reset pin driven by the MCU and sit on a rail the MCU cannot switch, so only a full power cycle resets them.

**Why it matters.** An I2C slave interrupted mid-byte by an MCU reset keeps holding SDA low, waiting for clocks that never come; the MCU comes back and finds the bus stuck. UM10204 describes the bus clear: the master sends up to nine clocks, and if the slave still holds SDA, the device needs a hardware reset or a power cycle. Without either, the board needs the user to pull the plug.

**Example.** An I2C fuel gauge on an always-on rail with no reset pin: after a watchdog reset during a read it holds SDA low; the firmware's nine-clock recovery works only if SCL is a GPIO that firmware can toggle, and if not, the battery has to be removed.

**How to check.** A device can stay stuck when its part data gives an I2C address but no clock timeout, nothing but resistors, capacitors and diodes is on its reset, enable and shutdown pins, and no pin on the board switches its supply. A device with a timeout frees the bus by itself.

A switch that a person operates does not count: it takes the whole board off. Devices without part data are not judged, and neither are those on a supply that is not followed back to a source. Other buses than I2C are not covered.

**Fix.** Wire peripheral resets to a GPIO, or put the peripherals on a load switch the MCU controls; make SCL a pin the firmware can bit-bang for the nine-clock recovery.

**References.** UM10204 §3.1.16 (bus clear); catalogue `IO-13`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-20` reports on it.

### `dbg-20_stuck_bus`

<div class="berc-sheet" markdown>
![The test schematic dbg-20_stuck_bus](../../assets/schematics/dbg-20_stuck_bus.svg#only-light){ width="2665" }
![The test schematic dbg-20_stuck_bus](../../assets/schematics/dbg-20_stuck_bus-dark.svg#only-dark){ width="2665" }
</div>

```text
  suggestion DBG-20 #8p4    U2 and U3 on I2C bus /I2C_A have no reset or enable that the board drives, and nothing switches their supply (+3V3): when a reset of U1 cuts a transfer off, a device that holds SDA low stays that way
                            net /SCL_A, net /SDA_A, part U2, part U3
                            related: net +3V3, part U1
                            U2 clock timeout = none in its part data (partdb builtin:ti/tca9535.toml TCA9535)
                            U3 clock timeout = none in its part data (partdb builtin:ti/tca6408a.toml TCA6408A)
                            fix: reset pins on a GPIO, or a load switch for the peripherals; at the least SCL on a pin that firmware can toggle by hand, to clock the device free
                            input in1:d87256421eff4ba6
```

DBG-20 also fires on the test schematics of other checks: `bkf-12_pull_ups_to_switched_rail`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-20_clock_stretching`, `seq-9_switched_supplies`.

<!-- berc:generated-end -->
