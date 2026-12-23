# Calculations

A schematic shows two resistors, but the question is usually a different one: what voltage does the microcontroller see, and how far can it be off? better_erc finds such circuits in a design by itself and works out their figures. Each figure comes with its tolerance and with the source of every value it was computed from.

A **calculation** covers one kind of circuit, such as voltage dividers. Each circuit that it finds is an **entry**: a title, the parts and nets it is about, and its figures.

## Calculations on the command line

`berc calc` shows the figures of a design. The design is the current directory unless you name one:

```sh
berc calc hw/board --only divider
```

```text
Power state: everything on

Voltage dividers

  /VBUS_SENSE from +5V
    Tap voltage                 3.333 V   3.22 V to 3.443 V
    Top voltage                 5 V
    Ratio                       0.6667    0.6441 to 0.6885
```

These options choose what you see:

| Option | What it does |
|---|---|
| `--list` | lists the calculations with their inputs, without reading a design |
| `--only NAME` | shows one calculation; repeat it for more |
| `--part R12` | shows only the circuits with this part |
| `--net VBUS_SENSE` | shows only the circuits with this net |
| `--state NAME` | takes the voltages of a power state from the [project file](project-file.md) |
| `--variant NAME` | counts the parts that this variant fits |
| `--set KEY=VALUE` | gives an input to the one calculation in `--only` |
| `--format text`, `json`, or `md` | selects text for the terminal, JSON for a program, or Markdown for a design document |

An input replaces a value that the design would give. For example, this command shows the dividers with 5.25 V on top:

```sh
berc calc --only divider --set top=5.25
```

## Calculations in the app

The Calculations page (Ctrl+9) has the same figures. The list on the left groups the entries by calculation. A click on an entry shows it on the right and selects its parts and nets in every other view. The names on the right work in the same way, one part or net at a time.

A click on the title of a calculation shows its inputs. Type a value and press Enter. An input that takes a net or a part can also use the one that is selected in another view. The figures hold in the power state chosen in the top bar.

## How to read a figure

The first number is the nominal value: every part has exactly the value that is written on it. The two numbers after it are the lowest and the highest values when every part is somewhere within its tolerance. A figure without them has no tolerance.

Each entry ends with the values it rests on. A resistance usually comes from the schematic, and a tolerance comes from a field of the symbol, the order code, or the [part facts](parts.md). When no source states the tolerance of a resistor, better_erc assumes 5 % and says so. State the tolerance in the schematic to get narrower ends.

A figure that better_erc cannot work out is `unknown`, and the reason stands beside it. The reason names the missing value and where you can state it. An unknown figure is never shown as zero.

## Voltage dividers

A voltage divider is a chain of resistors from a net down to the ground, with an integrated circuit that reads a net between them. That net is the **tap**, and the net at the upper end is the **top**. The entry `/VBUS_SENSE from +5V` is the divider that makes `/VBUS_SENSE` out of `+5V`.

| Figure | What it means |
|---|---|
| Tap voltage | the voltage on the tap without a load |
| Top voltage | the voltage that the divider divides |
| Ratio | the tap voltage as a share of the top voltage |
| Coefficient | the factor from the tap voltage back to the top voltage, for firmware that measures the tap |
| Source impedance | the resistance that the pin on the tap sees: both sides of the divider in parallel |
| Divider current | the current that the divider takes from the top |
| Shift by leakage | how far the leakage current of the pins on the tap can move the tap voltage |
| Highest voltage, resistors | the highest top voltage at which every resistor stays within its working voltage and its power |
| Highest voltage, pins | the highest top voltage at which every pin on the tap stays within its limit |

The two highest voltages take the tolerances at their worst. They matter most on high-voltage inputs, where one resistor of a chain can exceed its working voltage long before it gets warm. A table lists each resistor with its voltage, its power, and the top voltage that it allows.

The input `top` sets the voltage of the top. Use it when the design states no voltage for that net, or to see the divider at another voltage.
