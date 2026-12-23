# `DRV-1` MOSFET gate threshold vs driving level

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The highest VGS(th) of each MOSFET (part data) and the largest gate-source voltage its circuit gives it. The gate voltage comes from the logic pins, transistors and buttons that drive the gate and from its pull resistors and dividers.

**What it catches.** A MOSFET whose gate is driven by a level that does not reach well above its threshold voltage VGS(th) (maximum value, over temperature), so the FET may not turn on at all.

**Why it matters.** VGS(th) is the voltage where the FET just starts to conduct (a drain current of 250 µA or 1 mA in most datasheets), not where it is fully on. A 3.3 V GPIO on a FET with VGS(th) up to 4 V leaves some parts off and others half-on: the sample on the bench works, the production lot does not, and a half-on FET in a load path heats until it fails.

**Example.** An IRF540N (VGS(th) 2-4 V) switching a 12 V fan directly from a 3.3 V MCU pin: it works on one board and not on the next. An AO3400 class part, specified at 2.5 V, does the same job from 3.3 V.

**How to check.** For each FET, the high level of the gate net (the driving pin's VOH, `NET-7`, or the rail the gate is pulled to, `NET-5`) against VGS(th) max from the part data. The drive has to be at least `threshold_margin` (0.2 V) above it. A transistor that clears this limit goes on to `DRV-20`, which checks RDS(on), so each transistor gets one finding. The check reports nothing when something on the gate net has a level that is not known, such as a connector or an analog output, when the source is on no rail or ground with a known voltage, or when the part database has no figure for the transistor. A P-channel MOSFET whose gate only resistors hold is left to `PIN-17`.

The default of `threshold_margin` is a chosen value, not a datasheet figure.

**Fix.** A logic-level FET specified at the available drive, or a gate driver or level shifter.

**References.** AN11158 §2.6.1 "Static characteristics" (Table 5, Fig. 6 VGS(th) over temperature, Fig. 7 subthreshold current); SLVA716 §2.3 "Vth Voltage Disadvantage"; AoE3 chapter 3.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-1"]`, or for one run with `--set DRV-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-1.threshold_margin` | 0.2 V | how far above the maximum VGS(th) the gate drive has to be, for the threshold's rise in the cold |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-1` reports on it.

### `drv-1_gate_threshold`

<div class="berc-sheet" markdown>
![The test schematic drv-1_gate_threshold](../../assets/schematics/drv-1_gate_threshold.svg#only-light){ width="2609" }
![The test schematic drv-1_gate_threshold](../../assets/schematics/drv-1_gate_threshold-dark.svg#only-dark){ width="2609" }
</div>

```text
  error      DRV-1 #q1c     Q1 gets 3.3 V between gate and source from U1.3 (PA0), and its threshold is up to 4 V: it may not turn on
                            net /GATE1, part Q1
                            related: net /LOAD1, net GND, pin U1.3
                            Q1 type = N-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q1 VGS(th) max = 4 V (PSMN4R8 p. 5) (partdb builtin:nexperia/psmn4r8-100bse.toml PSMN4R8-100BSE)
                            fix: a logic-level MOSFET specified at this drive, or a higher gate voltage
                            input in1:7ee2ca61a33f971c
  error      DRV-1 #31f     Q5 gets 877.193 mV between gate and source from Q6.3 (D), and its threshold is up to 1.3 V: it may not turn on
                            net /GATE5, part Q5
                            related: net +5V, net /LOAD5, pin Q6.3
                            Q5 type = P-channel MOSFET (derived class from the library symbol)
                            +5V voltage = 5 V (derived voltage from the net name)
                            Q5 VGS(th) max = 1.3 V (AO3401A p. 2) (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: a logic-level MOSFET specified at this drive, or a higher gate voltage
                            input in1:3a7d5fab833d8722
```

DRV-1 also fires on the test schematics of other checks: `drv-20_on_resistance`, `drv-21_gate_near_threshold`.

<!-- berc:generated-end -->
