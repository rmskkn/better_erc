# `BKF-5` Backfeed through LDOs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-5 |

**Missing:** an outside supply on a connector of a rail the board makes; regulators inside ICs.

**Data it needs:** graph, part classes, values, rails, pin roles, power states, part data.

<!-- berc:facts-end -->

**Looks at.** The power states of the board, the linear regulators with their input and output, what else is on the input rail, and `reverse_blocked` in the [part data](../../part-database.md).

**What it catches.** An LDO whose output can be higher than its input in some state: the output is held up by a backup source, by an external supply on a connector, or by a large output capacitance while the input collapses.

**Why it matters.** A PMOS pass element has a body diode from output to input; with VOUT above VIN it conducts and the output feeds the input rail. TI limits the reverse current of parts like the TPS7A02 to 5 % of the rated current; many LDOs have no blocking at all. The rail upstream sees the LDO's load, and the LDO can be damaged.

**Example.** A connector pin can feed the `+VREF` rail from outside while the board's own sources are off. An adjustable LDO for `+VREF` then needs either a back-to-back PMOS pair behind it or reverse-current blocking with its enable off: a plain LDO would let the external level feed back into the board's supply.

**How to check.** For each linear regulator, look for a power state that has its output on and its input off, because a connector is absent or a switch is off. The output is on then through another source: a diode, a second regulator, a battery.

A regulator whose part data says that it blocks reverse current is not reported. One without that statement is taken to have a body diode, and the finding is an estimate. Nothing is reported when only the regulator itself and capacitors are on the input net, as behind a diode in series with the input: nothing runs from the current that comes back.

Not seen: a connector on a rail that the board makes, which counts as an outlet; a large output capacitor while the input falls; the internal regulator of another IC.

**Fix.** An LDO with reverse-current protection, a Schottky in series with the output or input, or a back-to-back switch.

**References.** SSZT658 (reverse current through the pass FET's body diode; Schottky, second FET); TPS7A02 §7.3.2 "Active Discharge" (reverse current limited to 5 % of the rated current).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-5` reports on it.

### `bkf-5_ldo_live_output`

<div class="berc-sheet" markdown>
![The test schematic bkf-5_ldo_live_output](../../assets/schematics/bkf-5_ldo_live_output.svg#only-light){ width="2670" }
![The test schematic bkf-5_ldo_live_output](../../assets/schematics/bkf-5_ldo_live_output-dark.svg#only-dark){ width="2670" }
</div>

```text
  warning    BKF-5 #g56     +5V_A is off when J1 is absent, while +3V3_A is on: +3V3_A feeds +5V_A through the pass transistor of U1, and with it J1, U3 and U5
                            net +3V3_A, net +5V_A, part U1
                            related: part J1, part U3, part U5
                            +5V_A off while +3V3_A is on = J1 absent (derived power state `J1 absent`)
                            path = the pass transistor of U1 (datasheet SLVSAG6D section 7.3.1 p. 11, body diode of the pass transistor)
                            fix: an LDO that blocks reverse current, a Schottky diode in series with its output, or a switch that takes the other source off together with the input
                            input in1:1617e7987434281d
  warning    BKF-5 #p29     +5V_B is off when J2 is absent, while +3V3_B is on: +3V3_B feeds +5V_B through the pass transistor of U2, and with it J2 (estimate)
                            net +3V3_B, net +5V_B, part U2
                            related: part J2
                            +5V_B off while +3V3_B is on = J2 absent (derived power state `J2 absent`)
                            path = the pass transistor of U2 (assumed the pass transistor of an LDO has a body diode)
                            fix: an LDO that blocks reverse current, a Schottky diode in series with its output, or a switch that takes the other source off together with the input
                            input in1:3e779d1c1357a8f8
```

BKF-5 also fires on the test schematics of other checks: `seq-2_enable_loops`.

<!-- berc:generated-end -->
