# `SER-22` 1-Wire with parasitic power and only a weak pull-up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-10 |

**Missing:** a port that drives the line high.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** 1-Wire devices with part data and the net of their supply pin, the pull-ups of the data line and their rail, and the transistors, switches and ICs on the line.

**What it catches.** A 1-Wire bus with parasitically powered devices (VDD tied to GND, as the DS18B20 demands in that mode) and only the usual 4.7 kΩ pull-up, without a MOSFET that can pull the line hard to the rail.

**Why it matters.** A parasitic device takes its energy from the data line while it is high. A temperature conversion or EEPROM write draws up to 1.5 mA, which a 4.7 kΩ cannot deliver without the line sagging below what the device needs; conversions return the power-on value 85 °C or the device resets mid-write. Several sensors converting together make it worse, and above 100 °C leakage makes parasitic power unreliable.

**Example.** Four DS18B20 on a 10 m cable in parasite mode on an ESP32 GPIO with 4.7 kΩ to 3.3 V: 12-bit conversions read 85 °C on the far sensors. The datasheet asks for a strong pull-up switched on within 10 µs of a Convert T and held for the whole conversion.

**How to check.** A device with `[part.one_wire]` data whose supply pin is on a ground takes its current from the line. The voltage that the pull-ups leave at the highest current of one device must reach the lowest voltage that the device works at. Quiet when a transistor or a switch leads from the line to anything but a ground, when another IC such as a 1-Wire master is on the line, when no MCU, SoC or FPGA is, and when the voltage of the pull-up is not known. A port that drives the line high during a conversion is not visible in the schematic.

**Fix.** Power the devices from VDD (a third wire), or add a P-MOSFET strong pull-up driven by a GPIO; use a 1-Wire master (DS2482) that has one built in.

**References.** DS18B20 "Powering the DS18B20" (1.5 mA, 10 µs, Figure 6); Wikipedia, 1-Wire "Power supplies".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-22` reports on it.

### `ser-22_parasitic_power`

<div class="berc-sheet" markdown>
![The test schematic ser-22_parasitic_power](../../assets/schematics/ser-22_parasitic_power.svg#only-light){ width="2560" }
![The test schematic ser-22_parasitic_power](../../assets/schematics/ser-22_parasitic_power-dark.svg#only-dark){ width="2560" }
</div>

```text
  suggestion SER-22 #hbf    The 1-Wire line /TEMP_BUS is the only supply of U2 (VDD on ground) and U3 (VDD on ground), and its pull-up of 4.7 kΩ to 3.3 V leaves 0 V at the 1.5 mA that U2 takes in a conversion or a memory write: it needs 3 V
                            net /TEMP_BUS, part U2, part U3
                            U2 current without a supply = 1.5 mA (19-7487 DC electrical characteristics p. 2, powering the DS18B20 p. 7) (partdb builtin:adi/ds18b20.toml DS18B20)
                            U3 current without a supply = 1.5 mA (19-7487 DC electrical characteristics p. 2, powering the DS18B20 p. 7) (partdb builtin:adi/ds18b20.toml DS18B20)
                            fix: a third wire that supplies the devices, or a P-channel MOSFET from the rail to the line that the controller turns on for the length of a conversion; a port that drives the line high in that time does the same if it holds the voltage at this current
                            input in1:8b52606c28cc9977
```

<!-- berc:generated-end -->
