# `RATE-16` Ceramic capacitor DC-bias derating ignored

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, RPT-1 |

**Missing:** parts without a bias curve; anything but converter inputs.

**Data it needs:** graph, part classes, values, rail voltages, signal following, part data, passive technology.

<!-- berc:facts-end -->

**Looks at.** The effective input capacitance that the [part data](../../part-database.md) of a converter asks for (`input_cap_effective`), the ceramic capacitors on that rail, its voltage, and the DC bias curve of each order code (`[part.bias]`).

**What it catches.** A class 2 ceramic capacitor (X5R, X7R, Y5V) whose effective capacitance at the working voltage is below what the circuit needs, because its nominal value was taken at face value.

**Why it matters.** Class 2 dielectrics lose capacitance with DC bias, the more so the smaller the package and the closer the working voltage is to the rating: drops to −80 % are possible. A regulator output that needs 10 µF for stability gets 2-3 µF and oscillates; a decoupling bank sized by nominal values is a fraction of what was planned. The datasheet front page does not show it; the vendor's bias curve does.

**Example.** A 10 µF 6.3 V X5R 0402 on a 5 V rail as an LDO's output capacitor: at 5 V such parts typically keep a small fraction of their nominal value, so the LDO sees far less than the minimum capacitance in its datasheet. A 10 µF 10 V or 16 V part in 0603 or 0805 keeps much more.

**How to check.** For each rail that feeds a converter with such a figure, the check adds up what the capacitors from the rail to ground keep at the rail's voltage. A capacitor whose order code has no curve counts with its nominal value, so the bias alone never makes the sum look too low. It reports a sum below the figure if the nominal values reach it.

The output capacitors are `RAIL-21`'s, and class 3 ceramics `PAS-11`'s. A minimum that a datasheet gives as a nominal value is not compared, because the maker may have allowed for the bias already. Without a curve for any capacitor of the rail nothing is reported.

**Fix.** A higher voltage rating or a larger package for the same value, more capacitors, or a C0G or film part where the value matters.

**References.** Wikipedia, Ceramic capacitor "Voltage dependence of capacitance"; MT-101 (Analog Devices, *Decoupling Techniques*) on ceramic capacitor choice ([analog.com/.../MT-101.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-101.pdf)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-16` reports on it.

### `rate-16_dc_bias`

<div class="berc-sheet" markdown>
![The test schematic rate-16_dc_bias](../../assets/schematics/rate-16_dc_bias.svg#only-light){ width="1134" }
![The test schematic rate-16_dc_bias](../../assets/schematics/rate-16_dc_bias-dark.svg#only-dark){ width="1134" }
</div>

```text
  warning    RATE-16 #ypa   U1 needs 4.7 µF of effective capacitance at its input +12V_A, where C1 have at most 4 µF at 12.0 V and 10 µF without bias: C1 keeps 4 µF of 10 µF
                            net +12V_A, part U1
                            related: part C1
                            C1 at 12.0 V = 4 µF (24HA08 DC bias characteristic p. 2, typical, read from the graph) (partdb builtin:taiyo-yuden/mk.toml GMK316BJ106ML bias)
                            U1 least effective input capacitance = 4.7 µF (SLVSF01B table 6.3 p. 5) (partdb builtin:ti/tps55288.toml TPS55288)
                            +12V_A voltage = 12.0 V (derived voltage from the net name)
                            fix: capacitors of a higher rated voltage or a larger case by their bias curve, or more of them
                            input in1:a5860e2ee398a43f
```

<!-- berc:generated-end -->
