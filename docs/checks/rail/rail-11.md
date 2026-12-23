# `RAIL-11` Feedback divider sensing the wrong node

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles.

<!-- berc:facts-end -->

**Looks at.** The feedback pin of each converter, the net at the top of its divider (or the rail that the pin sits on), everything on that net, and the parts that lead from it to the load.

**What it catches.** A regulator that senses its output in front of a ferrite, a filter inductor, a series resistor or shunt, a transistor or a load switch, with its whole load behind that part. Also a divider whose top is on a rail that another converter makes and that the regulator's own output does not reach.

**Why it matters.** Everything between the sense point and the load drops voltage with current: a ferrite's DCR, a shunt, a load switch's Rds(on). At full load the load sees less than the nominal, and a filter inside the loop can make the regulator unstable.

**Example.** A 1.0 V FPGA core buck sensing before a 0.1 Ω ferrite: at 2 A the core sees 0.8 V, below its 0.95 V minimum.

**How to check.** Follow the top resistor of the divider to its net. For a buck converter, the net behind its output inductor counts as its output, also without a rail's name. The check reports the regulator if one part, or several in parallel, carries all current from that net to supply pins behind it. A series resistor is reported if it drops more than `max_drop` of the rail's voltage at the regulator's rated current, so it needs the rating from the part database. `max_drop` (1 %) and `max_feed` (100 Ω) are chosen values.

Nothing is reported if a part takes its supply directly from the sensed net: a ferrite to one analog supply beside the main load is normal design. The same applies if the net has a connector or any other part that may draw current, if another regulator is the only load, if the far side has a second source, or if the regulator also senses there. Fuses, diodes and mechanical switches are not judged.

**Fix.** Sense at the load, with the datasheet's guidance for a filter inside the loop, or take the ferrite out of the high-current path (`DEC-9`). Behind a switch, the feedback opens when the switch is off, so it is often better to switch the regulator with its enable pin.

**References.** SLVA477 §5 (the divider sets the voltage at its top node); AoE3 chapter 9 (remote sensing).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-11"]`, or for one run with `--set RAIL-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-11.max_feed` | 100 Ω | the largest series resistor that still feeds a rail (an RC filter, a shunt) |
| `RAIL-11.max_drop` | 0.01 | the largest drop across a series resistor at the regulator's rated current, as a fraction of the rail's voltage |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-11` reports on it.

### `rail-11_feedback_sense_point`

<div class="berc-sheet" markdown>
![The test schematic rail-11_feedback_sense_point](../../assets/schematics/rail-11_feedback_sense_point.svg#only-light){ width="2788" }
![The test schematic rail-11_feedback_sense_point](../../assets/schematics/rail-11_feedback_sense_point-dark.svg#only-dark){ width="2788" }
</div>

```text
  warning    RAIL-11 #9qp   U4 makes +1V8_D, but its feedback divider R7 and R8 senses +3V3_A, which U1 makes
                            net +1V8_D, net +3V3_A, pin U4.4
                            related: part R7, part R8, part U1
                            fix: connect the top of the divider to +1V8_D
  warning    RAIL-11 #aed   U1 regulates +3V3_A, but its whole load U11.1 (VDD) sits behind FB1 on +3V3_A1: its drop is not regulated
                            net +3V3_A, part FB1, pin U1.4
                            related: net +3V3_A1, part R1, part R2, pin U11.1
                            fix: take the feedback from the load side, with the datasheet's guidance for a filter or a switch inside the loop, or take the part out of the load's path
  warning    RAIL-11 #hsj   U2 regulates +3V3_B, but its whole load U12.1 (VDD) sits behind R20 on +3V3_B1: it drops 50 mV (1.5 %) at the rated 1 A of U2
                            net +3V3_B, part R20, pin U2.4
                            related: net +3V3_B1, part R3, part R4, pin U12.1
                            R20 = 0.05 (sch rail-11_feedback_sense_point.kicad_sch)
                            U2 rated output current = 1 A (partdb builtin:richtek/rt5760.toml RT5760)
                            +3V3_B voltage = 3.318 V (derived the reference of U2 (partdb builtin:richtek/rt5760.toml RT5760) through its divider R3, R4)
                            fix: take the feedback from the load side, with the datasheet's guidance for a filter or a switch inside the loop, or take the part out of the load's path
                            input in1:52dd39e762e606f5
  warning    RAIL-11 #8js   U3 regulates +3V3_C, but its whole load U13.1 (VDD) sits behind Q1 on +3V3_C1: its drop is not regulated
                            net +3V3_C, part Q1, pin U3.4
                            related: net +3V3_C1, part R5, part R6, pin U13.1
                            fix: take the feedback from the load side, with the datasheet's guidance for a filter or a switch inside the loop, or take the part out of the load's path
  warning    RAIL-11 #e6s   U21 regulates /VOUT_J, but its whole load U31.1 (VDD) sits behind FB21 on +3V3_J: its drop is not regulated
                            net /VOUT_J, part FB21, pin U21.4
                            related: net +3V3_J, part R211, part R212, pin U31.1
                            fix: take the feedback from the load side, with the datasheet's guidance for a filter or a switch inside the loop, or take the part out of the load's path
```

<!-- berc:generated-end -->
