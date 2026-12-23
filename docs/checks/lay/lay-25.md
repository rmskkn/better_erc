# `LAY-25` Hot parts next to sensitive ones

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, RPT-2, NET-7 |

**Missing:** the heat of switching regulators, transistors and diodes; thermistors; slots, airflow, board edges.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, layout, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The linear regulators and series resistors whose current follows from the project file, and the distance from each to the crystals, oscillators, voltage references, ADCs and temperature sensors on the board.

**What it catches.** Parts that dissipate noticeable power (regulators, power resistors, FETs, LED drivers) placed next to parts whose accuracy depends on temperature: crystals and oscillators, voltage references, ADC front ends, temperature sensors.

**Why it matters.** Heat spreads through the board's copper. A temperature sensor next to an LDO measures the LDO; a reference next to a power resistor drifts with the load; a crystal's frequency shifts with its temperature. Errors like these show up as "the reading depends on what the board is doing".

**Example.** A TMP117 (±0.1 °C sensor) placed 3 mm from an LDO dissipating 0.3 W: the sensor reads the LDO's temperature rise. The TMP117 datasheet warns that even the I2C pull-up resistor can be a heat source and asks for some distance between it and the sensor.

**How to check.** Give the nets their current under `[nets]` in the project file. A linear regulator then turns (Vin − Vout) · I into heat, a resistor in series with a supply I² · R. The board is taken as a large sheet whose copper (`copper`, all layers together) spreads the heat evenly and whose two faces give it to still air, with the figures of AN-2020: 71.4 °C/W for a square of 35 µm copper, and 1 mW/°C for each cm² of a face. At a distance r from the part the board is then P · θ / 2π · K0(r · √(2 · h · θ)) warmer: with 70 µm of copper about 12 °C for each watt at 5 mm and 5 °C at 20 mm. A temperature sensor that gets more than `sensor_rise`, or another sensitive part that gets more than `rise`, is reported with the hot part. References, ADCs and sensors are known by the description of the part or its symbol. The estimate knows no slots, gaps in the pours, airflow or board edges. The heat of switching regulators, transistors and diodes needs a look by eye, and so do thermistors, which often sit at a hot part on purpose. The 5 °C of `rise` and the 1 °C of `sensor_rise` are chosen values.

**Fix.** Move the sensitive part away, cut the copper between them (a slot or a thermal gap in the pour), or move the hot part to the far side of the board.

**References.** TI AN-2020 (SNVA419C), *Thermal Design By Insight, Not Hindsight*, Table 1 ([ti.com/lit/an/snva419c](https://www.ti.com/lit/an/snva419c/snva419c.pdf)); TMP117 datasheet (SNOSD82D) §10.1 "Layout Guidelines" ([ti.com/lit/ds/symlink/tmp117](https://www.ti.com/lit/ds/symlink/tmp117.pdf)); TI SPRA953, *Semiconductor and IC Package Thermal Metrics*, Rev. D, §1 (RθJA depends mostly on the PCB, Table 1-1) ([ti.com/lit/an/spra953](https://www.ti.com/lit/an/spra953/spra953.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-25"]`, or for one run with `--set LAY-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-25.rise` | 5 °C | how much a hot part may warm the board at an oscillator, a crystal, a reference or an ADC |
| `LAY-25.sensor_rise` | 1 °C | how much a hot part may warm the board at a temperature sensor |
| `LAY-25.copper` | 70 µm | the thickness of all copper that spreads the heat, together: two full layers of 35 µm |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-25` reports on it.

### `lay-25_hot_neighbours`

<div class="berc-sheet" markdown>
![The test schematic lay-25_hot_neighbours](../../assets/schematics/lay-25_hot_neighbours.svg#only-light){ width="1946" }
![The test schematic lay-25_hot_neighbours](../../assets/schematics/lay-25_hot_neighbours-dark.svg#only-dark){ width="1946" }
</div>

```text
  suggestion LAY-25 #26a    U1 turns up to 850 mW into heat at the 500 mA of /+3V3_A and warms the board at the temperature sensor U2, 6 mm away, by about 9.5 °C and the crystal Y1, 6 mm away, by about 9.5 °C (estimate)
                            part U1
                            related: net /+3V3_A, part U2, part Y1
                            positions = middle to middle (pcb lay-25_hot_neighbours.kicad_pcb)
                            copper that spreads the heat = 70 µm (assumed LAY-25.copper)
                            /+5V voltage = 5 V (derived voltage from the net name)
                            /+3V3_A voltage = 3.3 V (partdb builtin:diodes/ap2112.toml AP2112)
                            rise = at most 5 °C (derived LAY-25 default)
                            sensor_rise = at most 1 °C (derived LAY-25 default)
                            /+3V3_A current = 500 mA (project lay-25_hot_neighbours.berc.toml nets."/+3V3_A".current)
                            fix: more distance, a slot or a gap in the pours between them, or less heat: a switching regulator, a lower input voltage
                            input in1:b9d448e359ad7973
```

<!-- berc:generated-end -->
