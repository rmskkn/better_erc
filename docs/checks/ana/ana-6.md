# `ANA-6` Op-amp input common-mode range vs the signal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, NET-10, CFG-2, RPT-10 |

**Missing:** inputs driven by ICs, transistors or connectors without a stated range.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Op-amp common-mode range (part data), rail voltages, the voltage ranges in the project file, the resistors between those nets and the inputs.

**What it catches.** An op-amp whose inputs sit at a voltage outside its input common-mode range: typically a signal at or near the positive rail on a part whose input stage stops 1.5-2 V below it, or a signal at ground on a part that does not include the negative rail.

**Why it matters.** Outside the common-mode range the input stage runs out of headroom: the gain collapses, the offset grows by orders of magnitude, and some parts invert their output (`ANA-8`). The circuit looks right on paper because the op-amp symbol has no range on it.

**Example.** An LM358 on 3.3 V as a high-side current-sense difference amplifier with the inputs at 3.3 V: the LM358 is specified for a common-mode voltage from V− to V+ − 2 V, so 1.3 V is the top of its range and the amplifier reads garbage. A TLV9004 follower has a rail-to-rail input (V− − 0.1 V to V+ + 0.1 V), so a 0-5 V input is in range on a 5 V supply.

**How to check.** For each op-amp input, the lowest and highest level that rails, dividers and nets with a `voltage` range in the project file (`CFG-2`) set there, against the common-mode range in the part data (`in_footroom`, `in_headroom`). An input that another IC, a transistor or a connector without a stated range drives has no known level and needs a look by hand. An input tied straight to a net far beyond the supply is reported by `ANA-8` instead.

The defaults of `clamp_margin` and `clamp_resistor` are chosen values, not datasheet figures.

**Fix.** A rail-to-rail input part, an input divider that brings the signal into range, a higher supply for the op-amp, or a current-sense amplifier made for the common-mode range.

**References.** MT-035 "Op amp input stages" (single-supply and rail-to-rail inputs); LM358 §5.3 (recommended VCM V− to V+ − 2 V); TLV9004 §7.10 (VCM), §8.3.2 (rail-to-rail input); AoE3 chapter 4.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-6"]`, or for one run with `--set ANA-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-6.clamp_margin` | 0.5 V | how far beyond the supply an input may be before its clamp diodes conduct: with no resistor in front of it, such an input is ANA-8's |
| `ANA-6.clamp_resistor` | 1 ohm | the resistance below which nothing limits the current into those diodes |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-6` reports on it.

### `ana-6_common_mode_range`

<div class="berc-sheet" markdown>
![The test schematic ana-6_common_mode_range](../../assets/schematics/ana-6_common_mode_range.svg#only-light){ width="2892" }
![The test schematic ana-6_common_mode_range](../../assets/schematics/ana-6_common_mode_range-dark.svg#only-dark){ width="2892" }
</div>

```text
  error      ANA-6 #7hb     U1.3 (1IN+) is at 3.3 V from +3V3, above 1.3 V, the highest level U1's inputs work at with +3V3 at 3.3 V
                            part U1, pin U1.3
                            related: net +3V3
                            voltage of +3V3 = 3.3 V (derived voltage from the net name)
                            U1 common-mode range = ends 2 V inside the positive supply (datasheet DocID2163 table 2 p. 6, 1.5 V at 25 °C, 2 V over temperature)
                            fix: an op-amp with rail-to-rail inputs, a divider that brings the signal into the range, or another supply for the op-amp
                            input in1:3f3d8b7f021d3683
  error      ANA-6 #826     U2.3 (+) is at 2.5 V from /LINE, above 2.3 V, the highest level U2's inputs work at with +3V3 at 3.3 V
                            part U2, pin U2.3
                            related: net +3V3, net /LINE
                            voltage of +3V3 = 3.3 V (derived voltage from the net name)
                            voltage of /LINE = 0 V to 5 V (project ana-6_common_mode_range.berc.toml nets."/LINE".voltage)
                            U2 common-mode range = ends 1 V inside the positive supply (datasheet SBOS923I section 5.7 p. 7)
                            fix: an op-amp with rail-to-rail inputs, a divider that brings the signal into the range, or another supply for the op-amp
                            input in1:d4a22ad5e2a0d243
  error      ANA-6 #ycc     U7.3 (+) is at -1 V from /BIPOLAR, below -100 mV, the lowest level U7's inputs work at with GND at 0 V
                            part U7, pin U7.3
                            related: net /BIPOLAR, net GND
                            voltage of /BIPOLAR = -1 V to 1 V (project ana-6_common_mode_range.berc.toml nets."/BIPOLAR".voltage)
                            U7 common-mode range = ends 100 mV beyond the negative supply (datasheet SBOS833R section 7.10 p. 17)
                            fix: an op-amp with rail-to-rail inputs, a divider that brings the signal into the range, or another supply for the op-amp
                            input in1:e86ea5ab8c3582d4
```

<!-- berc:generated-end -->
