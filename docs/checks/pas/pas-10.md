# `PAS-10` Dielectric absorption where a capacitor must forget its past voltage

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24 |

**Missing:** sample-and-hold chips, charge measurement.

**Data it needs:** graph, part classes, values, rails, signal following, passive roles, passive technology.

<!-- berc:facts-end -->

**Looks at.** The capacitor's role (hold capacitor of a sampled voltage, peak detector, integrator with a switch across it) and what each of its order codes is made of.

**What it catches.** Class 2 ceramics and electrolytics as the hold capacitor of a sample-and-hold, the capacitor of an integrator that is reset by a switch, a peak detector's storage capacitor, or a capacitor whose charge is measured.

**Why it matters.** A dielectric that has been charged keeps part of that charge in its slow polarisation: after a short discharge the voltage creeps back by a fraction of the old value. ADI's table: polypropylene and polystyrene 0.001 to 0.02 %, NP0 ceramic under 0.1 %, high-K ceramic 0.2 % and more, tantalum 1 to 5 %, some electrolytics 10 % or more. A sample-and-hold then remembers the previous sample, an integrator restarts from an offset.

**Example.** A 100 nF X7R as the integrating capacitor of a charge amplifier reset every millisecond: each reading carries a few tenths of a percent of the last one, half an LSB at 8 bits.

**How to check.** The check reads three circuits around an op-amp: a capacitor at the non-inverting input that is charged through a switch (`Hold`) or a diode (`PeakDetector`), and a capacitor from the output to the inverting input with a transistor or an analog switch across it, directly or through a resistor. It reports class 2 and 3 ceramics, tantalum and aluminium capacitors and polyester film. Film capacitors of another or an unknown kind are not reported.

The outside capacitor of a sample-and-hold chip and the measurement of a charge are not recognized.

**Fix.** Polypropylene, polystyrene or PTFE film; C0G for small values.

**References.** ADI-BLD; VIS-FILM (PET 0.2 %, PP 0.05 %, PP for sample and hold).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-10` reports on it.

### `pas-10_hold_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-10_hold_capacitors](../../assets/schematics/pas-10_hold_capacitors.svg#only-light){ width="1534" }
![The test schematic pas-10_hold_capacitors](../../assets/schematics/pas-10_hold_capacitors-dark.svg#only-dark){ width="1534" }
</div>

```text
  warning    PAS-10 #97p    C1 (X7R ceramic) holds the peak for U1.3 (+): such a dielectric gives back part of its last charge after it was discharged
                            part C1
                            related: pin U1.3
                            C1 = X7R ceramic (sch pas-10_hold_capacitors.kicad_sch)
                            fix: a polypropylene film capacitor, or C0G (NP0) for a small value
                            input in1:44acd35772d06a0c
  warning    PAS-10 #qc7    C3 (X7R ceramic) holds the sample for U3.3 (+): such a dielectric gives back part of its last charge after it was discharged
                            part C3
                            related: pin U3.3
                            C3 = X7R ceramic (sch pas-10_hold_capacitors.kicad_sch)
                            fix: a polypropylene film capacitor, or C0G (NP0) for a small value
                            input in1:670c3d47d62617e2
  warning    PAS-10 #2kz    C4 (X7R ceramic) is the capacitor of the integrator that a switch resets, at U4.4 (-): such a dielectric gives back part of its last charge after it was discharged
                            part C4
                            related: pin U4.4
                            C4 = X7R ceramic (sch pas-10_hold_capacitors.kicad_sch)
                            fix: a polypropylene film capacitor, or C0G (NP0) for a small value
                            input in1:bc58d67b4232c4da
```

<!-- berc:generated-end -->
