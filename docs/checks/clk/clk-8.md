# `CLK-8` Crystal load capacitors vs the crystal's CL

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** The load capacitance CL a crystal states (a field `CL` or `Load Capacitance`, the part database, or one capacitance such as `10pF` in its value or description), the capacitors from both of its nets to ground, and a stray capacitance (`stray_capacitance`, 3 pF unless the project sets it).

**What it catches.** Load capacitors that do not give the crystal its specified load capacitance CL.

**Why it matters.** A crystal oscillates at its nominal frequency only with the load it was cut for; a wrong load pulls it by tens of ppm per pF, and a much too large one lowers the oscillator's gain margin until it does not start (AN2867 §3.3-3.4). The catalogue's rule of thumb C1 = C2 ≈ 2·CL − Cstray uses the stray per pin; with AN2867's total stray Cs it reads CL = C1·C2/(C1 + C2) + Cs, so C1 = C2 = 2·(CL − Cs).

**Example.** A 12 MHz RP2350 crystal follows Raspberry Pi's design: CL = 10 pF, 15 pF capacitors, about 3 pF stray: 7.5 + 3 = 10.5 pF (RP2350 HW §4). Fitting 22 pF "because the other crystal had them" gives 14 pF, 4 pF too much, which pulls the crystal tens of ppm low.

**How to check.** The two sides in series plus the stray capacitance, against CL. The check reports a load that is off by more than 25 % of CL (`load_tolerance`) and by more than 2 pF (`load_difference`). While the stray capacitance is the default, the finding is an estimate. Nothing is reported for a crystal that states no CL, or with no capacitor on one of its nets: the oscillator may have its own.

The default stray capacitance is what the RP2350 HW §4 assumes; AN2867 §3.3 counts with 5 pF in its example. `load_tolerance` and `load_difference` are chosen values that leave room for that spread.

**Fix.** Recompute the capacitors; confirm on the board by measuring the frequency (AN2867 §4.2 step 2).

**References.** AN2867 §3.3, §4.2; RP2350 HW §4; Wikipedia, Pierce oscillator.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-8"]`, or for one run with `--set CLK-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-8.stray_capacitance` | 0.000000000003 F | the stray capacitance across the crystal, board and oscillator pins together |
| `CLK-8.load_tolerance` | 0.25 | how far the load may be from the crystal's CL, as a fraction of CL |
| `CLK-8.load_difference` | 0.000000000002 F | a difference from CL up to this is within what the stray capacitance leaves open |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-8` reports on it.

### `clk-8_crystal_load`

<div class="berc-sheet" markdown>
![The test schematic clk-8_crystal_load](../../assets/schematics/clk-8_crystal_load.svg#only-light){ width="2876" }
![The test schematic clk-8_crystal_load](../../assets/schematics/clk-8_crystal_load-dark.svg#only-dark){ width="2876" }
</div>

```text
  warning    CLK-8 #xjg     crystal Y1 is made for a load of 8 pF, but C1 and C2 and 3 pF of stray capacitance give it 14 pF: it runs slow, and a much too large load keeps it from starting (estimate)
                            part C1, part C2, part Y1
                            related: net /XI1, net /XO1
                            Y1 CL = 8 pF (partdb builtin:ecs/ecx-32.toml ECX-32)
                            stray capacitance = 3 pF (assumed usual stray capacitance, CLK-8 default)
                            C1 = 22p (sch clk-8_crystal_load.kicad_sch)
                            C2 = 22p (sch clk-8_crystal_load.kicad_sch)
                            fix: about 10 pF on each side, 2 × (CL - stray); measure the frequency on the board
                            input in1:11dff6b048a4be26
  warning    CLK-8 #9q9     crystal Y3 is made for a load of 18 pF, but C5 and C6 and 3 pF of stray capacitance give it 6.4 pF: it runs fast (estimate)
                            part C5, part C6, part Y3
                            related: net /XI3, net /XO3
                            Y3 CL = 18 pF (sch clk-8_crystal_load.kicad_sch)
                            stray capacitance = 3 pF (assumed usual stray capacitance, CLK-8 default)
                            C5 = 6.8p (sch clk-8_crystal_load.kicad_sch)
                            C6 = 6.8p (sch clk-8_crystal_load.kicad_sch)
                            fix: about 30 pF on each side, 2 × (CL - stray); measure the frequency on the board
                            input in1:46b01e4a5d880f80
```

<!-- berc:generated-end -->
