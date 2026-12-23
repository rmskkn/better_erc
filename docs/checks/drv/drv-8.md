# `DRV-8` Open-loop flyback with no minimum load on its output

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, CFG-5 |

**Missing:** transformer drivers without a stated minimum load; the input rating of an LDO behind the converter.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The converters whose datasheet asks for a minimum load because nothing feeds their output voltage back (`load_min` in the part database), and what loads the rail they make: their own output pin, or the rail behind the transformer and its rectifier. Resistors to ground are added up against the minimum load if the rated output current is known. A zener diode or TVS to ground counts as a clamp.

**What it catches.** An unregulated isolated module or a flyback converter with primary-side regulation whose output has no clamp and no resistor to ground, or resistors that take less than `load_share_min` (90 %) of the minimum load. A module with its transformer inside is a warning: its datasheet only stops guaranteeing the output below the minimum load.

**What it leaves out.** A converter without a minimum load in the part database, such as a transformer driver whose datasheet names no figure. A rail that only feeds regulators is not reported, but the input rating of the regulator must still cover the voltage without a load. A transformer with several rectified windings is not judged.

**Why it matters.** Without feedback the output voltage depends on the load. At no load the leakage energy charges the output capacitor with nothing to discharge it, and the voltage rises far above nominal: the next part on that rail (an LDO, an isolated transceiver) sees more than its rating as soon as the load is light or disconnected.

**Example.** An unregulated 5 V module with 200 mA makes the isolated supply of a CAN transceiver. Its datasheet specifies the output from 20 mA on, but the transceiver draws less while the bus is idle, so the supply can rise above the transceiver's rating.

**How to check.** Find the minimum load in the converter's datasheet: it is a share of the full output, often 10 % for an unregulated module and 0.5 % to 2 % for primary-side regulation. Compare it with what the output draws in its quietest state.

The default of `load_share_min` is a chosen value, not a datasheet figure.

**Fix.** A minimum-load resistor or a zener clamp at the output, sized from the datasheet's no-load voltage; or a regulated topology.

**References.** SN6501 §8.2.2 "Detailed Design Procedure" (LDO strongly advised), §8.2.2.2 "LDO Selection" (no-load output VIN-max × n); Wikipedia, Flyback converter "Operations" (primary-side sensing needs a minimum load).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-8"]`, or for one run with `--set DRV-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-8.load_share_min` | 0.9 | the least share of the converter's minimum load that resistors on its output must take |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-8` reports on it.

### `drv-8_minimum_load`

<div class="berc-sheet" markdown>
![The test schematic drv-8_minimum_load](../../assets/schematics/drv-8_minimum_load.svg#only-light){ width="2717" }
![The test schematic drv-8_minimum_load](../../assets/schematics/drv-8_minimum_load-dark.svg#only-dark){ width="2717" }
</div>

```text
  error      DRV-8 #8jz     U2 makes +5V_B without feedback from it and needs a load of 0.5 % of its full output, but no resistor or zener to ground loads it: the voltage rises when the parts on the rail draw little
                            net +5V_B, part U2
                            U2 minimum load = 0.5 % (datasheet LT8302G p. 17, of the full output power)
                            fix: a resistor to ground that takes the minimum load, or a zener diode a little above the output voltage
                            input in1:206d507777205651
  warning    DRV-8 #w6d     U1 makes +5V_A without feedback from it and needs a load of 20 mA, 10 % of its full output, but no resistor or zener to ground loads it: the voltage rises when the parts on the rail draw little
                            net +5V_A, part U1
                            U1 minimum load = 10 % (datasheet B0505MT selection guide p. 1, 20 mA of 200 mA)
                            U1 rated output current = 200 mA (datasheet B0505MT selection guide p. 1)
                            fix: a resistor to ground that takes the minimum load, or a zener diode a little above the output voltage
                            input in1:fc3debccab5b1d8f
  warning    DRV-8 #mma     U3 makes +5V_C without feedback from it and needs a load of 20 mA, 10 % of its full output, but R3 take only 500 µA: the voltage rises when the parts on the rail draw little
                            net +5V_C, part U3
                            related: part R3
                            U3 minimum load = 10 % (datasheet B0505MT selection guide p. 1, 20 mA of 200 mA)
                            U3 rated output current = 200 mA (datasheet B0505MT selection guide p. 1)
                            fix: a resistor to ground that takes the minimum load, or a zener diode a little above the output voltage
                            input in1:c721c416731af981
```

<!-- berc:generated-end -->
