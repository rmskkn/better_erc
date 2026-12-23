# `ANA-5` Reference or bias input fed from a divider

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, RPT-6 |

**Data it needs:** graph, part classes, values, rails, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The reference pins of the parts whose data gives the resistance from the pin to the inputs or a limit for its source, and the divider on their net.

**What it catches.** The reference pin of a current-sense or instrumentation amplifier fed from a plain resistor divider, without a buffer, where the divider's resistance is above the datasheet's limit or not negligible against the pin's own resistance.

**Why it matters.** In a difference amplifier or current-sense amplifier the REF pin is the bottom of an internal resistor network, so current flows in or out of it, and that current depends on the input common-mode voltage. A divider's Thevenin resistance turns it into a reference shift, which appears 1:1 at the output as an offset; the resistance in series with REF also unbalances the internal network and degrades common-mode rejection. A capacitor on the divider removes noise, not this DC error.

**Example.** An INA181A2 takes its REF from a 1 kΩ / 1 kΩ divider off 3.3 V with 4.7 µF: 500 Ω source resistance. The datasheet gives more than 500 kΩ from each input to REF; with the inputs on a USB VBUS of 5 to 20 V, the current into REF is roughly 7 to 37 µA, a shift of a few mV to about 18 mV. With a 5 mΩ shunt (0.25 V/A) this reads as 15 to 70 mA of current that is not there and moves with the PD voltage. The INA181 datasheet asks for a buffered reference for exactly this reason.

**How to check.** Pins of the reference class (by name and part data) whose net is the midpoint of two resistors between a rail and ground, with no op-amp output on it; compute the Thevenin resistance (`RPT-6`) and compare it with the part data:

- With a limit for the source (`ref_source_ohms`), the divider must not be above it.
- With the resistance from the pin to each input (`ref_ohms`), the divider's resistance divided by it is the shift of the reference for each volt of common mode, from one input. It must not be above 0.5 mV/V (`shift_max`).

A part without either figure is not judged. A regulator, an op-amp or another output on the net exempts it.

The default of `shift_max` is a chosen value, not a datasheet figure.

**Fix.** Buffer the divider with an op-amp follower, use a reference IC, or drive REF from a low-impedance source (the ADC's own reference buffer, where it is offered); at least lower the divider values and recompute.

**References.** INA181 §7.4.2 ("buffer the reference voltage connected to the REF pin"), §7.4.5 (500 kΩ input network to OUT and REF); Kitchin, "Correctly providing in-amp reference voltage" and "Supplying reference voltages for in-amps, op amps, and ADCs" (Figures 8, 9); MT-068.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-5"]`, or for one run with `--set ANA-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-5.shift_max` | 0.0005 V/V | the highest reference shift per volt of common mode, where the datasheet gives no source limit |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-5` reports on it.

### `ana-5_reference_divider`

<div class="berc-sheet" markdown>
![The test schematic ana-5_reference_divider](../../assets/schematics/ana-5_reference_divider.svg#only-light){ width="2186" }
![The test schematic ana-5_reference_divider](../../assets/schematics/ana-5_reference_divider-dark.svg#only-dark){ width="2186" }
</div>

```text
  warning    ANA-5 #7px     U2.6 (REF) takes its reference from the divider of R4 and R5 with 500 Ω, above the 5 Ω that the datasheet allows
                            net /MID_LIMIT, part U2
                            related: part R4, part R5, pin U2.6
                            U2 highest reference source resistance = 5 Ω (partdb builtin:ti/ina826.toml INA826)
                            fix: an op-amp follower after the divider, or a reference IC
                            input in1:a11446bd2baefd0f
  warning    ANA-5 #4n8     U1.1 (REF) takes its reference from the divider of R1 and R2 with 5 kΩ, which moves it by 5 mV or more for each volt of common mode
                            net /MID_SHIFT, part U1
                            related: part R1, part R2, pin U1.1
                            U1 resistance from reference to input = 1 MΩ (partdb builtin:ti/ina199.toml INA199)
                            fix: an op-amp follower after the divider, or a reference IC
                            input in1:d5e31f8e44fb72fb
```

ANA-5 also fires on the test schematics of other checks: `leak-1_rail_dividers`.

<!-- berc:generated-end -->
