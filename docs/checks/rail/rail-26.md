# `RAIL-26` Asynchronous converter rectifying through a slow diode or a body diode

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-6, NET-7 |

**Data it needs:** graph, part classes, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The diode or transistor that carries the inductor current of a switching converter while its switch is off, the reverse recovery time of the diode in the [part data](../../part-database.md) or its description, and whether the part data says that the converter needs a diode outside the part.

**What it catches.** A non-synchronous buck, inverting or boost converter that rectifies through one of these:

- a standard recovery diode (1N400x, S1x)
- the body diode of a MOSFET whose gate is tied to its source
- nothing: a buck converter without a low-side switch of its own, and no diode from ground to the switching node

**Why it matters.** The rectifier carries the full inductor current every cycle. A standard diode takes microseconds to stop conducting backwards, so each time the switch turns on, it shorts the input through the diode: current spikes, heat and EMI on the switching node. At 500 kHz such a diode barely blocks at all. Its forward drop of 0.7 V to 1 V costs efficiency too. With no rectifier at all, the inductor drives the switching node far below ground and destroys the switch.

**Example.** A 12 V to 5 V asynchronous buck at 500 kHz built with an S1M (1 A, 1000 V standard recovery) instead of an SS34: hot diode, ringing switch node, efficiency down by 10 points.

**How to check.** Find the diode on the switching node: from ground, or from the negative output, into the node of a buck or inverting converter, and from the node to the output of a boost converter. Its reverse recovery time must be short against the switching period. The LM2596 datasheet calls 50 ns or less ultrafast, and says that a 1N5400 is much too slow.

A diode is reported when its `reverse_recovery` is above `max_recovery`. Without that figure, it is reported when its symbol or its Description field calls it a general purpose or standard recovery rectifier. The check says nothing about a Schottky diode without that figure, a diode of unknown speed, a fast silicon diode such as a 1N4148 (whose only cost is its forward drop), or the diode of a transformer winding. The limit is a chosen value, twice the 50 ns of an ultrafast diode.

A missing diode is reported only if the part data says that the converter needs one, and only inductors, capacitors and resistors are on the switching node.

**Fix.** A Schottky with forward current above the output current and a voltage rating above Vin (boost: Vout); or a synchronous part.

**References.** LM2596 datasheet SNVS124G §9.1.4 (catch diode: Schottky or ultrafast, standard rectifiers must not be used); SLVA477 §4 (rectifier diode selection: use Schottky diodes); SLVA372 §4; AoE3 chapter 9.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-26"]`, or for one run with `--set RAIL-26.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-26.max_recovery` | 100 ns | the longest reverse recovery time of a diode that rectifies for a switching converter |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-26` reports on it.

### `rail-26_slow_rectifiers`

<div class="berc-sheet" markdown>
![The test schematic rail-26_slow_rectifiers](../../assets/schematics/rail-26_slow_rectifiers.svg#only-light){ width="2817" }
![The test schematic rail-26_slow_rectifiers](../../assets/schematics/rail-26_slow_rectifiers-dark.svg#only-dark){ width="2817" }
</div>

```text
  warning    RAIL-26 #2cy   D1 (S1M-E3/61T) rectifies for U1 on /SW1 and takes 1800 ns to recover: it still conducts backwards when the switch turns on
                            net /SW1, part D1, part U1
                            D1 reverse recovery time = 1800 ns (datasheet 88711 electrical characteristics p. 2, 0.5 A to 1 A reverse)
                            fix: a Schottky diode rated for the output current and the voltage of the switching node, or an ultrafast one
                            input in1:2aaab3df5b847733
  warning    RAIL-26 #0rt   U3 (LM2596S-5.0) has no low-side switch of its own, and no diode leads from ground to /SW3: the inductor current has no path when the switch turns off
                            net /SW3, part U3
                            U3 rectifier = outside the part (datasheet SNVS124G section 9.1.4 p. 18)
                            fix: a Schottky diode from ground to the switching node, close to the part
  warning    RAIL-26 #7dy   Q5 rectifies for U5 on /SW5 through its body diode, because its gate is tied to its source: the diode drops more than a Schottky diode and recovers slowly
                            net /SW5, part Q5, part U5
                            fix: a Schottky diode in its place, or a controller that drives the gate
  warning    RAIL-26 #6d2   D7 (Rectifier) rectifies for U7 on /SW7 and is a general purpose rectifier diode: it still conducts backwards when the switch turns on
                            net /SW7, part D7, part U7
                            D7 description = general purpose rectifier (derived the symbol's or the part's description)
                            fix: a Schottky diode rated for the output current and the voltage of the switching node, or an ultrafast one
                            input in1:4f99ac6c8c8f8f1b
  warning    RAIL-26 #eh3   D9 (S1M-E3/61T) rectifies for U9 on /SW9 and takes 1800 ns to recover: it still conducts backwards when the switch turns on
                            net /SW9, part D9, part U9
                            D9 reverse recovery time = 1800 ns (datasheet 88711 electrical characteristics p. 2, 0.5 A to 1 A reverse)
                            fix: a Schottky diode rated for the output current and the voltage of the switching node, or an ultrafast one
                            input in1:2aaab3df5b847733
```

RAIL-26 also fires on the test schematics of other checks: `rail-3_wrong_voltage_names`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`.

<!-- berc:generated-end -->
