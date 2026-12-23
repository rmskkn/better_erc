# `CLK-2` HS crystal capacitors should be high frequency rated

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on netlist (MPN field |

**Data it needs:** graph, part classes, values, rails, passive roles, passive technology.

<!-- berc:facts-end -->

**Looks at.** The dielectric and tolerance of each order code of the load capacitors.

**What it catches.** Crystal load capacitors that are not class 1 (C0G/NP0) ceramics: X7R, X5R or Y5V parts, or tolerances worse than ±5 %.

**Why it matters.** The load capacitance sets the crystal's frequency (pullability is tens of ppm per pF, AN2867 §3.7). Class 2 dielectrics change capacitance with temperature, voltage and age by percent, not ppm, and have more loss at high frequency: the frequency drifts and the oscillator's margin shrinks.

**Example.** 12 pF X7R capacitors (±10 %, −15 % over temperature) on a 25 MHz Ethernet crystal with 30 ppm/pF pullability: a few pF of drift is enough to push the clock outside the ±50 ppm budget (`CLK-19`).

**How to check.** For each capacitor from a crystal's net to ground, take the dielectric and the tolerance from its MPNs, its `Dielectric` and `Tolerance` fields, or its value. Report a class 2 or 3 ceramic, and a tolerance above `tolerance` (5 %) that is also more than `tolerance_farads` (0.5 pF), because a small capacitor is off by little in farads. One finding covers the capacitors of a crystal.

Both limits are chosen values: ±5 % is the usual grade of a C0G capacitor, and AN2867 §3.7 counts with it.

**Fix.** C0G/NP0, ±5 % or better; AN2867's example and Raspberry Pi's reference design both use C0G.

**References.** AN2867 §3.7; RP2350 HW appendix A (C0G load capacitors); Wikipedia, Ceramic capacitor (class 1) [en.wikipedia.org/wiki/Ceramic_capacitor](https://en.wikipedia.org/wiki/Ceramic_capacitor).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-2"]`, or for one run with `--set CLK-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-2.tolerance` | 5 % | the widest tolerance of a crystal's load capacitors |
| `CLK-2.tolerance_farads` | 0.0000000000005 F | a tolerance up to this is accepted whatever its share of a small capacitor |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-2` reports on it.

### `clk-2_load_capacitors`

<div class="berc-sheet" markdown>
![The test schematic clk-2_load_capacitors](../../assets/schematics/clk-2_load_capacitors.svg#only-light){ width="1000" }
![The test schematic clk-2_load_capacitors](../../assets/schematics/clk-2_load_capacitors-dark.svg#only-dark){ width="1000" }
</div>

```text
  warning    CLK-2 #c83     C1 and C2 (X7R ceramic) load the crystal Y1, whose frequency follows the load capacitance
                            part C1, part C2
                            related: part Y1
                            C1 = X7R ceramic (sch clk-2_load_capacitors.kicad_sch)
                            C2 = X7R ceramic (sch clk-2_load_capacitors.kicad_sch)
                            fix: C0G (NP0) capacitors of ±5 % or better
                            input in1:053debcc8deb6e94
  warning    CLK-2 #5hm     C5 (±10 %) loads the crystal Y3, whose frequency follows the load capacitance
                            part C5
                            related: part Y3
                            C5 = ±10 % (sch clk-2_load_capacitors.kicad_sch)
                            fix: C0G (NP0) capacitors of ±5 % or better
                            input in1:dd47770181d1c3cc
```

<!-- berc:generated-end -->
