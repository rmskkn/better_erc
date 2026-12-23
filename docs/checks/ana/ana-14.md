# `ANA-14` Current sense amplifier common-mode rating below the bus

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The sense inputs of current-sense amplifiers and monitors whose part data gives a limit for those pins, and the highest voltage of the rail that they reach through the shunt and the filter resistors. The voltage comes from the rail's name, its regulator or the project file.

**What it catches.** A current-sense amplifier on a rail whose highest voltage is above the amplifier's absolute maximum or above its common-mode range.

**Why it matters.** High-side sense amplifiers are sold in voltage classes: 26 V, 36 V, 80 V, 100 V and more. Above the operating range the reading is wrong; above the absolute maximum the inputs are destroyed, and with them often the ADC behind them. A family member at a lower class is a drop-in footprint, so a BOM substitution or a design reused on a higher bus gets there without anyone touching the schematic.

**Example.** An INA181 (common-mode −0.2 V to +26 V) copied from a 12 V design onto a 48 V battery bus. Inside its class it can still be marginal: on a USB PD port the steady 20 V fits, but the datasheet has a section on common-mode transients above 26 V, which a hot-plug of a 20 V source with long cables can produce.

**How to check.** Compare the highest voltage of the bus with the common-mode range and the absolute maximum in the datasheet. Give the project file the highest voltage of a rail that varies, such as a battery or a negotiated USB PD supply (`voltage` under `[nets]`). Inputs that also reach ground through a shunt or a divider are not checked. A bus without a known voltage, or an amplifier without part data, is not checked. Transients above the stated voltage are not known to the check. Regulators, chargers and load switches with sense pins are not checked.

The default of `max_series` is a chosen value, not a datasheet figure.

**Fix.** A part of the right class, or a sense topology that keeps the amplifier at low common mode (low-side shunt, a level-shifting high-voltage sense part); transient protection where the bus rings.

**References.** INA181 §7.3.3 (wide input common-mode range), §8.3.1 (common-mode transients greater than 26 V); MT-068 (high common-mode current sensing).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-14"]`, or for one run with `--set ANA-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-14.max_series` | 1000 ohm | the most resistance between the bus and a sense input: the shunt and a filter resistor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-14` reports on it.

### `ana-14_common_mode`

<div class="berc-sheet" markdown>
![The test schematic ana-14_common_mode](../../assets/schematics/ana-14_common_mode.svg#only-light){ width="2495" }
![The test schematic ana-14_common_mode](../../assets/schematics/ana-14_common_mode-dark.svg#only-dark){ width="2495" }
</div>

```text
  error      ANA-14 #dap    U1 senses the current of +48V, up to 48 V, with an absolute maximum of 26 V at U1.3 (IN+) and U1.4 (IN-): the inputs are damaged
                            net +48V, part U1
                            related: pin U1.3, pin U1.4
                            +48V highest voltage = 48 V (derived voltage from the net name)
                            U1 absolute maximum = 26 V (datasheet SBOS793H tables 6.1 and 6.3 p. 7)
                            fix: a sense amplifier of a higher voltage class, or a shunt on the low side
                            input in1:b91ef3b79dc0135a
  error      ANA-14 #tsd    U2 senses the current of +48V, up to 48 V, with an absolute maximum of 26 V at U2.3 (IN+) and U2.4 (IN-): the inputs are damaged
                            net +48V, part U2
                            related: pin U2.3, pin U2.4
                            +48V highest voltage = 48 V (derived voltage from the net name)
                            U2 absolute maximum = 26 V (datasheet SBOS793H tables 6.1 and 6.3 p. 7)
                            fix: a sense amplifier of a higher voltage class, or a shunt on the low side
                            input in1:b91ef3b79dc0135a
  error      ANA-14 #eqf    U3 senses the current of /VMOTOR, up to 85 V, with a common-mode maximum of 80 V at U3.1 (IN-) and U3.8 (IN+): the reading is wrong
                            net /VMOTOR, part U3
                            related: pin U3.1, pin U3.8
                            /VMOTOR highest voltage = 85 V (project ana-14_common_mode.berc.toml nets."/VMOTOR".voltage)
                            U3 common-mode maximum = 80 V (datasheet SBOS662C tables 7.1 and 7.3 p. 4)
                            fix: a sense amplifier of a higher voltage class, or a shunt on the low side
                            input in1:3624845e899f5f7d
```

ANA-14 also fires on the test schematics of other checks: `pas-29_inrush_bypass`.

<!-- berc:generated-end -->
