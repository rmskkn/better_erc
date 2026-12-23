# `DRV-20` RDS(on) only specified at a gate voltage above the drive available

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data. **Folds in:** [`DRV-1`](drv-1.md).

<!-- berc:facts-end -->

**Looks at.** The lowest VGS at which RDS(on) of each MOSFET is specified (part data) and the largest gate-source voltage its circuit gives it. The gate voltage comes from the logic pins, transistors and buttons that drive the gate and from its pull resistors and dividers.

**What it catches.** A MOSFET whose datasheet gives RDS(on) only at a gate voltage higher than the drive the board provides (a 10 V-rated FET driven at 3.3 or 5 V).

**Why it matters.** Above VGS(th) the FET conducts, but RDS(on) falls steeply with VGS until it reaches the specified value. With only 10 V figures in the datasheet, the resistance at 3.3 V is not guaranteed at all: the typical curve may show a few times the rated value, and the worst-case part is worse. The FET heats in proportion. `DRV-1` asks whether it turns on; this asks whether it turns on enough.

**Example.** An IRF540N, RDS(on) specified only at VGS = 10 V, as the load switch for 3 A from a 5 V gate drive: on the typical curve it carries the current, on a part at the edge of VGS(th) it dissipates watts.

**How to check.** The lowest VGS at which the part data specifies RDS(on) against the gate drive, with `drive_tolerance` (10 %) allowed. Only a FET that switches a load is reported: its drain is a rail, or is on a relay, motor, solenoid, inductor, ferrite, fuse or supply pin, or on a resistor below `load_ohms` (100 Ω) to a rail or ground. In front of a pull-up or a gate, a few ohms do not matter. A FET that does not clear its threshold is reported by `DRV-1` instead. The check reports nothing when something on the gate net has a level that is not known, such as a connector or an analog output, when the source is on no rail or ground with a known voltage, or when the part database has no figure for the transistor. A P-channel MOSFET whose gate only resistors hold is left to `PIN-17`.

The defaults of `drive_tolerance` and `load_ohms` are chosen values, not datasheet figures.

**Fix.** A logic-level part specified at the drive voltage (RDS(on) at 2.5 V or 4.5 V), or more gate drive.

**References.** AN11158 §2.6.1 (Fig. 8, RDS(on) as a function of VGS); SLVA716 §2.3; catalogue `DRV-1`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-20"]`, or for one run with `--set DRV-20.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-20.drive_tolerance` | 0.1 | how far the drive may be below the gate voltage RDS(on) is specified at, as a fraction of it |
| `DRV-20.load_ohms` | 100 Ω | a resistor from the drain to a rail or ground of at least this limits the current so far that RDS(on) does not matter |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-20` reports on it.

### `drv-20_on_resistance`

<div class="berc-sheet" markdown>
![The test schematic drv-20_on_resistance](../../assets/schematics/drv-20_on_resistance.svg#only-light){ width="2495" }
![The test schematic drv-20_on_resistance](../../assets/schematics/drv-20_on_resistance-dark.svg#only-dark){ width="2495" }
</div>

```text
  warning    DRV-20 #hxz    Q1 switches /COIL1 with 3.3 V between gate and source from U1.3 (PA0), but its RDS(on) is specified from 10 V up
                            net /GATE1, part Q1
                            related: net /COIL1, net GND, pin U1.3
                            Q1 type = N-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q1 lowest VGS of RDS(on) = 10 V (DS30206 p. 2) (partdb builtin:diodes/bss138w.toml BSS138W)
                            fix: a MOSFET with RDS(on) specified at this drive, or a higher gate voltage
                            input in1:716e7eb97231423c
  warning    DRV-20 #254    Q4 switches /+3V3_SENS with 3.3 V between gate and source from U1.6 (PA3), but its RDS(on) is specified from 4.5 V up
                            net /GATE4, part Q4
                            related: net +3V3, net /+3V3_SENS, pin U1.6
                            Q4 type = P-channel MOSFET (derived class from the library symbol)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            Q4 lowest VGS of RDS(on) = 4.5 V (SLMT330V3CP p. 2) (partdb builtin:slkor/slmt330v3cp.toml SLMT330V3CP)
                            fix: a MOSFET with RDS(on) specified at this drive, or a higher gate voltage
                            input in1:94011f524e9a5454
```

<!-- berc:generated-end -->
