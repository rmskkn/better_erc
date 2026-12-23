# `PAS-27` Resistor array whose elements sit at very different potentials or mix power and precision

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-23, NET-24 |

**Data it needs:** graph, part classes, values, rail voltages, signal following, passive roles.

<!-- berc:facts-end -->

**Looks at.** The nets on each element of the array, their voltages, the power in each element and the roles of the elements.

**What it catches.** A resistor array or network whose elements connect to nets at voltages that differ by more than the array's element-to-element rating, or that mixes elements dissipating real power with elements in a precision role.

**Why it matters.** Elements of an array share one substrate with sub-millimetre spacing: the insulation between them is rated (Vishay ACAS: 100 V), and the thermal coupling is deliberately strong. A 48 V pull-up next to a 3.3 V signal can exceed the rating; a hot element shifts its precision neighbour. The same coupling is what makes matched networks track well in a ratio.

**Example.** A four-element array used for two 3.3 V pull-ups and a 60 V divider's top resistor.

**How to check.** For parts classed as arrays, take the nets of each element's two pins, report a voltage difference between adjacent elements above the array's isolation rating (default 50 V as an estimate), and elements in roles with dissipation above a fraction of the rating next to precision roles.

better_erc (`erc_checks/src/pas/pas_27.rs`) takes parts with two or more separate resistors, in the order of their lowest pin numbers. It reports the highest known voltage between two neighbouring elements, at the ends that lie side by side, when it is above the rating of the order code, or above 50 V (`element_voltage`, an estimate) without one. It also reports an element between two nets of known voltage that takes more than 25 % of its rated power (`power_share`) while another element is part of a feedback, reference or ADC input divider or a gain network. The ends on the same side of the package are compared, or for an array with the pins of each element in a row (1 and 2, 3 and 4) the last pin of the one and the first of the next: elements that all go from 60 V to ground are at the same potential along their whole length. Nets of unknown voltage are left out, so a signal that swings to a high voltage is not seen.

The defaults of `element_voltage` and `power_share` are chosen values: no source states them.

**Fix.** Separate resistors for the high-voltage or power element; keep arrays for like signals and for matched ratios.

**References.** V-ACAS; V-ARRAYAN.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-27"]`, or for one run with `--set PAS-27.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-27.element_voltage` | 50 V | the highest voltage between two elements of an array for which no source states one |
| `PAS-27.power_share` | 25 % | the share of its rated power from which an element heats its neighbours |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-27` reports on it.

### `pas-27_array_neighbours`

<div class="berc-sheet" markdown>
![The test schematic pas-27_array_neighbours](../../assets/schematics/pas-27_array_neighbours.svg#only-light){ width="2832" }
![The test schematic pas-27_array_neighbours](../../assets/schematics/pas-27_array_neighbours-dark.svg#only-dark){ width="2832" }
</div>

```text
  warning    PAS-27 #sdp    in the resistor array RN1, two neighbouring elements have 56.7 V between +3V3 and +60V, above the taken as 50 V that the insulation between them takes (estimate)
                            part RN1
                            related: net +3V3, net +60V
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +60V voltage = 60 V (derived voltage from the net name)
                            voltage between elements = at most 50 V (assumed PAS-27.element_voltage)
                            fix: a resistor of its own for the element at the high voltage or with the power
                            input in1:44f2eecc410999b1
  warning    PAS-27 #mee    in the resistor array RN2, the element at RN2.3 (R3.1) and RN2.6 (R3.2) turns 25 mW of its 63 mW into heat beside the feedback divider at RN2.1 (R1.1) and RN2.8 (R1.2), whose value moves with the temperature (estimate)
                            part RN2
                            related: pin RN2.1, pin RN2.3, pin RN2.6, pin RN2.8
                            rated power of an element = 63 mW (sch pas-27_array_neighbours.kicad_sch)
                            use of RN2.1 (R1.1) and RN2.8 (R1.2) = feedback divider (assumed passive role: feedback divider)
                            fix: a resistor of its own for the element at the high voltage or with the power
                            input in1:4fd51edee2e81340
  warning    PAS-27 #3hw    in the resistor array RN6, two neighbouring elements have 60 V between +60V and GND, above the taken as 50 V that the insulation between them takes (estimate)
                            part RN6
                            related: net +60V, net GND
                            +60V voltage = 60 V (derived voltage from the net name)
                            GND voltage = 0 V (derived a ground is 0 V)
                            voltage between elements = at most 50 V (assumed PAS-27.element_voltage)
                            fix: a resistor of its own for the element at the high voltage or with the power
                            input in1:3d865fad2f4eb790
  warning    PAS-27 #s38    in the resistor array RN8, two neighbouring elements have 60 V between GND and +60V_B, above the taken as 50 V that the insulation between them takes (estimate)
                            part RN8
                            related: net +60V_B, net GND
                            GND voltage = 0 V (derived a ground is 0 V)
                            +60V_B voltage = 60 V (derived voltage from the net name)
                            voltage between elements = at most 50 V (assumed PAS-27.element_voltage)
                            fix: a resistor of its own for the element at the high voltage or with the power
                            input in1:3d865fad2f4eb790
```

<!-- berc:generated-end -->
