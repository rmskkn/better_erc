# `PAS-15` Polarized capacitor where the voltage across it can reverse or is AC

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-10, NET-24, CFG-2 |

**Missing:** coupling capacitors between signals of unstated bias.

**Data it needs:** graph, part classes, rails, rail voltages, power states, signal following. **Folds in:** [`DEC-12`](../dec/dec-12.md).

<!-- berc:facts-end -->

**Looks at.** Polarized capacitors: the range of voltage of the nets at both terminals, whether the supply of the `+` side can be off while that of the `-` side is on, and the lines of buses that go below ground.

**What it catches.** An electrolytic, tantalum or polymer capacitor whose two nets can swap order: a coupling capacitor between two signals biased at similar or changing levels, a capacitor between two rails that sequence in either order, a capacitor on an AC or bipolar signal. A fixed DC reversal is `DEC-12`'s.

**Why it matters.** Polarized capacitors tolerate at most a volt or so (tantalum: a small percentage of rating) in reverse; beyond it they leak, heat and, for MnO2 tantalum, can fail short. An audio coupling capacitor between a 0 V-biased input and a source that is sometimes 0 V and sometimes biased sees both directions.

**Example.** A 10 µF tantalum coupling an op-amp output biased at 2.5 V to a connector that another device biases at 5 V: reversed whenever the cable is plugged in.

**How to check.** For polarized capacitors, take both nets' voltage ranges (rails, project data, bias found by `NET-10`) and report when the anode can be below the cathode by more than the series' reverse limit.

better_erc (`erc_checks/src/pas/pas_15.rs`) reports a polarized capacitor whose `+` side can be more than 1 V (`max_reverse`) below its `-` side: over the ranges of voltage of the two nets, which `[nets]` in the project file states for a signal; between two rails when the one at the `+` side feeds a part and can be off alone, switched off or unplugged; or from a line of a CAN, RS-485 or RS-232 transceiver to ground. A diode across the capacitor that limits the reverse voltage is right. Two fixed voltages in the wrong order are reported by `DEC-12`. The bias of a signal that the project file does not state is not worked out, so a coupling capacitor between two such signals is not judged.

**Fix.** A non-polarized capacitor (film, ceramic, a bipolar electrolytic), or a bias that keeps the polarity.

**References.** AVX, *Technical Summary and Application Guidelines*, tantalum capacitors, section 1.2.5: reverse voltage of 10 % of the rated voltage and 1 V at most, for short excursions (p. 3, [PDF](https://www.kyocera-avx.com/docs/techinfo/Tantalum-NiobiumCapacitors/TechSumAppGuide.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-15"]`, or for one run with `--set PAS-15.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-15.max_reverse` | 1 V | the reverse voltage a polarized capacitor is let off with; tantalum types allow 10 % of the rated voltage and 1 V at most, for short moments |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-15` reports on it.

### `pas-15_capacitors_that_reverse`

<div class="berc-sheet" markdown>
![The test schematic pas-15_capacitors_that_reverse](../../assets/schematics/pas-15_capacitors_that_reverse.svg#only-light){ width="2308" }
![The test schematic pas-15_capacitors_that_reverse](../../assets/schematics/pas-15_capacitors_that_reverse-dark.svg#only-dark){ width="2308" }
</div>

```text
  warning    PAS-15 #q2m    C1 is polarized and its voltage can turn round: + on /SIGNAL (-5 V to 5 V), - on GND (0 V), up to 5 V in reverse
                            part C1
                            related: net /SIGNAL, net GND
                            + side = -5 V to 5 V (project pas-15_capacitors_that_reverse.berc.toml nets."/SIGNAL".voltage)
                            - side = 0 V (derived a ground is 0 V)
                            fix: a ceramic, film or bipolar electrolytic capacitor, or two polarized ones back to back
                            input in1:7903bfe16f66912f
  warning    PAS-15 #8dx    C2 is polarized and takes 3.3 V in reverse while +3V3_A (+) is off and +3V3 (-) is on: +3V3_A is off when U1.3 (PA0) switches off U3.3 (EN)
                            part C2
                            related: net +3V3, net +3V3_A, part U1, part U3, pin U1.3, pin U3.3
                            - side = 3.3 V (derived voltage from the net name)
                            +3V3_A off = +3V3_A, +3V3_B off (derived power state `+3V3_A, +3V3_B off`)
                            fix: a ceramic, film or bipolar electrolytic capacitor, or two polarized ones back to back
                            input in1:a6c6a523f95bb1a2
  warning    PAS-15 #vnq    C3 is polarized and stands from /CANH, a line of CAN, to ground: the line goes below ground, which reverses it
                            part C3
                            related: net /CANH, net GND, pin U4.7
                            fix: a ceramic, film or bipolar electrolytic capacitor, or two polarized ones back to back
                            input in1:e51ee069b1ccafd3
```

<!-- berc:generated-end -->
