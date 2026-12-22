# `SEQ-8` Reset of a multi-rail part released by an RC alone

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Reset pins that the [part data](../../part-database.md) marks with `held_until_powered`, on parts with two or more supplies: every part on the reset net, and the order in which the board makes the supplies.

**What it catches.** Such a reset with nothing on it but resistors, capacitors, diodes, buttons and test points, when another supply of the part may come up after the rail that pulls the reset up.

**What it leaves out.** A part whose data does not state the requirement, among them parts whose datasheet allows a resistor and a capacitor. A reset that anything active is on, whatever that part watches. A pull-up rail whose converter waits for a power-good signal. The time constant is not computed.

**Why it matters.** An RC times from the rail it is pulled to, not from the last rail to come up; if another rail is slow (a large load, a low input, cold), reset is released before the part is fully powered and it starts in an undefined state. A slow input ramp also makes the RC threshold crossing slow and noisy, giving several resets. Supervisors have a defined threshold and delay.

**Example.** An AM335x PWRONRSTn on a 10k/1 µF RC to `+3V3`, while the core buck starts later from the 5 V input: the datasheet's figures expect PWRONRSTn low until all supplies are valid. With a soft-starting core rail at cold the RC releases first.

**How to check.** Count the supplies, those behind a ferrite, a fuse or a small resistor of one another as one. Look for a supervisor, a power-good output, a transistor, an MCU or a connector on the reset. Without one, follow the rail of the pull-up back through its converters and their enables: a supply that this rail is made from, or that enables it, is there first.

**Fix.** A voltage supervisor on the last rail (or several), or PGs wired-ANDed into reset; the RC can stay as glitch filter.

**References.** AM335x §6.1 (PWRONRSTn in the power-up sequencing figures); Wikipedia, Power-on reset.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-8` reports on it.

### `seq-8_reset_by_rc`

<div class="berc-sheet" markdown>
![The test schematic seq-8_reset_by_rc](../../assets/schematics/seq-8_reset_by_rc.svg#only-light){ width="4508" }
![The test schematic seq-8_reset_by_rc](../../assets/schematics/seq-8_reset_by_rc-dark.svg#only-dark){ width="4508" }
</div>

```text
  warning    SEQ-8 #ge6     U1.3 (CRESET_N) is released by C1 and R1 alone from +3V3: nothing holds the reset until all of +1V2 and +3V3 are valid
                            pin U1.3
                            related: net +1V2, net +3V3, part C1, part R1
                            U1.3 (CRESET_N) held until every supply is valid = required (datasheet DST8 power up sequence p. 28: held low for tCRESET_N after all power supplies are stable)
                            fix: a supervisor on the supply that comes up last, or the power-good outputs of the regulators wired together, on the reset; a capacitor may stay as a filter
  warning    SEQ-8 #8b2     U2.3 (CRESET_N) is released by C2 alone: nothing holds the reset until all of +1V2 and +3V3 are valid
                            pin U2.3
                            related: net +1V2, net +3V3, part C2
                            U2.3 (CRESET_N) held until every supply is valid = required (datasheet DST8 power up sequence p. 28: held low for tCRESET_N after all power supplies are stable)
                            fix: a supervisor on the supply that comes up last, or the power-good outputs of the regulators wired together, on the reset; a capacitor may stay as a filter
```

<!-- berc:generated-end -->
