# `CONN-19` High voltage and logic on adjacent pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, VIEW-11 |

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** The voltages of the rails on a connector's pins, the parts that the signals next to them reach, and the pin positions from the rows and columns in the footprint name (the symbol name where there is no footprint).

**What it catches.** A rail well above the logic level (a battery, 12-48 V, a VBUS that can reach 20 V) on a pin next to a logic or analog signal of the same connector.

**Why it matters.** Two failure modes: creepage and clearance inside the housing and on the board between the two pads (the rating of `CONN-12` assumes a voltage between any neighbours), and the far more common wrong-pin fault, where a shifted plug, a bent pin or a probe bridges the high voltage onto the logic pin, which survives at most a few volts above its rail.

**Example.** On the header of a USB hub board, a switched VBUS on pin 10 (5 V, up to 20 V once the host negotiated PD) sits between USB D− on pin 9 (a downstream port of the hub) and a relay output on pin 11. A probe slipping from pin 10 to pin 9 puts up to 20 V on the hub's downstream D−.

**How to check.** Take each pin pair next to each other in a row or straight across the rows. Report a rail at or above `high_voltage` next to a signal that reaches a pin of an MCU, FPGA, memory, logic part, translator, analog switch, op-amp or comparator, when the rail is at least `ratio` times that part's own supply. The pin counts as reached directly or through a series resistor of at most `max_series`. A rail counts with the top of the range the project file states as its `voltage`, else with its voltage, so a VBUS that USB PD can raise needs its range there. The check is quiet where a voltage or the numbering is not known (a two-row power connector numbers its pins its own way), and on connectors whose pinout is fixed by a standard or by their `Internals`. A motor or relay output that is no rail is not seen. The three settings are chosen values.

**Fix.** A ground or a spare pin between them, the high-voltage net at the end of the row, or on its own connector; creepage per the voltage (IEC 62368-1, IPC-2221) on the board under the connector.

**References.** IEC 62368-1; IPC-2221; DS13560 Table 22 (what a logic pin may take); catalogue `CONN-12`, `CONN-18`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-19"]`, or for one run with `--set CONN-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-19.high_voltage` | 9 V | a net below this is no high voltage next to a logic pin |
| `CONN-19.ratio` | 2 | a net at this many times the supply of the part behind the logic pin, or more, is high for it |
| `CONN-19.max_series` | 1000 Ω | a series resistor above this limits the fault current: the pin behind it is not reached |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-19` reports on it.

### `conn-19_high_voltage_next_to_logic`

<div class="berc-sheet" markdown>
![The test schematic conn-19_high_voltage_next_to_logic](../../assets/schematics/conn-19_high_voltage_next_to_logic.svg#only-light){ width="2263" }
![The test schematic conn-19_high_voltage_next_to_logic](../../assets/schematics/conn-19_high_voltage_next_to_logic-dark.svg#only-dark){ width="2263" }
</div>

```text
  warning    CONN-19 #4jf   connector J3 has +12V (12 V) next to /AIN (pins 1 and 2): a shifted plug, a bent pin or a probe puts 12 V on U1.8, supplied from 3.3 V
                            net +12V, net /AIN, part J3
                            related: pin J3.1, pin J3.2, pin U1.8
                            +12V = 12 V (derived voltage from the net name)
                            supply of U1 = 3.3 V (derived voltage from the net name)
                            high_voltage = 9 (derived CONN-19 default)
                            ratio = 2 (derived CONN-19 default)
                            fix: a ground or a spare pin between them, the high voltage at the end of the row, or its own connector
                            input in1:8bdf6e838f2803c8
  warning    CONN-19 #7fn   connector J1 has +12V (12 V) next to /RPM (pins 1 and 2): a shifted plug, a bent pin or a probe puts 12 V on U1.7, supplied from 3.3 V
                            net +12V, net /RPM, part J1
                            related: pin J1.1, pin J1.2, pin U1.7
                            +12V = 12 V (derived voltage from the net name)
                            supply of U1 = 3.3 V (derived voltage from the net name)
                            high_voltage = 9 (derived CONN-19 default)
                            ratio = 2 (derived CONN-19 default)
                            fix: a ground or a spare pin between them, the high voltage at the end of the row, or its own connector
                            input in1:8bdf6e838f2803c8
```

<!-- berc:generated-end -->
