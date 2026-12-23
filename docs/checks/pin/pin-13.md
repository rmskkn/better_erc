# `PIN-13` Reverse protection by a series diode on an input over about 1 A

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2, RPT-2 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The diodes in series with a power input of the board, the current that the project file states for the net on either side, and the forward voltage in the [part data](../../part-database.md).

**What it catches.** A series diode used as reverse polarity (or ORing) protection on an input that carries more than 1 A (`max_current`).

**Why it matters.** The diode drops its forward voltage at the full load current: 0.4-0.7 V at a few amperes is watts of heat in a small package and that much headroom taken from the regulator behind it, which on a low input (a cranking battery, 5 V USB) can be the difference between regulating and not.

**Example.** TI's comparison: a 2 A load through a series diode dissipates about 1.4 W. The same 2 A through a PMOS of 20 mΩ drops 40 mV and dissipates 80 mW. A 1N5819W diode-OR that only carries the input current of a small 3.3 V buck, a few hundred milliamperes at most, is fine as it is.

**How to check.** Find the diodes between a connector or battery that brings power in and the converters and loads behind it, and multiply their forward voltage by the input current.

The project file has to state a current: `[nets."NAME"] current`. Without one the check does not run. It counts when all of it goes through the diode. For a net behind the diode, there must be no other way in except other diodes, whose supplies may be off. For a net in front of it, nothing else may take any of the current.

The dissipation is in the message when the diode's forward voltage is in the part data. The rectifier of a boost converter is not a protection diode and is left out. The 1 A of `max_current` is a chosen value: set it for the heat the board can take.

**Fix.** A PMOS with its gate pulled to ground through a resistor and clamped by a zener (`PIN-17`), or an ideal-diode controller with an NMOS (LM74700-Q1).

**References.** SLVA862A §2 (2 A gives about 1.4 W in the diode); SLVAE57 §2 (drawbacks of Schottky diodes), §4.1 (PMOS); SLVA139 Table 1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-13"]`, or for one run with `--set PIN-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-13.max_current` | 1 A | the current above which a series diode is worth replacing by a transistor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-13` reports on it.

### `pin-13_series_diode`

<div class="berc-sheet" markdown>
![The test schematic pin-13_series_diode](../../assets/schematics/pin-13_series_diode.svg#only-light){ width="2766" }
![The test schematic pin-13_series_diode](../../assets/schematics/pin-13_series_diode-dark.svg#only-dark){ width="2766" }
</div>

```text
  suggestion PIN-13 #aqm    D1 is in series with the supply from J1 and carries the 2 A of +VSYS_A: at a forward voltage of 550 mV it burns about 1.1 W, and the board gets that much less voltage
                            net +12V_A, net +VSYS_A, part D1
                            related: part J1
                            largest current for a diode = 1 A (derived PIN-13 default)
                            D1 forward voltage = 550 mV (datasheet PMEG60T30ELR table 1 p. 1, 3 A, 25 °C)
                            +VSYS_A current = 2 A (project pin-13_series_diode.berc.toml nets."+VSYS_A".current)
                            fix: a P-channel MOSFET with its gate pulled to ground and clamped, or an ideal-diode controller with an N-channel MOSFET
                            input in1:309976bf22d40365
  suggestion PIN-13 #m4n    D3 is in series with the supply from J3 and carries the 1.5 A of +12V_C: its forward voltage is lost as heat and as headroom of the regulators behind it
                            net +12V_C, net +VSYS_C, part D3
                            related: part J3
                            largest current for a diode = 1 A (derived PIN-13 default)
                            +12V_C current = 1.5 A (project pin-13_series_diode.berc.toml nets."+12V_C".current)
                            fix: a P-channel MOSFET with its gate pulled to ground and clamped, or an ideal-diode controller with an N-channel MOSFET
                            input in1:b3577da2b091233b
```

<!-- berc:generated-end -->
