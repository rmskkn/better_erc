# Where a net goes

A question about a schematic often starts with one signal: what is `USB_VBUS_S` for, which part drives it, and does it cross from one supply rail to another? `berc net` answers this in one screen. It finds the net by any name you know, lists every pin on it, and follows the resistors and capacitors on it to the nets behind them. `berc part` does the same for one part: each of its pins with the net it is on and where that net goes.

Both commands read the design the way `berc check` reads it, and they run no check unless you ask for findings. A large board answers in a few seconds.

## Asking about a net

Give the command a name and the design. The design is a directory with one design in it, or a design file, and defaults to the current directory:

```console
$ berc net VBUS_SENSE hw/board
/VBUS_SENSE  signal
  names   VBUS_SENSE  local  / x4
  sheets  /

pins (4)
  IC       U1.3  PA0 (PA0/ADC1_IN1)  bidirectional  STM32  MCU  /
  passive  C1.1                      passive        100n        /
           R1.2                      passive        10K         /
           R2.1                      passive        20K         /

through passives (depth 1)
  ├─ C1 100n capacitor, filter -> GND (ground)
  ├─ R1 10K resistor, divider top -> +5V (rail 5 V)
  │  =  J1.1  Pin_1  passive  Header
  └─ R2 20K resistor, divider bottom -> GND (ground)

divider  R1 10K from +5V, R2 20K to GND: ratio 0.667, 3.333 V

rails
  U1  +3V3
```

The report has these parts:

- **The header** gives the net's full name and whether it is a signal, a rail with its voltage, or a ground.
- **Names** lists every label, global label, hierarchical label, sheet pin, and power symbol the net is drawn with, with the sheets each one is on. A name drawn several times on one sheet shows a count, such as `x4`.
- **Pins** lists every component pin on the net, grouped as ICs, other parts (transistors, switches, crystals), connectors, passives, and test points. Each pin shows its name, the alternate function chosen on the symbol, its electrical type, its unit for a symbol drawn in several units, the part's value, its class, the sheet it is drawn on, and `DNP` when the part is not fitted.
- **Through passives** is a tree of the two-pin passives on the net: resistors, capacitors, inductors, ferrite beads, diodes, fuses, net ties, and jumpers. Each branch names the part, its value, and its role, and then the net at its other end with the pins on that net (after `=`).
- **Divider** appears when the net has both a pull-up and a pull-down. It gives the ratio of the two sides, each side's resistors taken in parallel, and the voltage when the pull-ups come from one rail of known voltage.
- **Rails** lists each IC on the net, and each IC behind its resistors, ferrites, inductors, fuses, and links, with the rails it is supplied from. When two of these ICs share no rail, the section says `parts on different rails`: the signal crosses between supplies, and its levels deserve a look.

### Roles of the passives

A role says what a passive is between its two nets, as the checks see it:

| Role | Meaning |
|---|---|
| pull-up | A resistor from the net to a rail |
| pull-down | A resistor from the net to a ground |
| divider top | The upper resistor of a divider, from the net to a rail or to a net a part drives |
| divider bottom | The lower resistor of a divider, from the net to a ground |
| switched pull-up | A resistor to a net that a controller or a transistor switches high |
| series | A resistor, ferrite bead, net tie, or jumper between two signals |
| decoupling | A capacitor from a rail to a ground |
| filter | A capacitor from a signal to a ground |

A part that is not fitted keeps the role its connections give it, and shows `DNP`.

A net counts as a rail when its name, a power symbol, a power pin, or the project file says so. A name alone is not enough when a logic output drives the net. For example, a hub drives its `USB_VBUS` port power enable from an output pin, so that net counts as a signal. A resistor from it into a divider is then the divider's top, not a pull-up to a rail.

### How deep the tree goes

`--depth` sets how many passives deep the tree goes. The default is 1: the passives on the net and the nets just behind them. With `--depth 2`, the tree also follows the passives on those nets. `--depth 0` shows no tree.

