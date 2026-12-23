# Part internals

A schematic shows a fan header as four passive pins and a dev board as two rows of header pins. The checks cannot see what is plugged in: that the fan's tach is an open-collector output that needs a pull-up, that its PWM input is no motor winding, or that the dev board's two 3V3 pins are the output of its own regulator. Part internals say it. A part names the connector pinout or the module it is, and the checks read the role of each pin from there.

## Name the internals on the part

Add a field named `Internals` to the symbol. It stays with the part when the schematic is annotated again.

| Field | Meaning |
|---|---|
| `pc-fan-4pin` | the part is that connector; its pins pair with the pinout's by number |
| `bluepill:P4` | the part is header `P4` of the module, as the module's own schematic names it; pins pair by number |
| `bluepill@B:P4` | the same, on a second Blue Pill on the board (instance `B`) |
| `bluepill` | the part is the whole module, numbered as the module's entry numbers its pins |

A module drawn as two header parts names one header on each: `bluepill:P4` on one, `bluepill:P3` on the other. Pins the module joins on its own copper, such as its two 3V3 pins, count as joined, within that module only: a net of the same name elsewhere on the board, or on another module, is never joined to them. Two modules of the same kind need an instance name each (`bluepill@A:P4`, `bluepill@B:P4`); better_erc reports a header named twice in one instance.

## What a role says

Each pin of an entry has a role: what the fan, the probe, the module or the mated device does on that pin, as a pin type on its own symbol would say.

