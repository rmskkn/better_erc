# `ANA-19` DAC output into a load it cannot drive

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-12, IMP-9 |

<!-- berc:facts-end -->

**Looks at.** DAC pins, load on the net, DAC drive limits (part data).

**What it catches.** An MCU or standalone DAC output connected to a resistive load below its minimum, a capacitance above its maximum, or a pin with its own current (an LDO feedback pin, a reference input), with no buffer.

**Why it matters.** On-chip DAC buffers are weak: the output sags under resistive load, rings or oscillates with capacitance, and stops a few hundred mV from the rails. With the buffer off the output is a resistor ladder of around 10 kΩ, and any load divides it.

**Example.** STM32G0B1: with the DAC buffer on, the load must be at least 5 kΩ to ground and at most 50 pF, and the output stays 0.2 V away from the rails; with it off, the output impedance is 9.6-13.8 kΩ. When the DAC sets an adjustable LDO's output through its feedback network, that network and the LDO's feedback pin are the DAC's load and must be checked against these numbers, or buffered.

**How to check.** DAC-capable pins in use (`NET-12`), the resistance and capacitance to ground on their nets, against the DAC's drive limits from the part data (`IMP-9`).

**Fix.** An op-amp follower after the DAC, a higher-impedance load, or the DAC buffer enabled with the load inside its limits.

**References.** DS13560 §5.3.19, Table 66 (DAC characteristics: RL, CL, output range, RO with buffer off); AoE3 chapter 13.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
