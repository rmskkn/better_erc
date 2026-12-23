# `ANA-9` Op-amp driving a capacitive load without an isolation resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The output pins of amplifiers whose part data states a stable load capacitance (`cap_load_max`), the capacitors from the output net to a rail or ground, and the cable at a connector on that net when the project file gives its length (`cable_length` under `[connectors.REF]`). Parts of 0 Ω, ferrites and windings count as a direct connection.

**What it catches.** An amplifier output connected straight to more capacitance than the datasheet calls stable, as capacitors, as a long cable or both, with no resistor between.

**Why it matters.** The op-amp's open-loop output resistance and the load capacitance add a pole inside the feedback loop; the phase margin drops and the stage rings or oscillates. Followers are the worst because their loop gain is highest. An ADC input is a switched capacitor that kicks the output at every sample; the amplifier then has to recover before the sample ends. The fix is a resistor of a few tens of ohms that isolates the capacitance from the loop, sized from the op-amp's output impedance.

**Example.** A follower with a 1 µF reservoir capacitor directly on its output feeding an ADC: the step response rings, and at certain loads it oscillates at hundreds of kHz; with 47 Ω in series the same circuit is stable. TI's note works the case of a 10 µF load on an OPA392.

**How to check.** Add up the capacitors and the cable capacitance on the output and compare the sum with the datasheet's capacitive load drive. Any resistor above 0 Ω in series ends the net. A polarized capacitor is left out, because its series resistance isolates it. An output that a regulator also drives is left out. ADC inputs and MOSFET gates on the output are not counted: check those by hand. An amplifier without the figure in the part data is not checked.

The default of `cable_capacitance` is a chosen value, not a datasheet figure.

**Fix.** An isolation resistor (RISO, 10-100 Ω) between the output and the capacitance, with the feedback taken before it (or a second feedback path after it for DC accuracy); a part made for capacitive loads.

**References.** SBOA418 §3 (calculating the optimal isolation resistance), §4 (RO, RISO and capacitive load drive); SLOA020 §5 (capacitively loaded op amp, Figure 13); TLV9004 Figures 7-24, 7-25 (overshoot vs capacitive load).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-9"]`, or for one run with `--set ANA-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-9.cable_capacitance` | 0.0000000001 F/m | the capacitance of a metre of cable, for a connector whose cable length the project file states |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-9` reports on it.

### `ana-9_capacitive_loads`

<div class="berc-sheet" markdown>
![The test schematic ana-9_capacitive_loads](../../assets/schematics/ana-9_capacitive_loads.svg#only-light){ width="2544" }
![The test schematic ana-9_capacitive_loads](../../assets/schematics/ana-9_capacitive_loads-dark.svg#only-dark){ width="2544" }
</div>

```text
  warning    ANA-9 #604     U1.1 drives C1 with no resistor between, 1 nF in all: the part is stable with up to 500 pF, so the output may ring or oscillate
                            part U1, pin U1.1
                            related: part C1
                            U1 stable load = 500 pF (datasheet SBOS833R section 3 p. 1, capacitive-load drive)
                            C1 = 1 nF (sch ana-9_capacitive_loads.kicad_sch)
                            fix: a resistor of 10 Ω to 100 Ω between the output and the capacitance, with the feedback taken before it, or an amplifier made for capacitive loads
                            input in1:e18b4ad4438e9568
  warning    ANA-9 #s15     U2.1 drives C2 with no resistor between, 10 nF in all: the part is stable with up to 500 pF, so the output may ring or oscillate
                            part U2, pin U2.1
                            related: part C2
                            U2 stable load = 500 pF (datasheet SBOS833R section 3 p. 1, capacitive-load drive)
                            C2 = 10 nF (sch ana-9_capacitive_loads.kicad_sch)
                            fix: a resistor of 10 Ω to 100 Ω between the output and the capacitance, with the feedback taken before it, or an amplifier made for capacitive loads
                            input in1:f269cd1c78c51db6
  warning    ANA-9 #qs6     U3.1 drives the cable at J1 with no resistor between, 1 nF in all: the part is stable with up to 500 pF, so the output may ring or oscillate (estimate)
                            part U3, pin U3.1
                            related: part J1
                            U3 stable load = 500 pF (datasheet SBOS833R section 3 p. 1, capacitive-load drive)
                            cable at J1 = 10 m, 1 nF (assumed the param `cable_capacitance`)
                            fix: a resistor of 10 Ω to 100 Ω between the output and the capacitance, with the feedback taken before it, or an amplifier made for capacitive loads
                            input in1:e18b4ad4438e9568
```

<!-- berc:generated-end -->