| Role | Meaning | What the checks make of it |
|---|---|---|
| `ground` | ground or return | |
| `supply_in` | takes power (a fan's +12 V) | not a power source |
| `supply_out` | gives power it does not regulate itself (a battery's +) | power from outside the board, pin type power output |
| `supply` | power whose direction the pinout does not fix (USB VBUS on a receptacle) | power from outside the board |
| `regulator_out` | the output of a regulator on the module | a regulator output ([RAIL-18](checks/rail/rail-18.md)), pin type power output |
| `input`, `output`, `open_collector`, `bidirectional` | a logic pin | the pin type of the same name ([LOGIC-7](checks/logic/logic-7.md) sees an open-collector tach) |
| `passive`, `shield` | no drive of its own | |
| `nc` | not connected on the thing | pin type no-connect |

A pin can say more:

| Key | Meaning |
|---|---|
| `signal` | the pinout's name for the pin (`TACH`, `3V3`) |
| `volts` | the nominal voltage of a power pin |
| `load = "inductive"` | the pin carries the current of a motor or coil: [DRV-14](checks/drv/drv-14.md) wants a freewheel path when a transistor switches it, and treats the part's other pins (a fan's PWM input) as no load |
| `pull = "up"` or `"down"` | the thing pulls the pin itself, as a 4-wire fan pulls its PWM input up: LOGIC-7 counts it as the pull-up |
| `net` | the net on the thing's own copper: pins with the same name in one entry are joined |

## Set roles in the project file

`[parts.REF]` in the [project file](project-file.md), keyed by the part's reference, names internals for a part without the field, and sets pin roles over the entry's. A pin is a role name alone or a table with the keys above.

```toml
[parts.J5]
internals = "pc-fan-3pin"
value = "Conn_01x03"
footprint = "Connector_JST:JST_XH_B3B-XH-A_1x03_P2.50mm_Vertical"

[parts.J5.pins]
3 = { role = "open_collector", signal = "TACH" }

[parts.J9.pins]
1 = "ground"
2 = { role = "supply_in", volts = 24, load = "inductive" }
```

A reference can change when the schematic is annotated again. `value` and `footprint` record what the part was when the roles were written: when the part now has another Value or Footprint, or no part has the reference any more, the report says so under its notes.

## Define your own

A connector or module that is not built in goes under `[internals.NAME]` in the project file, in the same form as a built-in. A module numbers its pins once under `pins` and lists, for each header part of its own schematic, its pins in header pin order:

```toml
[internals.sensor-board]
description = "Sensor board on a 2x3 header"

[internals.sensor-board.headers]
J1 = { pins = ["1", "2", "3", "4", "5", "6"] }

[internals.sensor-board.pins]
"1" = { role = "regulator_out", volts = 3.3, signal = "3V3" }
"2" = { role = "ground", signal = "GND" }
"3" = { role = "open_collector", signal = "INT", pull = "up" }
"4" = { role = "bidirectional", signal = "SDA" }
"5" = { role = "bidirectional", signal = "SCL" }
"6" = { role = "input", signal = "EN" }
```

A part then names it like a built-in: `Internals = sensor-board:J1`. A name a built-in already has is refused.

## Link a board of your own

When the module or the second board is your own design, its schematic already says everything a pinout would. Instead of describing its pins by role, link the board: better_erc reads its schematic and checks the boards together as one system. A pull-up on the sensor board then counts for the bus on the main board, a rail the main board feeds through the header has its source, and a wire that shorts two boards' rails shows as a short.

A linked board is an entry under `[internals.NAME]` with a path instead of pins. `project` names a directory holding a KiCad project, and `schematic` names one schematic file. Both paths are relative to the project directory and may lead out of it, as `../sensor` does:

```toml
[internals.sensor]
project = "../sensor"
description = "Sensor board with its own 3.3 V regulator"

[internals.probe]
schematic = "boards/probe.kicad_sch"
```

The board you check is the host board. Its header part names the linked board and the header part on that board that it mates with: `Internals = sensor:J1` says that this connector mates with connector `J1` of the sensor board. The header part is required, because a link pairs the pins of two connectors. Each link makes its own copy of the linked board, so two connectors that both name `sensor` need an instance name each: `sensor@A:J1` and `sensor@B:J1`.

### How the checks see linked boards

better_erc joins the boards into one board for the electrical checks. Two rules keep the boards apart where they should be:

- Nets join only through mated pins. A net named `INT` on the host and a net named `INT` on the sensor board stay two nets unless a pin of the header carries them.
- Parts and nets of a linked board carry its name: part `sensor/U1`, net `sensor/+3V3`. A joined net lists the names of all its parts, host first: `+3V3 = sensor/+3V3`.

Electrical checks, such as the rail, decoupling, I2C and short checks, run once on the joined boards. Drawing, library, BOM and naming checks run on each board on its own, because each board has its own sheets and its own BOM. Each finding names the board it belongs to, or the host board when its items lie on several boards.

A linked board's sheets belong to another project, so an editor of the host project cannot mark them. A finding that names items of a linked board also points at the host part the board is linked through: the connector whose `Internals` names it, or the needle part for a board placed on needles (below). The KiCad fork puts the finding's marker on that part, and its message names the linked board's items as `sensor/U1`. With several connectors or needles, the finding points at those on its nets, else at the first.

The two connectors of a link are a join between boards, not an edge of the system. Power and protection checks do not treat their pins as places where power or signals enter: the supply of the sensor board comes from the host's regulator, not from its header.

### Pair the pins

By default, pin 1 of the host connector mates with pin 1 of the linked connector, pin 2 with pin 2, and so on. When the boards meet in another order, set `map` on the host part under `[parts.REF]`:

| `map` | Pins pair | Use it for |
|---|---|---|
| `"by-number"` | 1 with 1, 2 with 2 (the default) | a plug and its receptacle, a pin header in a socket |
| `"reversed"` | 1 with N, 2 with N-1, N the host connector's highest pin number | two boards mounted face to face, a cable that reverses the pin order |
| a table | each host pin with the linked pin you name | any other order |

```toml
[parts.J2]
internals = "probe:J1"
map = "reversed"

[parts.J3]
map = { "1" = "4", "2" = "3", "3" = "2", "4" = "1" }
```

A table pairs only the pins it names; the other pins of both connectors stay unconnected.

### Connectors that mate more than one way

Some connectors fit their partner in more than one orientation. A USB Type-C plug goes in either way up, and a pin header without a key goes onto its socket either way round. Name the connector family with `mate` on the host part, instead of `map`, and better_erc checks the boards in every orientation:

| `mate` | Orientations | Pins pair |
|---|---|---|
| `"usb-c"` | plug upright, plug flipped | contact A5 with A5; flipped, A5 with B5 and B5 with A5 |
| `"unkeyed"` | as numbered, turned round | pin n with pin n; turned round, pin n with pin N+1-n |

```toml
[parts.J1]
internals = "adapter:P1"
mate = "usb-c"
```

The electrical checks run on the joined boards as drawn, and then once more for each other orientation of each such link. A finding that only an other orientation has ends with the connector and the orientation, such as `(J1: plug flipped)`. A Type-C adapter that wires only the plug's A row, for example, can short the host's VBUS to ground only when it is flipped.

### Flat cables

A flat cable (an FFC or an FPC) between two connectors sets the pin order by its own build. Its contacts lie on the same face at both ends (Molex type A, Würth type 1) or on opposite faces (type D, type 2). With two top-contact connectors on the top of their boards and a same-side cable, pin 1 meets pin N. Each of these facts turned the other way turns the order once more: an opposite-side cable, a bottom-contact connector at one end, or one connector on the bottom of its board.

Describe the cable with `cable` on the host part, instead of `map`. `type` is `"same-side"` or `"opposite-side"`, and `contacts` gives the contact side of the host connector and then of the linked one:

```toml
[parts.J1]
internals = "camera:J1"
cable = { type = "same-side", contacts = ["top", "top"] }
```

The side of its board each connector sits on comes from the board's layout when better_erc reads one. Without a layout, give it as `sides = ["top", "bottom"]` in the same table; when neither says, both connectors count as on the top. The cable is assumed to run flat between the two connectors with their openings facing each other.

### Checks on the link itself

Two checks read the mated pins before the link joins them, each pin on its own board:

- `CONN-13` reports a link where a supply meets ground, a supply of another voltage, or a signal on the other board, in every orientation of a `mate` family. When another pairing has no such clash (the pin order reversed, the two rows of a two-row connector swapped, its columns reversed), the finding names it: a pinout drawn as seen from the wrong side shows this way.
- `CONN-14` does the same for a link over a flat cable, and names the cable type and connector sides the pin order rests on.

A signal on ground is not a clash, because a detect or strap pin does that on purpose. A net that only passes between connectors, such as a fixture's wire from one link to another, carries whatever its far ends carry, so it is not judged on its own.

### Place a board on a fixture's needles

A test fixture's needles join the board under test by position, not through a connector. A position link under `[links.NAME]` places the board on the breakout that carries the needles. better_erc reads both boards' `.kicad_pcb` files, finds the board pad under each needle and joins the two nets like a mated pin pair:

```toml
[internals.dut]
project = "../../sensor_board/sensor_board"

[links.head]
breakout = "fixture_breakout"   # the board with the needles
board = "dut"                   # the board the needles press on
at = [120.0, 80.0]              # where the board's origin lands on the breakout, mm
rotation = 180                  # degrees, counter-clockwise as KiCad shows it
side = "bottom"                 # the board's side that faces the needles
tolerance_mm = 0.3              # how far a needle may land from its drawn position
```

| Key | Means | Default |
|---|---|---|
| `breakout` | The board with the needles: the host's own name or a linked board's instance name | required |
| `board` | The board the needles press on: a linked board's instance or `[internals]` name, or the host's name. An `[internals]` entry no part names is placed by this link alone. | required |
| `at` | Where the board's origin lands in the breakout's coordinates, `[x, y]` in mm | `[0, 0]` |
| `rotation` | The board's turn on the breakout, degrees | `0` |
| `side` | `"bottom"` for a board lying component side up on the needles, `"top"` for one turned over | `"bottom"` |
| `origin` | `"page"`: both files' own origin. `"aux"`: each file's auxiliary axis origin, the one drill and placement files use | `"page"` |
| `tolerance_mm` | The needles' position tolerance | `0.3` |
| `needles` | Designator patterns of the needle footprints on the breakout, `*` for any run of characters | `["TP*"]` |

Each pad of a needle footprint is one needle. The board is mirrored left to right when it shows the needles the side its own drawing hides, then turned and moved. A needle lands on a pad when it lies inside the pad's copper on the side facing it. Only pads with copper on that side count, and a hole without copper counts as a pad without a net.

The checks `TEST-8` to `TEST-11` report a needle that lands on no pad, one within the tolerance of its pad's edge or of another pad, two needles on one pad, and a needle on a pad without a net. The report ends with a table of every needle: its net, the pad it lands on with that pad's net, how far inside the pad's edge it lands, and what became of it.

## Built-in internals

Each built-in cites the vendor document or standard its pinout was checked against in its file, `erc_checks/internals/NAME.toml`, and names its headers by the designators of the vendor's own schematic. A file whose first line says `UNVERIFIED` (`pc-fan-2pin`: no standard defines it) or `HEADERS UNVERIFIED` (`teensy-40`, `feather`: the vendor names no header parts) says why.

<!-- builtins -->
| Name | What |
|---|---|
| `arduino-nano` | Arduino Nano (ATmega328P): two 15-pin rows (J1, J2), VIN to +5V by LM1117-5.0, USB to +5V through a diode, 3V3 from the FT232RL (headers J1, J2) |
| `blackpill-f411` | WeAct STM32F411CEU6 Black Pill V3.1: two 20-pin rows (P1, P2), SWD header P3, USB-C to 5V through a diode, onboard 3.3 V LDO (headers P1, P2, P3) |
| `bluepill` | STM32F103C8T6 Blue Pill: two 20-pin rows (P3, P4), SWD header P2, onboard 3.3 V regulator from 5V (headers P2, P3, P4) |
| `displayport` | DisplayPort external connector, 20-pin, source or sink |
| `esp32-c3-devkitc` | ESP32-C3-DevKitC-02: two 15-pin rows (J1, J3), USB VBUS to 5V through a Schottky diode, SGM2212-3.3 LDO onboard (headers J1, J3) |
| `esp32-devkitc` | ESP32-DevKitC V4: two 19-pin rows (J2, J3), USB VBUS to 5V through a Schottky diode, AMS1117-3.3 onboard (headers J2, J3) |
| `esp32-s3-devkitc` | ESP32-S3-DevKitC-1 v1.1: two 22-pin rows (J1, J3), both USB VBUS inputs to 5V through Schottky diodes, SGM2212-3.3 LDO onboard (headers J1, J3) |
| `feather` | Adafruit Feather (generic, per the Feather specification): 16-pin Left and 12-pin Right rows, onboard 3.3 V regulator from USB or BAT (headers Left, Right) |
| `ftdi-uart-6` | FTDI TTL-232R 6-pin UART cable header, seen from the cable |
| `jtag-20` | ARM standard JTAG 20-pin (2.54 mm), seen from the debug probe |
| `lipo-jst-ph-2` | 1-cell LiPo battery, JST-PH 2-pin (SparkFun/Adafruit polarity: pin 1 minus, pin 2 plus) |
| `mikrobus` | MikroElektronika mikroBUS socket, 16 pins, seen from the add-on board |
| `nucleo-32` | ST Nucleo-32 (MB1180, NUCLEO-L432KC defaults): two 15-pin Arduino Nano rows (CN3, CN4), VIN to +5V by LD1117-5.0, +3V3 from LD39050 (headers CN3, CN4) |
| `pc-fan-2pin` | PC fan, 2-wire (power only), pins as the first two of the Intel fan pinout |
| `pc-fan-3pin` | PC fan, 3-wire with tachometer (pins 1-3 of the Intel 4-wire fan pinout) |
| `pc-fan-4pin` | PC fan, 4-wire PWM (Intel 4-wire fan specification) |
| `pmod-12` | Digilent Pmod 12-pin, GPIO (interface type 1A) |
| `qwiic` | SparkFun Qwiic / Adafruit STEMMA QT I2C, JST-SH 4-pin |
| `rpi-pico` | Raspberry Pi Pico: 40-pin DIP/castellated module (J0) plus 3-pin SWD (J2), VBUS to VSYS through a Schottky diode, onboard 3.3 V buck-boost (headers J0, J2) |
| `rpi-pico-w` | Raspberry Pi Pico W: 40-pin DIP/castellated module (J0) plus 3-pin SWD (J2), VBUS to VSYS through a Schottky diode, onboard 3.3 V buck-boost (headers J0, J2) |
| `sata-data` | Serial ATA signal connector, 7-pin, named from the host's side |
| `servo-3pin` | Hobby RC servo, 3-wire (Futaba, Hitec, JR order: signal, power, ground) |
| `swd-10` | ARM Cortex Debug 10-pin (1.27 mm), SWD/JTAG, seen from the debug probe |
| `tc2030` | Tag-Connect TC2030 (TC2030-CTX SWD cable), seen from the debug probe |
| `teensy-40` | PJRC Teensy 4.0: two 14-pin rows, VIN joined to USB VBUS through a fuse, TLV75733P 3.3 V regulator onboard (headers P0_12, P13_23) |
| `usb-a` | USB 2.0 Type-A connector (KiCad Connector:USB_A numbering) |
| `usb-c` | USB 2.0 Type-C receptacle, 16 pins (KiCad Connector:USB_C_Receptacle_USB2.0_16P numbering) |
| `usb-micro-b` | USB 2.0 Micro-B receptacle (KiCad Connector:USB_B_Micro numbering) |
<!-- /builtins -->
