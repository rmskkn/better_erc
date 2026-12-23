# `BAT-2` Charger thermistor pin floating or tied so it disables charging

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The thermistor pins of battery chargers (`TS`, `NTC`, `THERM`), what is wired to them, and the resistor that the datasheet gives for a design without a thermistor: `ts_resistor` in the [part data](../../part-database.md).

**What it catches.** A charger's temperature-sense input (TS, NTC, THERM) that is left unconnected, tied to ground or to a rail, or held by a fixed resistor outside the charger's temperature window, instead of going to a thermistor in the pack or to the fixed resistor the datasheet gives for "no thermistor".

**What it leaves out.** A charger without `ts_resistor` in its part data: some parts turn the function off with a pin tied to ground, so without the datasheet no wiring is wrong. A pin with a thermistor, a connector, an IC or a resistor to a rail on it.

**Why it matters.** The charger reads the TS voltage against a window: too high reads as cold, too low as hot, and either suspends charging. A floating pin is pulled out of the window by the charger's own bias current, so the board never charges; tied to ground it reads as a permanently hot pack. Each family documents one specific way to disable the check, and it differs between parts.

**Example.** A BQ24075 with TS tied to ground "because there is no thermistor": TS reads below the hot threshold and charging stays suspended, while CHG keeps showing "charging". The datasheet asks for a 10 kΩ resistor from TS to VSS, or a 103AT-2 type 10 kΩ NTC in the pack.

**How to check.** Follow the thermistor pin through direct connections and 0 Ω resistors. Flag it when nothing but capacitors and test points is there, when it ends on a ground or a rail, and when the resistors to ground together read as too hot or too cold. The limits come from the `min` and `max` of `ts_resistor`: for the BQ2407x 4.6 kΩ (330 mV at 72 µA) and 25.6 kΩ (2.0 V at 78 µA). Without them the resistance may differ from the datasheet's value by `resistor_tolerance`, a chosen value.

**Fix.** Wire the pack's thermistor, or the fixed resistor (or divider) the datasheet documents for "TS not used".

**References.** BQ2407x §9.3.6 (battery pack temperature monitoring, 10 kΩ from TS to VSS when not used), §10.2.2.3 (TS function), §7 (pin functions, TS), §8.5 (INTC, VHOT, VCOLD).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BAT-2"]`, or for one run with `--set BAT-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BAT-2.resistor_tolerance` | 0.5 | how far a fixed resistor may differ from the datasheet's value, as a fraction of it, where the part data gives no limits |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-2` reports on it.

### `bat-2_thermistor_pins`

<div class="berc-sheet" markdown>
![The test schematic bat-2_thermistor_pins](../../assets/schematics/bat-2_thermistor_pins.svg#only-light){ width="2742" }
![The test schematic bat-2_thermistor_pins](../../assets/schematics/bat-2_thermistor_pins-dark.svg#only-dark){ width="2742" }
</div>

```text
  warning    BAT-2 #2pe0    U1.5 (TS) is not connected, where U1 needs a battery thermistor or 10 kΩ to ground: it reads a battery outside its temperature range and does not charge
                            pin U1.5
                            U1 resistor in place of a thermistor = 10 kΩ (datasheet SLUS810N table 7-1 p. 9, section 9.3.6 p. 29; limits from VHOT, VCOLD and INTC, table 8.5)
                            fix: the thermistor of the battery pack, or 10 kΩ from the pin to ground when the pack has none
                            input in1:f9fb6e2b20cce730
  warning    BAT-2 #zzh     U10.5 (TS) has 47 kΩ to ground (R4), where U10 needs a battery thermistor or 10 kΩ to ground: it reads a battery outside its temperature range and does not charge
                            pin U10.5
                            related: part R4
                            resistance to ground = 47 kΩ (derived the Value fields of the resistors on the pin, in parallel)
                            U10 resistor in place of a thermistor = 10 kΩ (datasheet SLUS810N table 7-1 p. 9, section 9.3.6 p. 29; limits from VHOT, VCOLD and INTC, table 8.5)
                            fix: the thermistor of the battery pack, or 10 kΩ from the pin to ground when the pack has none
                            input in1:94d5f377f9036777
  warning    BAT-2 #t6j     U2.5 (TS) is tied to GND, where U2 needs a battery thermistor or 10 kΩ to ground: it reads a battery outside its temperature range and does not charge
                            pin U2.5
                            related: net GND
                            U2 resistor in place of a thermistor = 10 kΩ (datasheet SLUS810N table 7-1 p. 9, section 9.3.6 p. 29; limits from VHOT, VCOLD and INTC, table 8.5)
                            fix: the thermistor of the battery pack, or 10 kΩ from the pin to ground when the pack has none
                            input in1:7c875c01fee6ef4e
  warning    BAT-2 #30z     U3.5 (TS) is tied to +5V, where U3 needs a battery thermistor or 10 kΩ to ground: it reads a battery outside its temperature range and does not charge
                            pin U3.5
                            related: net +5V
                            U3 resistor in place of a thermistor = 10 kΩ (datasheet SLUS810N table 7-1 p. 9, section 9.3.6 p. 29; limits from VHOT, VCOLD and INTC, table 8.5)
                            fix: the thermistor of the battery pack, or 10 kΩ from the pin to ground when the pack has none
                            input in1:2e16dfb866b48853
  warning    BAT-2 #ena     U4.5 (TS) has 1 kΩ to ground (R1), where U4 needs a battery thermistor or 10 kΩ to ground: it reads a battery outside its temperature range and does not charge
                            pin U4.5
                            related: part R1
                            resistance to ground = 1 kΩ (derived the Value fields of the resistors on the pin, in parallel)
                            U4 resistor in place of a thermistor = 10 kΩ (datasheet SLUS810N table 7-1 p. 9, section 9.3.6 p. 29; limits from VHOT, VCOLD and INTC, table 8.5)
                            fix: the thermistor of the battery pack, or 10 kΩ from the pin to ground when the pack has none
                            input in1:f5abea22fce83410
```

<!-- berc:generated-end -->