The tree stops at rails and grounds, because they connect to most of the board. On a rail, it lists only the pins that use the rail as a signal: a hub's port power output on a USB VBUS rail, for example, but not the power inputs of the parts the rail supplies. A net the tree has already shown is marked `(above)` instead of being shown again.

When you ask about a rail or a ground itself, the capacitors between it and other rails or grounds are listed on one line, after the tree.

### The net as a drawing

`--sch` draws the net from top to bottom in place of the pin list and the tree. The net is a vertical line, and each pin and passive is attached to it from the right on its own row. Pin names, values, and net names therefore never overlap. A passive sits inline as `[R303 10K]`, and the net behind it continues as a short line of its own with its pins. A rail ends its line with `△` and a ground with `▽`:

```console
$ berc net USB_VBUS_S hw/board --sch
...
  /MCU/USB_VBUS_S
  ├── U301.55  PD2  bidirectional  STM32G474RET6  MCU
  ├──[R303 10K]──┬─ /USB_VBUS  resistor, divider top
  │              └── U2101.12  PRTPWR1/BC_EN1  bidirectional  USB2514B-I/M2
  └──[R304 100K]──── ▽ GND  resistor, divider bottom
...
```

`--depth` sets how far the drawing goes, as it does for the tree. A terminal or a file without box-drawing characters takes `--ascii`, which draws the same with `|`, `+`, `-`, `^`, and `v`. The report keeps its other sections: the names, the divider, the rails, and the findings.

## Names you can give

The name can be any of these:

1. The net's full name, such as `/MCU/USB_VBUS_S`.
2. A label drawn on any sheet, or the last part of a hierarchical name, such as `USB_VBUS_S`.
3. A pin as `REF.PIN`, with the pin's number or name, such as `U301.55` or `U301.PD2`. The report then names the pin it was asked for.

When nothing matches exactly, the command ignores case, and then looks for the name as a part of a net name or a label. When several nets match at the same step, it lists them all with their pin counts and stops:

```console
$ berc net HUB hw/board
berc: error: HUB matches 3 of them; name one:
  +3V3_HUB (2 pins)
  /HUB_EN (3 pins)
  /HUB_EN_S (3 pins)
```

Shell completion offers the nets of the design, by full name and by the last part of the name.

## Asking about a part

`berc part` takes a reference and shows the part's value, class, symbol, MPNs, footprint, sheet, and rails, and then each pin:

```console
$ berc part U1 hw/board --pins 'PA*'
U1  STM32  MCU
  symbol  Fixture:MCU
  sheet   /
  rails   +3V3

pins matching PA* (2)
  3  PA0 (PA0/ADC1_IN1)  bidirectional  /VBUS_SENSE  -> C1, R1, R2
  4  PA1                 bidirectional  /HUB_EN_S    -> R3, R4
```

After the arrow come the other ends of the pin's net: `REF.PIN` for ICs, connectors, and other parts, and only the reference for passives and test points. For a rail or a ground, the arrow shows only its kind, because the list would be long; `berc net` shows it.

`--pins` picks pins by number, name, alternate function, or net. A pattern with `*` or `?` is a glob, such as `PA*`. Any other pattern matches a pin number exactly or a part of the other texts, such as `usart`. Case does not matter.

## Findings and variants

`--findings` runs the checks and adds the findings that name the net, or the part and its pins, one line each. A finding that a waiver of the project file covers shows the waiver's reason. This takes as long as `berc check`.

`--variant` reads the design in one of its variants, so that `DNP` follows that variant.

## Output for programs

`--json` (or `--format json`) prints the report as JSON with a `schema` version. The fields carry the same names as the text sections: `names`, `pins`, `tree`, `divider`, `rails`, `cross_rail`, and `findings`. Each branch of the tree holds its `far` net with its `ends` and its own `branches`.

