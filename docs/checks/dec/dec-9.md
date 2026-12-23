# `DEC-9` Ferrite bead in series with a high-current rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2, RPT-2 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, parts snapshot, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The current that the project file states for the rail behind a ferrite bead, and the rated current and DC resistance of each of its MPNs in the [parts snapshot](../../parts.md).

**What it catches.** A ferrite bead that carries more than half of its rated current, or whose DC resistance takes more than 3 % off the rail's voltage. Both limits are settings.

**Why it matters.** Bead impedance falls sharply with DC current as the ferrite saturates: a 600 Ω bead at 0 A can be under 100 Ω at half its rated current, so the filter does nothing exactly when the load is busy. Its DCR (0.1-0.5 Ω for small beads) also drops the rail: 0.3 Ω at 1 A is 0.3 V, a tenth of a 3.3 V rail.

**Example.** An 0603 bead labelled 600 Ω at 100 MHz, rated 1.3 A with 0.15 Ω DCR, feeding a 1 A camera module: at 1 A its impedance is a fraction of the label value, and the module sees 150 mV less.

**How to check.** Compare the current with the lowest rated current of the bead's MPNs, and multiply it by their highest DC resistance (DCR).

The project file has to state a current: `[nets."NAME"] current`. Without one the check does not run. It goes through the bead when the bead is the only way into the net's rail: no regulator on that side and no path around it. A current stated for the net in front counts when nothing else takes any of it. When the direction is not clear, nothing is reported. Two beads in parallel share the current in an unknown ratio and are not judged.

At half the rated current, AN-1368 shows beads that lose up to 90 % of their inductance. The 3 % of the voltage (`max_drop`) is a chosen value.

The limit is `max_share` of the rated current, or 1 / `derating.ferrite_bead_i` if that is lower. An MPN without a rated current or a DCR in the snapshot is not judged on it.

**Fix.** A bead with a much higher current rating, an LC filter with a power inductor, or no filter on that rail.

**References.** Analog Devices AN-1368, *Ferrite Bead Demystified* ("DC bias current considerations"); Wikipedia, Ferrite bead.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-9"]`, or for one run with `--set DEC-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-9.max_share` | 0.5 | the most of its rated current a bead may carry, as a fraction, before its impedance falls too far |
| `DEC-9.max_drop` | 0.03 | the most of the rail's voltage a bead's DC resistance may drop, as a fraction |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-9` reports on it.

### `dec-9_bead_current`

<div class="berc-sheet" markdown>
![The test schematic dec-9_bead_current](../../assets/schematics/dec-9_bead_current.svg#only-light){ width="2758" }
![The test schematic dec-9_bead_current](../../assets/schematics/dec-9_bead_current-dark.svg#only-dark){ width="2758" }
</div>

```text
  warning    DEC-9 #kqz     FB1 between +3V3 and +3V3_A carries the 1 A of +3V3_A: that is 77 % of the 1.3 A BEAD-1A3 is rated for, and a bead loses most of its impedance as it nears its rating
                            net +3V3, net +3V3_A, part FB1
                            BEAD-1A3 rated current = 1.3 A (partdb parts.lock.toml BEAD-1A3 rated_current (manual))
                            DEC-9.max_share = 50 % of it (derived DEC-9 default)
                            +3V3_A current = 1 A (project dec-9_bead_current.berc.toml nets."+3V3_A".current)
                            fix: a bead rated for several times the current, a power inductor with a capacitor behind it, or no filter on this rail
                            input in1:3583a8332ce3152a
  warning    DEC-9 #83a     FB2 between +3V3 and +3V3_B carries the 1 A of +3V3_B: its DC resistance of 300 mΩ takes 300 mV off 3.3 V
                            net +3V3, net +3V3_B, part FB2
                            BEAD-3A-HR DC resistance = 300 mΩ (partdb parts.lock.toml BEAD-3A-HR dcr (manual))
                            rail voltage = 3.3 V (derived voltage from the net name)
                            +3V3_B current = 1 A (project dec-9_bead_current.berc.toml nets."+3V3_B".current)
                            fix: a bead rated for several times the current, a power inductor with a capacitor behind it, or no filter on this rail
                            input in1:5377094b68e16d68
```

<!-- berc:generated-end -->
