# `SHORT-8` Direct connections to battery and other high-energy nets

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, CFG-2 |

**Missing:** supercapacitors, sense lines, cells of no stated type, inputs the project file does not mark.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Rechargeable lithium cells and packs without protection, connectors on nets that the project file marks `kind = "battery"` or `kind = "external"`, and the capacitors, TVS diodes and zeners on their nets.

**What it catches.** Capacitors, TVS diodes and zeners straight across a battery or an input that can deliver a large current (a bench supply, a vehicle's 12 V), with no fuse, PTC, protection or series resistance in between.

**Why it matters.** A battery does not current-limit. A short anywhere on a net tied straight to it (a cracked MLCC, a solder bridge, a probe slip) has hundreds of amps available until something burns open, usually a trace or the cell. A capacitor or a TVS usually fails short, so each one ahead of the fuse is such a point.

**Example.** A Li-ion pack with a 10 µF 0805 MLCC straight across the cell terminals and no protection IC in front: a flex crack in that capacitor shorts the cell, the board chars before the cell's own protection reacts.

**How to check.** From each terminal of the source, follow the net through diodes, ferrites, inductors and resistors of up to 1 Ω (`min_limit_resistance`). A fuse, a transistor, a switch or a jumper ends the way. Every capacitor, TVS or zener between two terminals reached like this is reported, one finding for each source. Two capacitors in series are not. Cells or packs with a protector, or stated as protected (`pack` of `BAT-1`), are left out. ICs without a fuse are left to `PIN-4`.

**Fix.** A fuse or protection IC right at the source, and everything else after it. A capacitor that has to stay ahead of the fuse can be two in series, so that one shorted part does not short the source.

**References.** SLVA139 (protection right at the battery); catalogue `PIN-4` (no overcurrent protection on an input).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SHORT-8"]`, or for one run with `--set SHORT-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SHORT-8.min_limit_resistance` | 1 ohm | a series resistor above this limits the current of a short; one up to it does not |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-8` reports on it.

### `short-8_ahead_of_the_fuse`

<div class="berc-sheet" markdown>
![The test schematic short-8_ahead_of_the_fuse](../../assets/schematics/short-8_ahead_of_the_fuse.svg#only-light){ width="2141" }
![The test schematic short-8_ahead_of_the_fuse](../../assets/schematics/short-8_ahead_of_the_fuse-dark.svg#only-dark){ width="2141" }
</div>

```text
  warning    SHORT-8 #8pa   C1 and C2 are straight across BT1 (/BAT_A), ahead of any fuse or protection: one that fails short carries all the current that BT1 can deliver
                            net /BAT_A, part BT1
                            related: part C1, part C2
                            BT1 type = 18650 (sch short-8_ahead_of_the_fuse.kicad_sch)
                            fix: a fuse or a protector right at the source with these parts after it; a capacitor that has to stay ahead of it as two in series
                            input in1:0e05a8c1542263d7
  warning    SHORT-8 #t7v   D1 is straight across J1 (/VIN_A), ahead of any fuse or protection: if it fails short, it carries all the current that J1 can deliver
                            net /VIN_A, part J1
                            related: part D1
                            /VIN_A kind = external (project short-8_ahead_of_the_fuse.berc.toml nets."/VIN_A".kind)
                            fix: a fuse or a protector right at the source with these parts after it; a capacitor that has to stay ahead of it as two in series
                            input in1:4239c35c1ebdd7b6
```

SHORT-8 also fires on the test schematics of other checks: `pas-17_stiff_capacitors`.

<!-- berc:generated-end -->
