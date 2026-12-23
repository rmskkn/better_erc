# `BKF-4` Backfeed through MOSFETs in DC-DC converters

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-5 |

**Missing:** an outside supply on a connector of a rail the board makes; an input that falls while the converter still switches.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states, part data.

<!-- berc:facts-end -->

**Looks at.** The power states of the board, the buck converters, load switches and MOSFETs between two rails, what else is on the rail in front of them, and `reverse_blocked` in the [part data](../../part-database.md).

**What it catches.** A synchronous converter whose output can be held up by another source (a battery, a second supply ORed in, a large capacitor) while its input is off or falling.

**Why it matters.** The high-side FET's body diode connects the output to the input: a buck with a live output and a dead input powers its own input rail, and everything else on that rail, through the diode. With the controller still switching as VIN falls, the converter can also run backwards (current flows from output to input through the low-side FET) and the reverse current can destroy the low-side FET.

**Example.** A 12 V → 5 V synchronous buck whose 5 V output is joined straight to a USB 5 V input, with no diode or switch between them. Unplug the 12 V supply with USB connected, and the 12 V rail, with every load on it, rises to about 4.3 V through the buck's high-side body diode.

**How to check.** Look for a power state in which the rail behind a part is on from another source while the rail in front is off, because a connector is absent or a switch is off. Three kinds of part pass current back then:

- a buck converter, through its inductor and the body diode of its high-side switch. The finding is an estimate unless the part data says so.
- a load switch whose part data says that it does not block reverse current.
- a MOSFET between two rails with its body diode towards the rail that is off.

A boost or a four-switch buck-boost converter has a body diode the other way round at its output and is not reported. Nothing is reported either when only the part itself and capacitors are on the rail in front.

Not seen: a connector on a rail that the board makes, which counts as an outlet (a USB port joined straight to such a rail is in [`BKF-11`](bkf-11.md)); an input that falls while the converter still switches.

**Fix.** An ideal diode or a diode on the shared output, a converter with reverse-current blocking, or an input UVLO (EN divider) set above the output voltage so the converter stops before VIN falls to VOUT.

**References.** SLUA962 §2 "Reverse Current Forming Mechanism", §3 "Low-side MOSFET Failure Mechanism", §4 "Solutions" (input UVLO above VOUT); SLVAE57 §8 "ORing Power Supplies with Ideal Diode Controllers".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-4` reports on it.

### `bkf-4_live_output`

<div class="berc-sheet" markdown>
![The test schematic bkf-4_live_output](../../assets/schematics/bkf-4_live_output.svg#only-light){ width="2640" }
![The test schematic bkf-4_live_output](../../assets/schematics/bkf-4_live_output-dark.svg#only-dark){ width="2640" }
</div>

```text
  error      BKF-4 #3ap     +12V is off when J1 is absent, while +5V is on: +5V feeds +12V through the inductor and the high-side switch of U1, and with it J1 (estimate)
                            net +5V, net +12V, part U1
                            related: part J1
                            +12V off while +5V is on = J1 absent (derived power state `J1 absent`)
                            path = the inductor and the high-side switch of U1 (assumed the high-side switch of a buck converter has a body diode)
                            fix: an ideal diode or a Schottky diode in series with the output, a switch of two MOSFETs back to back, or a part that blocks reverse current
                            input in1:1617e7987434281d
  error      BKF-4 #emv     +3V3_IN is off when J3 is absent, while +3V3_SW is on: +3V3_SW feeds +3V3_IN through the body diode of Q1, and with it J3 and U3
                            net +3V3_IN, net +3V3_SW, part Q1
                            related: part J3, part U3
                            +3V3_IN off while +3V3_SW is on = J3 absent (derived power state `J3 absent`)
                            path = the body diode of Q1 (derived the direction of the MOSFET)
                            fix: an ideal diode or a Schottky diode in series with the output, a switch of two MOSFETs back to back, or a part that blocks reverse current
                            input in1:c6d9c7ec6017ae39
```

<!-- berc:generated-end -->
