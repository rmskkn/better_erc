# `BAT-7` Fuel gauge sense resistor not in the leg the gauge expects

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7 |

**Missing:** gauges without data; a battery end that is ambiguous.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Fuel gauges whose datasheet names the leg of the sense resistor (`fuel_gauge` in the part database), the resistor between their two sense inputs, and the end of it that the battery is on.

**What it catches.** A coulomb-counting fuel gauge whose sense resistor sits in the battery's negative return when the gauge measures in the positive lead, or the other way round, or whose sense inputs are swapped.

**Why it matters.** The gauge's sense inputs have a common-mode range tied to one leg: a high-side gauge expects SRP and SRN near the cell voltage, a low-side gauge near its own ground. On the wrong leg the inputs sit outside the conditions the gauge is specified and calibrated for, the reported current cannot be trusted, and every state-of-charge figure derived from it drifts. Swapped inputs invert charge and discharge.

**Example.** A bq27441-G1 (high side: a 10 mΩ, 1 % resistor between the pack positive and VSYS, SRP on the pack side) laid out from a low-side gauge's reference with the resistor in the ground return: SRP and SRN sit near 0 V instead of at the pack voltage, and the gauge's current and state of charge are not to be trusted.

**How to check.** Find the resistor below 1 Ω (`max_shunt`) between the two sense inputs, also behind filter resistors of up to 1 kΩ (`max_filter`). With one end on a ground it is in the return; with an end that supplies a part it is in the positive lead. Compare that with the leg in the datasheet. In the right leg, the battery must be at the end of the input that the datasheet puts there (SRP on many gauges). A battery part shows that end, or a connector of up to four pins if there is no battery part. Where the leg or the battery's end cannot be told, nothing is reported.

The defaults of `max_shunt` and `max_filter` are chosen values, not datasheet figures.

**Fix.** Move the sense resistor to the leg the gauge expects and Kelvin-connect SRP/SRN as the datasheet shows.

**References.** bq27441-G1 §7 (pin functions: SRN, SRP, high-side current path), §10.2.2.3 (sense resistor selection); bq34z100-G1 §5 (SRP nearest BAT–, SRN nearest PACK–).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BAT-7"]`, or for one run with `--set BAT-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BAT-7.max_shunt` | 1 ohm | a resistor below this between the two sense inputs is the sense resistor |
| `BAT-7.max_filter` | 1000 ohm | the largest filter resistor between the sense resistor and a sense input |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-7` reports on it.

### `bat-7_gauge_sense_leg`

<div class="berc-sheet" markdown>
![The test schematic bat-7_gauge_sense_leg](../../assets/schematics/bat-7_gauge_sense_leg.svg#only-light){ width="1838" }
![The test schematic bat-7_gauge_sense_leg](../../assets/schematics/bat-7_gauge_sense_leg-dark.svg#only-dark){ width="1838" }
</div>

```text
  suggestion BAT-7 #t87     the sense resistor R1 of U1 is in the return of the battery, between /BATN1 and GND, and the gauge measures in the positive lead of the battery
                            part R1, part U1
                            related: net /BATN1, net GND, pin U1.3, pin U1.4
                            U1 sense resistor = in the positive lead of the battery, SRP at the battery (datasheet SLUSBH1C section 7 p. 4)
                            fix: move the resistor to the positive lead of the battery, with SRP at the end of the battery and SRN at the other
  suggestion BAT-7 #636     U2 has its sense inputs swapped: the battery is at the SRN end of R2, on /BAT2, and SRP is on the side of /SYS2
                            part R2, part U2
                            related: net /BAT2, net /SYS2, pin U2.3, pin U2.4
                            U2 sense resistor = in the positive lead of the battery, SRP at the battery (datasheet SLUSBH1C section 7 p. 4)
                            fix: exchange the two lines: SRP to the end of R2 at the battery, SRN to the other
  suggestion BAT-7 #qeg     the sense resistor R3 of U3 is in the positive lead of the battery, between /BAT3 and /SYS3, and the gauge measures in the return of the battery
                            part R3, part U3
                            related: net /BAT3, net /SYS3, pin U3.3, pin U3.4
                            U3 sense resistor = in the return of the battery, SRP at the battery (datasheet SLUSBZ5B section 5 p. 3, low side section 7.1 p. 10)
                            fix: move the resistor to the return of the battery, with SRP at the end of the battery and SRN at the other
```

<!-- berc:generated-end -->
