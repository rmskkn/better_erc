# `RATE-6` LDO current rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on RPT-2, CFG-2, CFG-5 |

**Missing:** the sum of the loads from part data.

**Data it needs:** graph, part classes, pin roles, part data, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The current the project states for a linear regulator's output rail, and the regulator's rated output current from the part database.

**What it catches.** A linear regulator whose output rail draws more than its rated output current, when the loads' consumption is known.

**Why it matters.** Beyond its rating the regulator current-limits: the rail sags, parts brown out at the worst moment (radio transmit bursts, LED flashes, motor start). Even below the limit, current sets dissipation (`RATE-21`). Consumption grows during a design as features are added to an "auxiliary" rail.

**Example.** A TLV702 (300 mA) feeding an ESP32 module: Wi-Fi transmit peaks reach several hundred milliamps, so the rail dips and the module resets during transmission, although the average consumption is well below 300 mA.

**How to check.** The load is the largest `current` stated under `[nets.NET]` for the regulator's output or a net behind beads and small resistors on the same rail; state the peak, not the average. It must not exceed the rated output current. A rail with a second supply is left out, because the two may share the load. The loads are not added up from part data, so a rail without a stated current is not judged.

**Fix.** A regulator with a higher rating (or a buck converter), splitting the loads over two rails, or bulk capacitance sized for short peaks.

**References.** TLV702 datasheet (300 mA rating); SLVA118 §3 (power dissipation in the linear regulator).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-6` reports on it.

### `rate-6_regulator_current`

<div class="berc-sheet" markdown>
![The test schematic rate-6_regulator_current](../../assets/schematics/rate-6_regulator_current.svg#only-light){ width="2859" }
![The test schematic rate-6_regulator_current](../../assets/schematics/rate-6_regulator_current-dark.svg#only-dark){ width="2859" }
</div>

```text
  warning    RATE-6 #are    U1 (TLV70233DBVR) is rated for 300 mA at its output +3V3_A and feeds the 450 mA of +3V3_A: beyond its rating it limits the current and the rail sags
                            net +3V3_A, part U1
                            U1 rated output current = 300 mA (datasheet SLVSAG6D table 6.3 p. 4)
                            +3V3_A current = 450 mA (project rate-6_regulator_current.berc.toml nets."+3V3_A".current)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:20b5f73c2d3b9fb9
  warning    RATE-6 #ym2    U3 (AP2112K-3.3TRG1) is rated for 600 mA at its output +3V3_C and feeds the 800 mA of +3V3_CF: beyond its rating it limits the current and the rail sags
                            net +3V3_C, part U3
                            related: net +3V3_CF
                            U3 rated output current = 600 mA (datasheet DS39724 electrical characteristics p. 4 to 8)
                            +3V3_CF current = 800 mA (project rate-6_regulator_current.berc.toml nets."+3V3_CF".current)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:58d5820936bc2c13
```

<!-- berc:generated-end -->
