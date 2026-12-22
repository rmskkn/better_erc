# The part database

The part database holds facts from datasheets for each part: supply ranges, absolute maximum ratings, thresholds, and the capacitors and resistors that a pin requires. A check that compares a circuit with a datasheet limit reads the limit here, so no part number and no limit is written in a check. This page is for anyone who adds a part, to better_erc or to one project.

The database is a set of TOML files, one for each part family, in [`erc_parts/parts`](https://github.com/romixlab/better_erc/tree/main/erc_parts/parts). They are sorted into one directory for each maker and embedded in the program. A project adds its own parts in the directory `parts/` beside its project file.

## An entry

This file describes a fictional regulator family:

```toml
[docs]
DS1234 = "Example Semiconductor EX100, DS1234 Rev. 3, May 2024"

[[part]]
name = "EX100"
match = ["EX100*"]

[part.figures]
vin = { min = 2.0, max = 5.5, doc = "DS1234 table 6.3 p. 4" }
vin_abs_max = { max = 6.0, doc = "DS1234 table 6.1 p. 4" }

[[part.pin]]
names = ["EN"]
supply = "IN"
abs_max = { above_supply = 0.3 }
vih = { volts = 0.9 }
vil = { volts = 0.4 }
when_open = "forbidden"
doc = "DS1234 table 6.1 p. 4, table 6.5 p. 5"

[[part.required]]
pins = ["BST"]
kind = "capacitor"
to = { pin = "SW" }
value = { typ = 100e-9, doc = "DS1234 section 8.2 p. 11" }
doc = "DS1234 p. 3"

[[part.variant]]
match = ["EX10033*"]
figures.vout = { min = 3.234, typ = 3.3, max = 3.366, doc = "DS1234 table 6.5 p. 5" }
```

`[docs]` lists the documents of the file. Each key is a document's ID, preferably its printed number, and the text gives the maker, the parts, the revision and the date.

Each `[[part]]` table is an entry. Only `name` is always required, and no two entries have the same name. An entry with variants may leave out `match`.

All values are in SI base units: volts, amperes, farads, ohms, hertz, seconds. Ratings of P-channel MOSFETs are magnitudes, without a sign.

### The source of each value

Every `doc` starts with an ID from `[docs]`, followed by the table, section or page. Page numbers count the pages of the PDF file. A condition that changes the meaning of the value, such as a temperature or a pulse shape, goes at the end.

A value that the datasheet does not state is left out. A check that needs it then reports nothing for the part.

## Figures

`[part.figures]` holds the values that belong to the part as a whole. A figure has `min`, `typ` and `max`, as many as the datasheet gives. For some keys one of them is always required, because checks read the limit there.

| Key | Unit | Required | Meaning |
|---|---|---|---|
| `adc_in_max` | V | `max` | The absolute maximum of an MCU pin that its ADC reads, which can be lower than that of the digital input |
| `adc_sample_cap` | F | | The sampling capacitance of an MCU's ADC |
| `adc_source_ohms` | Ω | `max` | The highest source resistance that an MCU's ADC converts at 12 bits, with its longest sampling time. Where silicon revisions differ, the lowest, with the revision in `doc` |
| `cap_load` | F | | A crystal's specified load capacitance |
| `cap_load_max` | F | `max` | The load capacitance that an amplifier's output is stable with |
| `clamp_current` | A | `max` | The pulse current that `clamp_voltage` is given at |
| `clamp_pulse` | s | `max` | The time that this pulse takes to fall to half its peak: 0.001 for a 10/1000 µs pulse |
| `clamp_voltage` | V | `max` | The clamping voltage of a transient voltage suppressor (TVS) at its rated pulse current |
| `clock_error_can` | | `max` | The frequency error of the best internal clock that an MCU can run CAN from, as a fraction (0.02 for 2 %) |
| `clock_error_usb` | | `max` | The same for USB. Left out for an MCU that trims an internal clock by the USB frames, unless its datasheet states the trimmed error |
| `dropout` | V | | A linear regulator's dropout voltage at full load |
| `duty_max` | | `max` | The highest duty cycle that a converter reaches, as a fraction |
| `feedback_bias` | A | | The current into a regulator's feedback pin, as a magnitude |
| `feedback_bottom` | Ω | | The recommended resistor from the feedback pin to ground |
| `feedback_top` | Ω | | The recommended resistor from the output to the feedback pin |
| `forward_current_max` | A | `max` | The continuous or average forward current that a diode or an LED is rated for, per diode in an array |
| `forward_voltage` | V | | The forward voltage of a diode or an LED |
| `frequency` | Hz | | A converter's switching frequency |
| `frequency_in` | Hz | | The crystal frequencies that an oscillator accepts |
| `frequency_resistor` | Hz·Ω | | The switching frequency times the resistor that sets it: 2e10 for 100 kΩ at 200 kHz |
| `gain` | | | The gain of a fixed-gain amplifier, in volts per volt |
| `inductance` | H | | The recommended inductor of a converter |
| `iout_max` | A | `max` | The rated output current of a regulator or a switch |
| `on_time_min` | s | | The shortest on-time of a converter's switch |
| `out_headroom` | V | `max` | How far below its positive supply an amplifier's output stops |
| `output_cap` | F | | The output capacitance that a regulator is stable with |
| `output_esr` | Ω | | The equivalent series resistance (ESR) that the output capacitor of a regulator needs (`min`) or allows (`max`) |
| `phy_address_reserved` | | | The MDIO address, as `typ`, that an Ethernet PHY gives a special meaning when strapped to it: broadcast, or isolation from the MAC |
| `power_max` | W | `max` | The power that a zener is rated to dissipate at 25 °C |
| `rds_on_vgs` | V | `min` | The lowest gate voltage at which the on-resistance is specified |
| `receiver_threshold` | V | `max` | The differential input voltage above which a bus receiver certainly reads high: below 0 V for an RS-485 receiver that is fail-safe on an idle bus |
| `ref_ohms` | Ω | | The resistance between an amplifier's reference pin and each of its inputs |
| `ref_source_ohms` | Ω | `max` | The highest source resistance that the datasheet allows at an amplifier's reference pin |
| `reverse_voltage_max` | V | `max` | The reverse voltage that a diode or an LED is rated for: the DC rating if the datasheet also gives a higher peak rating |
| `ripple_ratio` | | | The recommended peak-to-peak ripple current of the inductor, as a fraction of `iout_max` |
| `standoff` | V | `max` | The reverse stand-off voltage of a TVS |
| `ts_resistor` | Ω | | The fixed resistor to ground that replaces the thermistor on a charger's temperature input (TS), as `typ` |
| `usb_pull_up` | Ω | | The external D+ pull-up that a USB 2.0 device needs, as `typ`: 0 if the part has one built in |
| `usb_series_resistor` | Ω | | The resistor that a USB 2.0 transceiver needs in series with D+ and with D-, as `typ`: 0 if the datasheet says that none is needed |
| `uvlo` | V | `max` | The falling input voltage at which the undervoltage lockout (UVLO) of a converter turns it off |
| `vds_max` | V | `max` | A MOSFET's drain-source rating |
| `vfb` | V | | A regulator's feedback reference |
| `vgs_max` | V | `max` | A MOSFET's gate-source rating |
| `vgs_th` | V | | A MOSFET's gate threshold |
| `vin` | V | | The recommended supply range |
| `vin_abs_max` | V | `max` | The absolute maximum of the supply input |
| `vout` | V | | The output voltage of a fixed regulator |
| `zener_voltage` | V | | The voltage of a zener at its test current |

For a part with several supplies that have different limits, describe each supply as a pin instead of using `vin`.

## Pins

Each `[[part.pin]]` table describes one pin, or several pins with the same limits.

| Key | Meaning |
|---|---|
| `names` | The pin names as the datasheet writes them. Case, overbars and similar decoration do not matter. |
| `supply` | The part's supply pin that relative levels refer to |
| `abs_max` | The absolute maximum voltage against ground |
| `operating_max` | The highest voltage of the recommended operating range |
| `vih`, `vil` | The lowest voltage that is guaranteed to read high, and the highest that is guaranteed to read low |
| `when_open` | What the datasheet says of the pin left open: `"allowed"`, `"forbidden"`, or `"required"` for a pin that must not be connected |
| `pull` | An internal pull: `side` is `"up"` or `"down"`, and `ohms` is a figure |
| `reset` | The state after power-up: `"high_z"`, `"low"`, `"high"`, `"pull_up"`, `"pull_down"` or `"analog"` |
| `fail_safe` | `true` if the pin may carry a voltage while the part has no supply |
| `offset_low` | The raised low that an I2C bus buffer drives on the pin, the typical value at the bus's sink current. Only for a side with a static voltage offset, which does not take such a low from another buffer. |
| `polarity_swap` | `true` if a setting of the part exchanges the pin with the other line of its differential pair |
| `strap` | The pin is read at reset to configure the part, see [Strap pins](#strap-pins) |
| `rmii_ref_clk` | `"in"` or `"out"`: the pin of an Ethernet PHY that takes or gives the 50 MHz reference clock in RMII mode |
| `leakage` | The highest leakage current of the pin while it reads or is switched off, in amperes, without a sign |
| `sink_current` | The highest current that the pin sinks with its low level still at 0.4 V or less, in amperes |
| `current_max` | The absolute maximum of the pin's output current, in amperes, the lower of sink and source |

A level has one of three forms: `{ volts = 6.0 }`, `{ of_supply = 0.7 }` for 0.7 × VCC, or `{ above_supply = 0.3 }` for VCC + 0.3 V.

A pin has only one `vih` and one `vil`. If the datasheet gives thresholds that no single form describes over the whole supply range, leave them out.

### Strap pins

`strap` is a table with these keys, all of them optional. `strap = {}` marks a strap whose setting no check reads.

| Key | Meaning |
|---|---|
| `sets` | What the pin sets: `{ phy_address = 0 }` for this bit of an Ethernet PHY's MDIO address, `{ rmii = "high" }` for RMII in place of MII when the pin is read at this level, `{ ref_clk_out = "low" }` for a PHY that gives the RMII reference clock at this level |
| `led_follows` | `true` if the pin drives an LED after reset, active low when strapped high and active high when strapped low |
| `resistor_with_load` | `true` if the datasheet asks for an external resistor as soon as the pin is connected to a load |

When several pins set `rmii`, the part is in RMII mode if each of them is at its level. Give each address bit a `[[part.pin]]` table of its own, with the internal pull in `pull`.

## I2C address

`[part.i2c]` gives the 7-bit address that the part answers to on its SCL and SDA pins. Give it for a part that is always a target on the bus, not for one that a strap can also make a controller.

```toml
[part.i2c]
address = 0x48
doc = "DS5678 table 4 p. 12"

[[part.i2c.strap]]
pin = "A0"
low = 0
high = 1
sda = 2
scl = 3
```

| Key | Meaning |
|---|---|
| `address` | The address without the read/write bit, with every strap pin adding nothing |
| `count` | How many addresses in a row the part answers to, 1 if left out. Some EEPROMs use the lowest address bits to select a block. |
| `shared` | Addresses that every part of the type also answers to as delivered, such as a group call |
| `channels` | The buses that a multiplexer or switch connects to its own. `pins` lists the SCL and SDA pin of each channel, and `together` is `true` if several channels can be on at the same time. It has a `doc` of its own. |

Each `[[part.i2c.strap]]` table describes one address pin. `pin` is its name, and the other keys give what each connection adds to the address:

- `low` and `high`: the pin at ground, or at the supply
- `open`: the pin not connected
- `sda` and `scl`: the pin connected to the part's own SDA or SCL
- `resistors`: a list such as `[{ ohms = 14300.0, adds = 1 }]` for a pin that is read by its resistor to ground

Leave out a connection that the datasheet does not list. The address is the sum of `address` and what each pin adds. If the datasheet's table is not such a sum, leave out `[part.i2c]`.

## Required parts

Each `[[part.required]]` table describes a part that the datasheet requires at a pin.

- `pins` lists the pin names. A part at any one of them meets the requirement, so each pin that needs a part of its own gets its own table.
- `kind` is `"capacitor"`, `"resistor"`, `"inductor"` or `"tie"`. A tie is a direct connection and has no value.
- `to` is the other end: `"ground"`, `"supply"` for any supply, or `{ pin = "SW" }` for another pin of the part.
- `value` is a figure with the allowed values.

## Variants

A variant holds the figures that differ for some part numbers of the family, such as the output voltage that the suffix selects. Its figures replace those of the entry. A part that matches a variant also belongs to the entry, so an entry may consist of variants only.

## Patterns

`match` lists patterns that are compared with the whole part number, ignoring case.

| Pattern | Matches |
|---|---|
| `EX100` | This part number only |
| `EX100*` | Any or no characters after `EX100` |
| `EX10?` | One character after `EX10` |
| `EX1[05]0*` | `EX100` or `EX150`, then any or no characters |

A pattern starts with at least three literal characters and contains no spaces.

Several makers sell parts under the same short name, such as 2N7002, with different ratings. Match these by the suffix that the maker uses (`2N7002-7*`), never by the short name alone.

## How a part finds its entry

1. better_erc takes the part numbers from the manufacturer part number (MPN) fields of the symbol, such as `Mpn1`, in order.
2. If all MPN fields are empty, it takes the Value field.
3. If the Value contains no digit, it takes the name of the library symbol.

Value and symbol name are not used when an MPN field is filled, because symbols are often drawn for a similar part.

The first part number that matches an entry decides. If it matches several entries, the pattern with the most literal characters before its first `*`, `?` or `[` wins. If two patterns are equal in this respect, neither entry is used and an error is reported.

## Parts of one project

Files in the project's `parts/` directory have the same format, and they are added to the embedded files:

- An entry with the name of an embedded entry replaces it completely.
- An entry with a new name is added. It wins over an embedded entry whose pattern is equally long.

Copy the embedded entry first if you want to change only one of its values.

## Errors in a file

An entry with a mistake is not used, and the other entries of the file are. Every mistake is reported with the file and the key:

```text
regulators.toml: part.EX100.figures.vin: `min`, `typ` and `max` out of order
```

The following are mistakes:

- A key, a figure or a document ID that is not known
- A `doc` without a place in the document
- A figure without a value, without its required value, or with its values out of order
- An empty pin name, or `vil` above `vih`
- A tie with a value
- An I2C address above 0x7F, or a strap pin that adds nothing for any connection
- A pattern that is not valid, or an entry without any pattern
- Two entries with the same name

## Adding a part

1. Get the current datasheet from the maker.
2. Look for a file of the family in `erc_parts/parts/<maker>/`. Otherwise add one, in lower case.
3. Enter the document in `[docs]`. Read each value in the document, and write its table and page in `doc`.
4. Add a new file to the list in `erc_parts/src/db/embedded.rs`, which is sorted by name.
5. Run `cargo test -p erc_parts db`. The tests report every mistake, patterns of two entries that match equally well, and files that are missing from the list.
