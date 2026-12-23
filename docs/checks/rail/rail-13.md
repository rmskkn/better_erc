# `RAIL-13` Boost converter output not isolated when disabled

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-6, NET-7, NET-8 |

**Missing:** a rectifier inside the part without part data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states, part data.

<!-- berc:facts-end -->

**Looks at.** The boost converters with their inductor and diode, the power states of the board, what takes power from the output, and `load_disconnect` in the [part data](../../part-database.md).

**What it catches.** A boost whose output is meant to be off in some power state, built with a part (or a discrete inductor and diode) that leaves a DC path from input to output when disabled.

**Why it matters.** In a classic boost the inductor and the rectifier are a straight path from Vin to Vout: "off" is Vin minus a diode drop. A 5 V USB output from a battery boost stays at 3.5 V when off, a sensor rail meant to cut power keeps it, and the "disabled" load drains the battery.

**Example.** A 3.7 V cell boosted to 5 V for a USB port with an asynchronous boost and a Schottky: with EN low the port still has 3.4 V and the attached device draws the battery flat. A boost with true load disconnect (TPS61099 class: the rectifying PMOS turns fully off) avoids it.

**How to check.** Recognise the boost converter by the inductor from its input to the switching node. Its output is off in some power state while the input is on, as a rule because a pin of the MCU disables it.

With a diode outside the part from the switching node to the output, the path is always there. With the rectifier inside, the part data decides: `load_disconnect` with `is = false` is a finding, and a part without the statement is not judged. A load switch behind the converter cuts the path, so an output that feeds only load switches is not reported.

**Fix.** A boost with load disconnect, or a load switch after the boost.

**References.** SLVA372 §1 (topology); TPS61099 §7.1, §7.3.3; Wikipedia, Boost converter.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-13` reports on it.

### `rail-13_disabled_boost`

<div class="berc-sheet" markdown>
![The test schematic rail-13_disabled_boost](../../assets/schematics/rail-13_disabled_boost.svg#only-light){ width="2601" }
![The test schematic rail-13_disabled_boost](../../assets/schematics/rail-13_disabled_boost-dark.svg#only-dark){ width="2601" }
</div>

```text
  warning    RAIL-13 #ysy   +5V_A is meant to be off when U9.3 (PA0) switches off U1.3 (EN), but D1, L1 and U1 still joins it to +3V7: J2 gets the input voltage less a diode drop
                            net +3V7, net +5V_A, part U1
                            related: part D1, part J2, part L1, part U9, pin U1.3, pin U9.3
                            +5V_A off while +3V7 is on = +5V_A off (derived power state `+5V_A off`)
                            path while disabled = input to output (derived an inductor and a diode in series)
                            fix: a boost converter that disconnects its load while it is disabled, or a load switch behind it
                            input in1:655c15f3114daa16
```

<!-- berc:generated-end -->
