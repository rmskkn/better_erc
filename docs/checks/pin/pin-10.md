# `PIN-10` Polyfuse hold current below the load, or its resistance in an accurate supply

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2, RPT-2 |

**Missing:** a rail marked as accurate.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The hold current of a resettable fuse and its highest resistance after a trip in the [part data](../../part-database.md), the current that the project file states for the net behind it, the ambient temperature, and the supply voltage.

**What it catches.** A polymeric PTC whose hold current is below the current that the load draws in normal operation, or whose resistance after a trip takes more than 5 % (`max_drop`) off the supply at that current.

**Why it matters.** The hold current is the highest current at which the PTC is guaranteed not to trip, given at 20 °C to 25 °C; it falls with temperature. Above it the PTC trips during normal use and the load browns out. Its resistance is not small (ohms for 100 mA parts) and after a trip it settles higher than new, so the load sees a lower voltage that changes with its current.

**Example.** A header's 3.3 V output goes through a polyfuse with 100 mA hold and 300 mA trip current. An adapter card drawing 120 mA works at the bench and trips after a few minutes in a warm enclosure; one drawing 80 mA sees the 3.3 V output sag by the PTC's resistance times its current.

**How to check.** Compare the load current with the hold current at the hottest ambient, then multiply the current by the highest resistance after a trip (R1max in most datasheets).

The project file has to state a current: `[nets."NAME"] current`. Without one the check does not run. It goes through the fuse when the fuse is the only way into the net's rail: no regulator on that side and no path around it. A current stated for the net in front counts when nothing else takes any of it. When the direction is not clear, nothing is reported.

The hottest ambient is the `max` of `[intent] ambient`. Above 25 °C the hold current is read on a straight line through the datasheet's values at room temperature and at 85 °C, and on past 85 °C, and the finding is an estimate. Without an ambient, the value at room temperature counts.

A fuse that is not in the part data is not judged. A supply that has to be more accurate than `max_drop` allows is not known to the check: set a lower `max_drop` for such a board. The 5 % is a chosen value.

**Fix.** A PTC with a hold current above the worst-case load at the hottest ambient, or an eFuse whose current limit is accurate and whose on-resistance is milliohms.

**References.** Bourns MF-MSMF datasheet Rev. BE (hold current, R1max, thermal derating table); Fuseology "PTC Characteristics and Terms" (hold and trip current, rerating with temperature); Wikipedia, Resettable fuse (hold current, resistance after a trip); SLVA862A §1 (PTC resistance after resets).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-10"]`, or for one run with `--set PIN-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-10.max_drop` | 0.05 | the most of the supply's voltage a resettable fuse may drop once it has tripped, as a fraction |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-10` reports on it.

### `pin-10_polyfuse_hold`

<div class="berc-sheet" markdown>
![The test schematic pin-10_polyfuse_hold](../../assets/schematics/pin-10_polyfuse_hold.svg#only-light){ width="2785" }
![The test schematic pin-10_polyfuse_hold](../../assets/schematics/pin-10_polyfuse_hold-dark.svg#only-dark){ width="2785" }
</div>

```text
  warning    PIN-10 #8vv    F1 (MF-MSMF010) carries the 120 mA of +3V3_A and holds only 59.2 mA at 60 °C: it can trip in normal use (estimate)
                            net +3V3, net +3V3_A, part F1
                            F1 hold current at 60 °C = 59.2 mA (assumed on a line through MFMSMF electrical characteristics p. 1, 23 °C and MFMSMF thermal derating table p. 9, 85 °C)
                            ambient = 60 °C (project pin-10_polyfuse_hold.berc.toml intent.ambient)
                            +3V3_A current = 120 mA (project pin-10_polyfuse_hold.berc.toml nets."+3V3_A".current)
                            fix: a fuse that holds the load's current at the hottest ambient, or an eFuse with a set current limit
                            input in1:797ccf777b70b0d4
  warning    PIN-10 #1h7    F4 (MF-MSMF020/60) has up to 6 Ω once it has tripped: the 100 mA of +3V3_D then lose 600 mV of +3V3 (3.3 V) in it (estimate)
                            net +3V3, net +3V3_D, part F4
                            F4 resistance after a trip = 6 Ω (datasheet MFMSMF electrical characteristics p. 1, R1max, 23 °C)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            largest drop = 5 % of the supply (assumed PIN-10.max_drop)
                            +3V3_D current = 100 mA (project pin-10_polyfuse_hold.berc.toml nets."+3V3_D".current)
                            fix: a fuse with a higher hold current, which has less resistance, or an eFuse
                            input in1:97bcbc585733e843
  warning    PIN-10 #9zw    F2 (MF-MSMF110/16) carries the 900 mA of +5V_B and holds only 808 mA at 60 °C: it can trip in normal use (estimate)
                            net +5V, net +5V_B, part F2
                            F2 hold current at 60 °C = 808 mA (assumed on a line through MFMSMF electrical characteristics p. 1, 23 °C and MFMSMF thermal derating table p. 9, 85 °C)
                            ambient = 60 °C (project pin-10_polyfuse_hold.berc.toml intent.ambient)
                            +5V_B current = 900 mA (project pin-10_polyfuse_hold.berc.toml nets."+5V_B".current)
                            fix: a fuse that holds the load's current at the hottest ambient, or an eFuse with a set current limit
                            input in1:11bc287d30620f04
```

<!-- berc:generated-end -->
