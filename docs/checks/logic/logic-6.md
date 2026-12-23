# `LOGIC-6` Current through one pin above its maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, part data, signal following.

<!-- berc:facts-end -->

**Looks at.** The absolute maximum current of each output and port (the part database), the resistors and LEDs between its net and the rails, the rail voltages, and the forward voltages of the LEDs (the part database, else their colour).

**What it catches.** An output or port whose load draws more than the pin's absolute maximum: LEDs with too small a series resistor, several LED branches that are each fine, or a low-value pull on a line the pin drives.

**Why it matters.** Beyond the rated current the output's VOH and VOL mean nothing, and the pin's transistors heat and degrade. The part does not fail at once, which is why it ships.

**Example.** A red LED with 22 Ω from an STM32F030 port to ground. At 3.3 V about 50 mA flow, and the pin is rated for 25 mA.

**How to check.** For each pin with a `current_max`, follow resistors, ferrites, fuses and forward-biased LEDs to a rail or ground. The current of a branch is the voltage across it, less the forward voltages, divided by its resistance. The branches that conduct at one level of the pin add up, and the higher of the two levels counts. Pins of one part tied to one net are taken to drive together, and each carries an equal share. Without part data an LED has the highest usual voltage of its colour, so the current is a low estimate. The voltages by colour are chosen values. A resistor straight to a rail counts only for a pin that surely drives: an output, or a port with an input of another part on its net. An LED without any resistor is `DRV-17`. Loads whose resistance is not known (relay coils, buzzers, motors) are not judged.

**Fix.** A larger series resistor, or a transistor or driver IC between the pin and the load.

**References.** DS9773 table 19 (STM32F030, absolute maximum currents); AN4899 §5.1.4; AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LOGIC-6"]`, or for one run with `--set LOGIC-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LOGIC-6.red_forward` | 2.2 V | the highest usual forward voltage of a red, orange, amber or yellow LED without part data |
| `LOGIC-6.green_forward` | 3.3 V | the highest usual forward voltage of a green LED without part data |
| `LOGIC-6.blue_forward` | 3.5 V | the highest usual forward voltage of a blue or white LED, or one of no stated colour, without part data |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LOGIC-6` reports on it.

### `logic-6_pin_currents`

<div class="berc-sheet" markdown>
![The test schematic logic-6_pin_currents](../../assets/schematics/logic-6_pin_currents.svg#only-light){ width="2203" }
![The test schematic logic-6_pin_currents](../../assets/schematics/logic-6_pin_currents-dark.svg#only-dark){ width="2203" }
</div>

```text
  error      LOGIC-6 #v13   U1.2 (PA0) sources 50 mA through D1 and R1 to GND, above its absolute maximum of 25 mA (estimate)
                            part D1, part R1, pin U1.2
                            related: net +3V3, net GND
                            U1.2 maximum current = 25 mA (DS9773 table 18 p. 43, table 19 p. 44, table 46 p. 62, table 47 p. 64, pinout table 11 p. 28 to 33, VDD supplies the I/Os p. 13) (partdb builtin:st/stm32f030.toml STM32F030)
                            +3V3 voltage = 3.3 V (sch logic-6_pin_currents.kicad_sch)
                            D1 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            fix: a larger series resistor, or a transistor or driver between the pin and the load
                            input in1:28ae00b9173ef871
  error      LOGIC-6 #p8g   U1.5 (PA3) sources 46.809 mA through D3, D4, R4 and R5 to GND, above its absolute maximum of 25 mA (estimate)
                            part D3, part D4, part R4, part R5, pin U1.5
                            related: net +3V3, net GND
                            U1.5 maximum current = 25 mA (DS9773 table 18 p. 43, table 19 p. 44, table 46 p. 62, table 47 p. 64, pinout table 11 p. 28 to 33, VDD supplies the I/Os p. 13) (partdb builtin:st/stm32f030.toml STM32F030)
                            +3V3 voltage = 3.3 V (sch logic-6_pin_currents.kicad_sch)
                            D3 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D4 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            fix: a larger series resistor, or a transistor or driver between the pin and the load
                            input in1:e55bf5afe8a1f66e
  error      LOGIC-6 #6m0   U1.4 (PA2) sinks 33 mA through R3 from +3V3, above its absolute maximum of 25 mA
                            part R3, pin U1.4
                            related: net +3V3
                            U1.4 maximum current = 25 mA (DS9773 table 18 p. 43, table 19 p. 44, table 46 p. 62, table 47 p. 64, pinout table 11 p. 28 to 33, VDD supplies the I/Os p. 13) (partdb builtin:st/stm32f030.toml STM32F030)
                            +3V3 voltage = 3.3 V (sch logic-6_pin_currents.kicad_sch)
                            fix: a larger series resistor, or a transistor or driver between the pin and the load
                            input in1:e0f1e12b3f637429
```

<!-- berc:generated-end -->
