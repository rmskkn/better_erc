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
| `cap_load` | F | | A crystal's specified load capacitance |
| `clamp_current` | A | `max` | The pulse current that `clamp_voltage` is given at |
| `clamp_pulse` | s | `max` | The time that this pulse takes to fall to half its peak: 0.001 for a 10/1000 µs pulse |
| `clamp_voltage` | V | `max` | The clamping voltage of a transient voltage suppressor (TVS) at its rated pulse current |
| `clock_error_can` | | `max` | The frequency error of the best internal clock that an MCU can run CAN from, as a fraction (0.02 for 2 %) |
| `clock_error_usb` | | `max` | The same for USB. Left out for an MCU that trims an internal clock by the USB frames, unless its datasheet states the trimmed error |
| `dropout` | V | | A linear regulator's dropout voltage at full load |
| `forward_voltage` | V | | The forward voltage of a diode or an LED |
| `frequency` | Hz | | A converter's switching frequency |
| `frequency_in` | Hz | | The crystal frequencies that an oscillator accepts |
| `iout_max` | A | `max` | The rated output current of a regulator or a switch |
| `output_cap` | F | | The output capacitance that a regulator is stable with |
| `rds_on_vgs` | V | `min` | The lowest gate voltage at which the on-resistance is specified |
| `standoff` | V | `max` | The reverse stand-off voltage of a TVS |
| `vds_max` | V | `max` | A MOSFET's drain-source rating |
| `vfb` | V | | A regulator's feedback reference |
| `vgs_max` | V | `max` | A MOSFET's gate-source rating |
| `vgs_th` | V | | A MOSFET's gate threshold |
| `vin` | V | | The recommended supply range |
| `vin_abs_max` | V | `max` | The absolute maximum of the supply input |
| `vout` | V | | The output voltage of a fixed regulator |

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
| `when_open` | `"allowed"` or `"forbidden"`, where the datasheet says so |
| `pull` | An internal pull: `side` is `"up"` or `"down"`, and `ohms` is a figure |
| `reset` | The state after power-up: `"high_z"`, `"low"`, `"high"`, `"pull_up"`, `"pull_down"` or `"analog"` |
| `fail_safe` | `true` if the pin may carry a voltage while the part has no supply |

A level has one of three forms: `{ volts = 6.0 }`, `{ of_supply = 0.7 }` for 0.7 × VCC, or `{ above_supply = 0.3 }` for VCC + 0.3 V.

A pin has only one `vih` and one `vil`. If the datasheet gives thresholds that no single form describes over the whole supply range, leave them out.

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
- A pattern that is not valid, or an entry without any pattern
- Two entries with the same name

## Adding a part

1. Get the current datasheet from the maker.
2. Look for a file of the family in `erc_parts/parts/<maker>/`. Otherwise add one, in lower case.
3. Enter the document in `[docs]`. Read each value in the document, and write its table and page in `doc`.
4. Add a new file to the list in `erc_parts/src/db/embedded.rs`, which is sorted by name.
5. Run `cargo test -p erc_parts db`. The tests report every mistake, patterns of two entries that match equally well, and files that are missing from the list.