In Rust, `better_erc::lookup::net` and `better_erc::lookup::part` return the same reports.

## Listing every part

`berc parts list` lists the parts of one or more designs, one line per part with its value, class, symbol, MPNs, footprint, and number of pins:

```console
$ berc parts list hw/board
hw/board (9 parts)
  C1  100n   capacitor  Fixture:C    2 pins
  R4  100K   resistor   Fixture:R    2 pins  DNP
  U1  STM32  MCU        Fixture:MCU  4 pins
...
```

With `--format json`, every part also has its pins. The command reads each design once and runs no check, so a script that needs the parts of many boards makes one call instead of one per part:

```sh
berc parts list hw/*/*.kicad_pro --format json > parts.json
```

```json
{
  "schema": 1,
  "designs": [
    {
      "path": "hw/board",
      "parts": [
        {
          "schema": 1,
          "board": "board",
          "reference": "U1",
          "value": "STM32",
          "class": "MCU",
          "symbol": "Fixture:MCU",
          "mpns": [["Mpn1", "STM32G031F8P6"]],
          "footprint": "Package_SO:TSSOP-20_4.4x6.5mm_P0.65mm",
          "sheets": ["/"],
          "dnp": false,
          "rails": ["+3V3"],
          "pins": [
            { "pin": "1", "name": "VDD", "etype": "power_in", "use": "supply", "net": "+3V3",
              "power": { "kind": "rail", "volts": 3.3 }, "others": [] },
            { "pin": "5", "name": "PA2", "etype": "bidirectional", "use": "gpio", "net": null,
              "no_connect": true, "others": [] }
          ]
        }
      ]
    }
  ]
}
```

Each entry of `parts` is the report that `berc part --json` gives for that part. Parts that are not fitted are listed with `dnp` true. Power symbols are not parts and are left out.

| Field | Meaning |
|---|---|
| `designs[].path` | the path given on the command line |
| `designs[].error` | why the design could not be read; its `parts` are then empty. Absent when it was read |
| `class` | the part's class with its kind, such as `MCU` or `ferrite bead` |
| `symbol` | the library symbol, `Library:Name` |
| `mpns` | each MPN field with its value |
| `footprint` | the Footprint field; absent when it is empty |
| `pins[].etype` | the electrical type under KiCad's name, or `null` when the design has none |
| `pins[].use` | what the pin is for, as the checks read it from the part data, the pin's name, and its type; absent when nothing says, and on parts that are not fitted |
| `pins[].active_low` | for a use with an active level, whether that level is low; absent for other uses |
| `pins[].net` | the net's full name, or `null` |
| `pins[].no_connect` | true when a no-connect flag sits on the pin; absent when none does |
| `pins[].others` | the other ends of a signal net, as in the text report |

The uses are `supply`, `ground`, `power_output`, `switch_node`, `bootstrap`, `enable`, `output_enable`, `reset`, `chip_select`, `write_protect`, `hold`, `standby`, `power_good`, `interrupt`, `strap`, `address`, `mode`, `direction`, `feedback`, `compensation`, `soft_start`, `setting`, `internal_supply`, `reference`, `sense`, `analog_input`, `analog_output`, `crystal_in`, `crystal_out`, `clock_in`, `clock_out`, `thermistor`, `data`, `gpio`, `gate`, `drain`, `source`, `base`, `collector`, `emitter`, `anode`, `cathode`, `channel`, `exposed_pad`, and `no_connect`. `enable`, `output_enable`, `reset`, `chip_select`, `write_protect`, `hold`, and `standby` have an `active_low`.

`schema` changes when a field changes meaning or goes away. New fields and new uses may appear without it.

`--variant` marks the parts that the variant does not fit. `--jobs` sets how many designs are read at a time, 4 by default. The exit code is 2 when a design could not be read; the others are still listed.

In Rust, `better_erc::lookup::parts` returns the same list for one design.
