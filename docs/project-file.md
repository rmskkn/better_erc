# The project file

A design says a lot about itself, but not everything a review needs. It may not say what voltage a net carries, how much margin a part must keep below its rating, or that a check should run differently on this board. The project file holds these facts beside the design, committed with it, so a CI run, another computer and a reviewer all see the same ones.

## A first project file

The project file is a TOML file named after the design: `board.berc.toml` beside `board.kicad_pro`. If no such file exists, better_erc reads `berc.toml` in the same directory instead. For a design opened from another file, such as a `.kicad_sch` or a netlist, the name is that file's name without its extension.

A common first entry is the voltage of a net whose name does not say it:

```toml
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }
```

With this, the checks that compare ratings or levels against a rail voltage can run on `VBAT`. `berc check`, `berc place-fields` and `berc waive` read the file each time they open the design.

## What goes in it

| Table | What it holds |
|---|---|
| `[nets]` | the voltage, current, kind, speed, sleep level, and impedance of a net |
| `[power_states]` | states of the product that the schematic does not tell, such as sleep: the rails that are off and the voltages that differ |
| `[intent]` | what the design is for: its ambient temperature, environment, isolation voltage, field updates, timekeeping, sound, debouncing, and life |
| `[connectors]` | what a connector meets: its cable, hot plugging, ratings, self-test, and battery polarity |
| `[derating]` | how far below its rating a part must work |
| `[checks]` | checks to skip, severities and thresholds |
| `[drawing]`, `[grounds]`, `[i2c]`, `[libraries]` | settings shared by several checks and tools |
| `[report]` | the units messages are written in |
| `[parts]` | where the parts snapshot lives; pin roles of a part, see [Part internals](part-internals.md); the [RGMII delay](#say-who-delays-the-rgmii-clocks) of an Ethernet PHY |
| `[internals]` | connector pinouts and modules of your own, and boards linked to this one, see [Part internals](part-internals.md) |
| `[[waiver]]` | findings accepted on this design, see [Waivers](waivers.md) |

Datasheet facts of your own parts go in separate files, see [Part files of the project](#part-files-of-the-project).

The sections below take them one at a time.

## Give a net its voltage

Each net gets a table under `[nets]`, keyed by the net's name as the schematic has it. Quote a name that holds anything other than letters, digits, `_` and `-`, such as `"+3V3"` or `"/I2C/SDA"`.

`voltage` is one value in volts, or a range:

| Form | Meaning |
|---|---|
| `voltage = 3.3` | the net is at 3.3 V |
| `voltage = { min = 3.0, max = 4.2, nominal = 3.7 }` | the net moves between `min` and `max`; checks compute with `nominal` |
| `voltage = { min = 9, max = 36 }` | a range without a nominal value; a check that needs one value falls back on the net name |

A net with a voltage counts as a rail in the power analysis. When the voltage is 0 V and the name reads as a ground, it counts as a ground instead.

The project file's voltage ranks above the one the name gives (`+3V3` reads as 3.3 V). Both are kept, and a finding names the source it used, such as `nets."+3V3".voltage`. A net name that no board has is listed as a note in the report.

## Give a net its current, kind, and speed

A voltage does not say how much current a net carries, where its power comes from, or how fast its signal is. The same `[nets]` table states these facts, each on its own or beside a voltage:

```toml
[nets.VIN]
voltage = { min = 9, max = 36 }
current = "1.5 A"
kind = "external"

[nets."/SPI/SCK"]
speed = "5M"

[nets.SENSOR_INT]
sleep = "low"

[nets.USB_DP]
impedance = "90 Ω"
```

| Key | Value |
|---|---|
| `current` | the largest current the net carries: a number in amperes, or a text with its unit, such as `"500 mA"` |
| `kind` | `battery`, `usb`, `external` (power from outside the board), or `analog` (a signal that noise and leakage matter on) |
| `speed` | the clock or bit rate of the signal: a number in hertz, or a text such as `"400k"`, `"5 MHz"`, or `"2 Mbit/s"` |
| `sleep` | `low` or `high`: the level the net is held at while the design sleeps |
| `impedance` | the controlled impedance of the trace: a number in ohms, or a text such as `"50 Ω"`. For a line of a differential pair, the impedance of the pair |

A net of the kind `battery`, `usb`, or `external` counts as a rail even without a voltage, unless its name reads as a ground. A current, a speed, a sleep level, an impedance, or the kind `analog` does not make a net a rail.

In a text, `M` is mega and `m` is milli. A speed below 1 Hz is refused, so `"5m"` written for `"5M"` does not pass unnoticed.

## Say what the design is for

Some limits depend on where the product works, which no schematic shows. The `[intent]` table states it:

```toml
[intent]
ambient = { min = -20, max = 60 }
isolation_voltage = "1500 V"
field_updatable = true
keeps_time = true
environment = ["industrial", "sulfur"]
debounce = "software"
life_years = 10
```

| Key | Value |
|---|---|
| `ambient` | the range of temperatures around the board, in °C, with both `min` and `max` |
| `isolation_voltage` | the voltage an isolation barrier must hold, in volts RMS |
| `field_updatable` | `true` when the firmware is updated after the product has shipped |
| `keeps_time` | `true` when the product must know the time of day, also after its power was off |
| `environment` | where the product works, as a list: `automotive` (in a road vehicle), `industrial` (in a plant, a machine or outdoors), `sulfur` (sulfur compounds in the air, as near rubber, engines, sewage or livestock), or `vibration`. An empty list, `[]`, states that none of them applies |
| `audio` | `true` when the product records or plays sound, or stands where a noise of its own is heard |
| `debounce` | `hardware` when the firmware counts on a filter at each button, `software` when it filters the contacts itself |
| `life_years` | how many years the product must work, powered all the time: a number above 0 |

No key has a default. A check that needs one you have not set is listed as not run, with the key it needs.

## Say what a connector meets

A connector symbol does not show the cable that plugs into it or what the contacts can carry. Each connector gets a table under `[connectors]`, keyed by its reference:

```toml
[connectors.J1]
cable_length = "2 m"
hot_plug = true
contact_current = "3 A"
rated_voltage = "60 V"
bus_end = true
bus_nodes = 32
```

| Key | Value |
|---|---|
| `cable_length` | the length of the cable: a number in metres, or a text in `m`, `cm`, or `mm`; 0 for a connector that mates without a cable |
| `hot_plug` | `true` when the connector is plugged with the power on |
| `contact_current` | the current each contact is rated for: a number in amperes, or a text with its unit |
| `rated_voltage` | the voltage the connector is rated for: a number in volts, or a text with its unit |
| `usb_role` | `device`, `host`, or `otg`: what a USB port is on the bus |
| `usb_uses` | what a Type-C port carries, as a list: `usb2`, `usb3`, `alternate_mode` (DisplayPort, Thunderbolt, USB4), or `sideband` (a protocol of your own on SBU) |
| `bus_end` | `true` when this board is an end of the bus the connector carries, such as CAN or RS-485; `false` when it sits in the middle |
| `bus_nodes` | how many nodes the bus the connector carries has at most, this board among them: a whole number from 1 |
| `self_test` | `true` when a production test or the firmware tests every pin with a loopback plug, as on a harness connector |
| `positive_pin` | the pin of a battery connector that the positive terminal of your packs meets, as text: `"1"` |

## Say who delays the RGMII clocks

An RGMII link needs a delay of about 2 ns between each clock and its data. The MAC, the PHY, or a longer clock trace provides it, and only one of them. Write which one in the table of the PHY under `[parts]`:

```toml
[parts.U4]
rgmii_delay = "phy"

[parts.U5]
rgmii_delay = { tx = "mac", rx = "phy" }
```

`tx` is the direction from the MAC to the PHY (`GTX_CLK`), `rx` the one from the PHY to the MAC (`RX_CLK`). Each is `mac`, `phy`, or `trace`; one word alone stands for both directions. On Linux, `phy-mode = "rgmii-id"` in the devicetree asks the PHY for both delays, `"rgmii-txid"` and `"rgmii-rxid"` for one. [ETH-2](checks/eth/eth-2.md) compares the answer with the straps of the PHY.

## Set the rating margins

A derating factor `k` asks for a rating of at least `k` times the working value. With `ceramic_capacitor_v = 1.5`, a ceramic capacitor on a 3.3 V rail needs a rating of 5 V or more.

```toml
[derating]
ceramic_capacitor_v = 2.0
```

A factor runs from 1 to 10. A key the file does not set keeps its default. The rating checks name the factor they used and its source in their findings.

| Key | Default | Parts and rating |
|---|---|---|
| `ceramic_capacitor_v` | 1.5 | Ceramic capacitors (class I and II), rated voltage over working voltage |
| `electrolytic_capacitor_v` | 1.25 | Aluminium electrolytic capacitors, rated voltage over working voltage |
| `polymer_capacitor_v` | 1.25 | Aluminium polymer capacitors, rated voltage over working voltage |
| `tantalum_capacitor_v` | 2.0 | Tantalum capacitors with an MnO2 cathode, rated voltage over working voltage |
| `tantalum_polymer_capacitor_v` | 1.25 | Tantalum polymer capacitors, rated voltage over working voltage |
| `film_capacitor_v` | 1.25 | Film capacitors, rated voltage over working voltage |
| `resistor_p` | 2.0 | Resistors, rated power over dissipated power |
| `resistor_v` | 1.25 | Resistors, limiting element voltage over working voltage |
| `inductor_isat` | 1.3 | Inductors, saturation current over peak current |
| `inductor_irms` | 1.25 | Inductors, rated (heating) current over RMS current |
| `ferrite_bead_i` | 1.25 | Ferrite beads, rated current over working current |
| `diode_vr` | 1.25 | Diodes, rated reverse voltage over working reverse voltage |
| `mosfet_vds` | 1.25 | MOSFETs, rated drain-source voltage over working voltage |

## Change how a check runs

The `[checks]` table turns checks off, changes their severity and sets their thresholds:

```toml
[checks]
disabled = ["NAME-5"]
severity = { "I2C-3" = "warning" }

[checks."I2C-9"]
min_pull_up = 2200
```

- `disabled` lists check IDs not to run.
- `severity` gives a check a severity over the catalogue's: `error`, `warning`, `suggestion` or `info`.
- `[checks."ID"]` sets the check's thresholds by the names it declares. Each check's page lists them under **Settings**, with their defaults.

A threshold given on the command line with `--set ID.NAME=VALUE` wins over the file. A check ID the catalogue does not have is a warning in the report.

## Shared settings

Some settings are used by several checks and tools at once, so they have names of their own instead of a check ID. They go in the `[drawing]`, `[grounds]`, `[i2c]` and `[libraries]` tables, nested by their dotted names: `[drawing.fields] hide_defaults = "always"` sets `drawing.fields.hide_defaults`.

```toml
[drawing]
notes = "../doc/notes.md"
font = "IBM Plex Sans"

[drawing.fields]
hide_defaults = "always"

[drawing.note.colour]
caution = "rgb(194, 194, 0)"

[grounds]
enclosure = "metal_chassis"

[i2c]
bus_speed = "400k"
cable_capacitance = 100

[libraries]
read = "yes"
```

The settings you are most likely to set:

| Setting | What it does |
|---|---|
| `drawing.notes` | the board's notes files, relative to the project directory, separated by commas; [DRAW-50](checks/draw/draw-50.md) checks each `See N13` on a sheet against them |
| `drawing.font` | the font a text that names none is measured in ([text extents](checks/draw/index.md#text-extents)) |
| `drawing.fields.hide_defaults` | `in_the_way` (default) or `always`: when [`berc place-fields`](place-fields.md) hides a rating at its default |
| `drawing.fields.rating_rounding_max` | the most, in percent, that a rounded `Voltage` or `Power` text may differ from the rating it states ([BOM-12](checks/bom/bom-12.md)); default 1 |
| `drawing.note.colour.KIND` | a note kind's box colour for [DRAW-32](checks/draw/draw-32.md), over a legend box on a sheet; kinds are `todo`, `information`, `caution`, `debug`, `critical`, `layout`, `cost` and `ref` |
| `grounds.enclosure` | `none` (default), `metal_ground` or `metal_chassis`: what [GND-7](checks/gnd/gnd-7.md) expects connector shells and mounting holes to bond to |
| `i2c.bus_speed` | `100k` (default), `400k` or `1M`: the rise time and capacitance limits [I2C-8](checks/i2c/i2c-8.md) and [I2C-21](checks/i2c/i2c-21.md) hold the buses to |
| `i2c.cable_capacitance` | capacitance in pF of the cable, and of what is behind it, on a bus that reaches a connector; default 0 |
| `libraries.allowed` | the libraries that symbols and footprints may come from, by nickname, separated by commas, `*` at the end for any ending ([LIB-21](checks/lib/lib-21.md)) |
| `libraries.read` | `no` (default) or `yes`: read the KiCad libraries and 3D model files installed on the PC, for [LIB-17](checks/lib/lib-17.md), [LIB-22](checks/lib/lib-22.md), [LIB-23](checks/lib/lib-23.md), [LIB-24](checks/lib/lib-24.md) and [LIB-26](checks/lib/lib-26.md). What they find depends on what is installed, and the models of a large board take up to a minute to read |

The [DRAW checks overview](checks/draw/index.md) lists every `drawing.*` setting with its default, the [I2C checks overview](checks/i2c/index.md#shared-settings) every `i2c.*` one. `--set NAME=VALUE` on the command line wins over the file here too.

## Power states of the product

The schematic does not tell every state the product can be in. Firmware can put a regulator into a sleep mode, and a person can remove a battery. Each `[power_states.NAME]` table describes one such state. `off` lists the nets without power, and `voltages` gives the nets whose voltage differs from normal operation, in the same form as `[nets]`:

```toml
[power_states.sleep]
off = ["+3V3_SENS"]
voltages = { "+3V3" = 1.8 }
```

A state joins those that the schematic gives, such as a switch that is off or a connector that is unplugged. The checks, the calculations, and the app use it. A state with the name of one from the schematic replaces it. The name `everything on` is taken.

What a state says decides more rails than those it names. A rail that is fed only from rails that are off is off too. A rail behind a diode or a series resistor from a rail that is on is on. Every other rail is unknown in the state, also one behind a regulator, because firmware can switch the regulator off.

While a state is chosen, its voltages replace the usual ones. A rail at 0 V is off. A net that no board has gets a note under the report.

## Report units and the parts snapshot

Messages write positions and lengths in millimetres. To match an editor set to mils or inches, set the units for the project; `--units` on the command line wins over it:

```toml
[report]
units = "mil"
```

The [parts snapshot](parts.md) is `parts.lock.toml` in the project directory. To keep it elsewhere, give its path relative to the project directory. A path outside the directory is refused.

```toml
[parts]
lock = "data/parts.lock.toml"
```

## Part files of the project

Part data are facts from a datasheet, such as the input range of a regulator. To add part data of your own, put TOML files in a directory named `parts` beside the project file:

```text
board.kicad_pro
board.berc.toml
parts/
  regulators.toml
```

`berc check` reads every `.toml` file directly in that directory, and needs no entry in the project file for it. It skips hidden files, subdirectories, and files ending in `.lock.toml`, because a parts snapshot may be kept there. A project has at most 256 part files of at most 4 MiB each; more files or a larger one stop the run.

## Pin roles of connectors and modules

A part's symbol field `Internals` names the connector pinout or the module it is; `[parts.REF]` sets pin roles by reference, and `[internals.NAME]` defines a pinout of your own. For a connector linked to another board, `[parts.REF]` also says how the pins pair: `map`, `mate` for a connector that mates more than one way, or `cable` for a flat cable. [Part internals](part-internals.md) describes them.

```toml
[parts.J5]
internals = "pc-fan-3pin"
value = "Conn_01x03"
```

## When the file has a mistake

A file that is not valid TOML, or a key with a wrong value, stops the run with exit code 2. The message names the file and the key:

```text
berc: error: board.berc.toml: derating.resistor_p: a factor from 1 to 10, not 0.8
```

A key better_erc does not know is only a warning, so a file written for a newer version still works with an older one. The warning shows under the report's notes:

```text
  project board.berc.toml: unknown key `intent.altitude`, ignored
```

## An example

```toml
[nets."+3V3"]
voltage = 3.3
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }
current = "1.5 A"
kind = "battery"

[intent]
ambient = { min = -20, max = 60 }

[connectors.J5]
cable_length = "30 cm"

[derating]
ceramic_capacitor_v = 2.0

[checks]
disabled = ["NAME-5"]
severity = { "I2C-3" = "warning" }
[checks."I2C-9"]
min_pull_up = 2200

[drawing.fields]
hide_defaults = "always"

[parts]
lock = "parts.lock.toml"
[parts.J5]
internals = "pc-fan-3pin"
value = "Conn_01x03"

[[waiver]]
fingerprint = "I2C-1:net /SDA|part R5"
who = "Jane Doe"
date = 2026-11-25
reason = "the pull-up sits on the mating board"
expires = 2027-06-30
```

This file holds one entry of each kind. From Rust, `erc_checks::Project::open` reads the same file (`Project::file`).
