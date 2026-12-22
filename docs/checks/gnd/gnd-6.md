# `GND-6` Isolation rating vs the voltage the barrier must hold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2, NET-7 |

**Missing:** working, repetitive and surge ratings, creepage, capacitors with no Y class.

**Data it needs:** graph, part classes, values, rails, signal following, project file: intent.isolation_voltage.

<!-- berc:facts-end -->

**Looks at.** The voltage that the barrier must hold, `isolation_voltage` under `[intent]` in the project file, and the isolation ratings of the parts between two isolated grounds: `isolation_rms` or `isolation_dc` from the part database, or the voltage that a capacitor states.

**What it catches.** Isolators, isolated converters, transformers and capacitors across the barrier that are rated for less than the project needs.

**Why it matters.** Isolation ratings come in several kinds (VIOWM working, VIORM repetitive peak, VIOTM transient, VISO one-minute withstand, VIOSM surge) and the weakest part decides. A 1 kV-rated isolated DC/DC next to a 5 kV digital isolator makes a 1 kV barrier; a plain X7R capacitor across it may meet no isolation spec at all.

**Example.** On an isolated CAN adapter the barrier is the isolated DC/DC converter, the isolated signal path and the Y capacitor; the weakest of their ratings is the board's. The capacitor has to be a Y-rated part: a generic 1 nF 2 kV ceramic of the same size is not safety rated, and when it fails short it bridges the barrier.

**How to check.** Set `isolation_voltage` in volts RMS; without it the check does not run. Each part across the barrier is compared by its one-minute withstand voltage. An RMS rating (VISO) is compared directly, and a DC rating with the peak, √2 times the required voltage. A capacitor between the two grounds with no Y class and no entry in the part database is compared by the voltage in its value or its `Voltage` field, as a DC rating. Barrier parts without a known rating are listed in a note. Check the working voltage (VIOWM), the surge voltage (VIOSM) and the creepage distance by hand.

**Fix.** Parts with matching ratings (and creepage on the layout, `SLLA284` §4.3); Y1 or Y2 class capacitors as the application's standard asks.

**References.** SLLA353 (VIOWM, VIORM, VIOTM, VISO, VIOSM definitions); SLLA284 §3.1 (parameters of interest), §4.3; IEC 60384-14.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only GND-6` reports on it.

### `gnd-6_barrier_ratings`

<div class="berc-sheet" markdown>
![The test schematic gnd-6_barrier_ratings](../../assets/schematics/gnd-6_barrier_ratings.svg#only-light){ width="2001" }
![The test schematic gnd-6_barrier_ratings](../../assets/schematics/gnd-6_barrier_ratings-dark.svg#only-dark){ width="2001" }
</div>

```text
  suggestion GND-6 #awd     capacitor C1 holds 2 kV DC between GND and GND_ISO, and the barrier must hold 4 kV RMS, a peak of 5.66 kV
                            part C1
                            related: net GND, net GND_ISO
                            C1 rating = 2 kV DC (derived the voltage the capacitor states)
                            isolation voltage = 4 kV RMS (project gnd-6_barrier_ratings.berc.toml intent.isolation_voltage)
                            fix: a part rated for the voltage of the barrier; for a capacitor a Y1 or Y2 class one, as the standard of the application asks
                            input in1:4bd100e66ecdac00
  suggestion GND-6 #e7v     isolator U1 holds 3.75 kV RMS between GND and GND_ISO, and the barrier must hold 4 kV RMS
                            part U1
                            related: net GND, net GND_ISO
                            U1 rating = 3.75 kV RMS (datasheet SLLSFW0C section 5.6 p. 6, UL 1577, 60 s)
                            isolation voltage = 4 kV RMS (project gnd-6_barrier_ratings.berc.toml intent.isolation_voltage)
                            fix: a part rated for the voltage of the barrier; for a capacitor a Y1 or Y2 class one, as the standard of the application asks
                            input in1:d8407bae3835b101
```

<!-- berc:generated-end -->
