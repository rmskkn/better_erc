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
| `[nets]` | the voltage of a net |
| `[derating]` | how far below its rating a part must work |
| `[checks]` | checks to skip, severities and thresholds |
| `[drawing]`, `[grounds]`, `[i2c]` | settings shared by several checks and tools |
| `[report]` | the units messages are written in |
| `[parts]` | where the parts snapshot lives; pin roles of a part, see [Part internals](part-internals.md) |
| `[internals]` | connector pinouts and modules of your own, and boards linked to this one, see [Part internals](part-internals.md) |
| `[[waiver]]` | findings accepted on this design, see [Waivers](waivers.md) |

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

Some settings are used by several checks and tools at once, so they have names of their own instead of a check ID. They go in the `[drawing]`, `[grounds]` and `[i2c]` tables, nested by their dotted names: `[drawing.fields] hide_defaults = "always"` sets `drawing.fields.hide_defaults`.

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

The [DRAW checks overview](checks/draw/index.md) lists every `drawing.*` setting with its default, the [I2C checks overview](checks/i2c/index.md#shared-settings) every `i2c.*` one. `--set NAME=VALUE` on the command line wins over the file here too.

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
  project board.berc.toml: unknown key `intent`, ignored
```

## An example

```toml
[nets."+3V3"]
voltage = 3.3
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }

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
