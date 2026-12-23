# `BKF-8` I2C device on a rail that can be off

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-8, NET-4 |

**Data it needs:** graph, part classes, rails, rail voltages, pin roles, power states.

<!-- berc:facts-end -->

**Looks at.** The I2C buses with their pull-ups, the supply of each device, and which rails can be off while others are on.

**What it catches.** A device on an I2C bus whose supply can be off while the pull-ups stay on, where no part data tells what SCL and SDA do without a supply. The clamp diode is then assumed, as most CMOS parts have it, and the finding is an estimate. Where the data says that a pin has the diode, `I2C-11` reports the bus as an error.

**Why it matters.** The off device's SCL/SDA clamps hold both lines at about one diode drop above its dead rail, so the whole bus stays low and every other device becomes unreachable: an off sensor kills the always-on RTC. The I2C page has the full story under `I2C-11`.

**Example.** A board-ID EEPROM on a switched `+3V3_PERIPH` rail sharing the bus with the always-on RTC and PMIC: with peripherals off to save power, the RTC alarm can no longer be read or set.

**How to check.** For each bus segment, the devices whose supply is off in a power state where the rail of the pull-ups is on, unless their bus pins are fail-safe. The datasheet settles it: a limit on SCL and SDA of VDD + 0.3 V means a clamp diode, one of 5.5 V whatever the supply means none.

**Fix.** Move the device to an always-on rail, or behind a bus switch or buffer that opens with its rail.

**References.** Catalogue `I2C-11` and its [detail section](../i2c/i2c-11.md); SZZA036 §4.6.20 (Ioff parts are the exception).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-8` reports on it.

### `bkf-8_device_off_on_live_bus`

<div class="berc-sheet" markdown>
![The test schematic bkf-8_device_off_on_live_bus](../../assets/schematics/bkf-8_device_off_on_live_bus.svg#only-light){ width="2667" }
![The test schematic bkf-8_device_off_on_live_bus](../../assets/schematics/bkf-8_device_off_on_live_bus-dark.svg#only-dark){ width="2667" }
</div>

```text
  warning    BKF-8 #p55     I2C bus /A_I2C: +3V3_SENS is off when U2.3 (PA0) switches off U3.3 (EN), while R1 and R2 pull the bus up to +3V3: the clamp diodes of U4.3 (SCL) and U4.4 (SDA) feed +3V3_SENS from the bus and hold it low, and no transfer works for U2 and U6 (estimate)
                            net +3V3_SENS, net /A_SCL, net /A_SDA
                            related: net +3V3, part R1, part R2, part U2, part U3, part U6, pin U2.3, pin U3.3, pin U4.3, pin U4.4
                            +3V3_SENS off while +3V3 is on = +3V3_SENS off (derived power state `+3V3_SENS off`)
                            U4.3 without supply = clamps to its supply (assumed a CMOS pin has a clamp diode to its supply)
                            U4.4 without supply = clamps to its supply (assumed a CMOS pin has a clamp diode to its supply)
                            fix: check the datasheet's limit on SCL and SDA at VDD = 0 V; without fail-safe pins, an always-on rail, or a bus switch that opens with the rail
                            input in1:263a86f10084358a
```

<!-- berc:generated-end -->
