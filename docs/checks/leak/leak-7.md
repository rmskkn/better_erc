# `LEAK-7` Battery measurement divider always connected

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2 |

**Data it needs:** graph, part classes, values, rails. **Folds in:** [`LEAK-1`](leak-1.md).

<!-- berc:facts-end -->

**Looks at.** The battery rails (batteries' positive terminals, rails named `VBAT` or `+BATT`, and rails they feed through parts that always conduct), resistor values, ADC and MCU IO pins.

**What it catches.** A divider from a battery rail to ground whose tap goes to an ADC, with no switch: the battery-measurement form of `LEAK-1`.

**Why it matters.** The battery is measured a few times an hour but the divider drains it all the time. 100 kΩ + 100 kΩ on a 4.2 V cell is 21 µA, often more than everything else in sleep together.

**Example.** A CR2032 (≈ 220 mAh) board measuring its own cell through 100 kΩ / 100 kΩ: 15 µA at 3 V, about 1.7 years of the cell spent on the divider alone, before the MCU does anything.

**How to check.** Find the battery rails as `LEAK-5` does (`NET-5`). From each, follow two or more fitted resistors in series, at most `max_chain`, to a ground. The divider is a measurement when a tap, or a net one series part away, has a pin named as an ADC input (`ADC1`, `AIN3`) or an IO pin of an MCU that is no reset or enable. Report it when its total resistance is below `min_resistance` (1 MΩ, a chosen value: 4.2 µA from a full Li-ion cell); the current is stated when the rail's voltage is known, from its name or the project file (`CFG-2`). A transistor or switch in the chain keeps the check quiet. A divider that also draws more than `LEAK-1` allows gets one finding: this one, naming `LEAK-1` and with its severity.

**Fix.** Switch the top of the divider with a PMOS (driven by a small NMOS from a GPIO), or the bottom with an NMOS where the ADC input can tolerate the full voltage when off; or go to 1-10 MΩ with a capacitor at the tap sized for the ADC's sampling charge.

**References.** Microchip analog TB §5: Figure 5-2 (a switched divider; the low-side switch only works for supplies at or below the MCU supply, hence a high-side switch for a battery above it), the capacitor across the lower resistor for ADC acquisition; catalogue `LEAK-1`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LEAK-7"]`, or for one run with `--set LEAK-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LEAK-7.min_resistance` | 1000000 ohm | the total resistance from which a divider may stay on the battery |
| `LEAK-7.max_chain` | 3 | the most resistors in series followed from a battery rail to a ground |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LEAK-7` reports on it.

### `leak-7_battery_dividers`

<div class="berc-sheet" markdown>
![The test schematic leak-7_battery_dividers](../../assets/schematics/leak-7_battery_dividers.svg#only-light){ width="2928" }
![The test schematic leak-7_battery_dividers](../../assets/schematics/leak-7_battery_dividers-dark.svg#only-dark){ width="2928" }
</div>

```text
  warning    LEAK-7 #j58    divider R3 and R4 (20 kΩ) from +BATT to GND for U2.4 (PA1) draws 185 µA all the time, not only while it is read (also LEAK-1)
                            net +BATT, part R3, part R4
                            related: net GND, pin U2.4
                            divider resistance = 20 kΩ (derived the Value fields along the chain, in series)
                            min_resistance = 1 MΩ (derived LEAK-7 default)
                            rail voltage = 3.7 V (project leak-7_battery_dividers.berc.toml nets."+BATT".voltage)
                            fix: switch the top of the divider with a PMOS driven from an IO pin, or go to 1-10 MΩ with a capacitor at the tap for the ADC's sampling charge
  suggestion LEAK-7 #awb    divider R1 and R2 (200 kΩ) from +BATT to GND for U2.3 (PA0) draws 18.5 µA all the time, not only while it is read
                            net +BATT, part R1, part R2
                            related: net GND, pin U2.3
                            divider resistance = 200 kΩ (derived the Value fields along the chain, in series)
                            min_resistance = 1 MΩ (derived LEAK-7 default)
                            rail voltage = 3.7 V (project leak-7_battery_dividers.berc.toml nets."+BATT".voltage)
                            fix: switch the top of the divider with a PMOS driven from an IO pin, or go to 1-10 MΩ with a capacitor at the tap for the ADC's sampling charge
```

LEAK-7 also fires on the test schematics of other checks: `mux-6_analog_on_digital_pin`.

<!-- berc:generated-end -->
