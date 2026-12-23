# `ANA-19` DAC output into a load it cannot drive

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, IMP-9 |

**Missing:** pins with their own current (a regulator's feedback); DACs without load data.

**Data it needs:** graph, part classes, values, rails, pin roles, pin functions, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** DAC pins, the resistors and capacitors on the net, DAC drive limits (part data).

**What it catches.** An MCU or standalone DAC output connected to a resistive load below its minimum, a capacitance above its maximum, or a pin with its own current (an LDO feedback pin, a reference input), with no buffer.

**Why it matters.** On-chip DAC buffers are weak: the output sags under resistive load, rings or oscillates with capacitance, and stops a few hundred mV from the rails. With the buffer off the output is a resistor ladder of around 10 kΩ, and any load divides it.

**Example.** STM32G0B1: with the DAC buffer on, the load must be at least 5 kΩ to ground and at most 50 pF, and the output stays 0.2 V away from the rails; with it off, the output impedance is 9.6-13.8 kΩ. When the DAC sets an adjustable LDO's output through its feedback network, that network and the LDO's feedback pin are the DAC's load and must be checked against these numbers, or buffered.

**How to check.** For each DAC output in use (its function chosen in the schematic, or a net named for a DAC), compare the resistance to rails and ground with `dac_load_ohms`, and the capacitance on the net with `dac_load_cap`. The capacitance matters only while the DAC's buffer is on: it is reported when the load needs the buffer, because it would take more than `unbuffered_error` (5 %) of the level behind `dac_out_ohms`, or when the DAC has no other mode. Pins with a current of their own, such as a regulator's feedback pin, are for the reviewer.

The default of `unbuffered_error` is a chosen value, not a datasheet figure.

**Fix.** An op-amp follower after the DAC, a higher-impedance load, or the DAC buffer enabled with the load inside its limits.

**References.** DS13560 §5.3.19, Table 66 (DAC characteristics: RL, CL, output range, RO with buffer off); AoE3 chapter 13.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-19"]`, or for one run with `--set ANA-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-19.unbuffered_error` | 0.05 | the share of its level that a DAC may lose into the load with its output buffer off, before the buffer is needed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-19` reports on it.

### `ana-19_dac_load`

<div class="berc-sheet" markdown>
![The test schematic ana-19_dac_load](../../assets/schematics/ana-19_dac_load.svg#only-light){ width="2827" }
![The test schematic ana-19_dac_load](../../assets/schematics/ana-19_dac_load-dark.svg#only-dark){ width="2827" }
</div>

```text
  warning    ANA-19 #nw2    the DAC output U1.14 (PA4) on /LEVEL_A drives 2 kΩ through R1, below the 5 kΩ it drives at least
                            part U1, pin U1.14
                            related: net /LEVEL_A, part R1
                            U1.14 use = DAC output (derived alternate function `PA4/DAC_OUT1` chosen)
                            U1 least DAC load = 5 kΩ (datasheet DocID022265 table 55 p. 80, buffer on, to ground)
                            fix: an op-amp follower after the DAC, or a load of a higher resistance
                            input in1:24b4693c721ac296
  warning    ANA-19 #h4g    the DAC output U2.14 (PA4) on /LEVEL_B drives 100 nF of C1, above the 50 pF its output is stable with
                            part U2, pin U2.14
                            related: net /LEVEL_B, part C1, part R2
                            U2.14 use = DAC output (derived alternate function `PA4/DAC_OUT1` chosen)
                            U2 most DAC load capacitance = 50 pF (datasheet DocID022265 table 55 p. 80, buffer on)
                            fix: an op-amp follower after the DAC, or a load of a higher resistance
                            input in1:1315ae96360a185c
  warning    ANA-19 #wyx    the DAC output U5.14 (PA4) on /DAC_BIAS drives 1 kΩ through R4, below the 5 kΩ it drives at least (estimate)
                            part U5, pin U5.14
                            related: net /DAC_BIAS, part R4
                            U5.14 use = DAC output (assumed the DAC drives a net named for one)
                            U5 least DAC load = 5 kΩ (datasheet DocID022265 table 55 p. 80, buffer on, to ground)
                            fix: an op-amp follower after the DAC, or a load of a higher resistance
                            input in1:7e8393db2e794d21
```

<!-- berc:generated-end -->
