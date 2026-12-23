# `ANA-23` Sense path through copper or a high-TCR part, or not from Kelvin points

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-10, TOOL-2 |

**Missing:** four-terminal shunts, copper as the shunt, net ties the current flows through.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, layout. **Folds in:** [`ANA-4`](ana-4.md).

<!-- berc:facts-end -->

**Looks at.** The shunts that an IC measures across, the parts between each shunt and the inputs, and on the board the tracks and zone fills from the shunt's pads to the sense lines and to whatever takes the current.

**What it catches.** A current measurement whose sense voltage includes copper (a trace used as the shunt, or a stretch of trace or plane between the shunt pad and the sense connection) or a part with a high temperature coefficient (a ferrite, a 0 Ω jumper, a fuse), or whose sense lines leave from the power pads instead of the shunt's Kelvin terminals.

**Why it matters.** Copper changes its resistance by about 0.39 % per °C: a sense path with copper in it reads 20 % high after a 50 °C rise. A 0 Ω jumper is tens of milliohms with a loose tolerance, comparable to the shunt itself. Where the sense lines attach to the pad matters too: at 5 mΩ, the solder joint and the pad edge are a measurable share.

**Example.** A 1 mΩ shunt whose sense lines connect to the wide power copper 3 mm from the pads: 0.3 mΩ of copper in series, a 30 % error that grows 0.39 % per °C as the board warms. On a four-terminal shunt the sense pads are separate and the error is gone.

**How to check.** Shunts of a regulator or load switch are left out: they only limit a current. In the netlist, a ferrite, fuse, inductor or resistor below 1 Ω between the shunt and the input is reported when a load or supply is behind it too. On the board, the copper of each end is followed from the pad of the shunt to the connectors, supply pins and other parts that carry the current, and to the place where the sense line starts. A line that starts at copper the current flows through is reported when that copper adds more than `share` to the shunt: the squares of the tracks at the thickness in the stackup (else `copper`), and for a pour the least that the current meets as it spreads out from the pad. Below `inner_edge_max`, a line of its own that leaves a pad on the side away from the other pad is a suggestion. An end with a zone that was never filled is not judged. Shunts with four terminals, and copper used as the shunt itself, need a look by eye.

The defaults of `share`, `inner_edge_max`, and `copper` are chosen values, not datasheet figures.

**Fix.** Sense from the shunt's Kelvin pads or the inner edge of its pads with dedicated tracks, use four-terminal shunts at low values, keep jumpers and ferrites out of the sense path, and avoid copper shunts where accuracy matters.

**References.** INA181 §8.4.1 (Kelvin connection); Wikipedia, Four-terminal sensing; Wikipedia, Electrical resistivity and conductivity (temperature coefficient of annealed copper 3.93 × 10⁻³ /K); `ANA-4`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-23"]`, or for one run with `--set ANA-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-23.share` | 2 % | how much of the shunt's value the copper between the shunt and its sense line may add |
| `ANA-23.inner_edge_max` | 0.01 Ω | below this value the sense lines leave from the inner edges of the shunt's pads |
| `ANA-23.copper` | 35 µm | the thickness of the copper on layers whose thickness the board file does not state |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-23` reports on it.

### `ana-23_kelvin_lines`

<div class="berc-sheet" markdown>
![The test schematic ana-23_kelvin_lines](../../assets/schematics/ana-23_kelvin_lines.svg#only-light){ width="2576" }
![The test schematic ana-23_kelvin_lines](../../assets/schematics/ana-23_kelvin_lines-dark.svg#only-dark){ width="2576" }
</div>

```text
  warning    ANA-23 #hy9    U1 does not measure right across the 5 mΩ shunt R1: the line from pad 1 starts 4 mm away from it on /IN_1, where the current flows: at least 995 µΩ of copper is measured too, 20 % of the shunt (estimate)
                            part R1
                            related: net /IN_1, part U1
                            start of the line at pad 1 = x 103.75 y 100 (pcb ana-23_kelvin_lines.kicad_pcb)
                            share = 2 % (derived ANA-23 default)
                            copper thickness = 35 µm (assumed ANA-23.copper)
                            fix: sense lines of their own from the inner edges of the shunt's pads, or from the sense pads of a shunt with four terminals, with nothing in them that carries the current
                            input in1:13477277c984815c
  warning    ANA-23 #k0m    U3 does not measure right across the 5 mΩ shunt R3: FB1 at pad 2 carries the current too, between the shunt and the input (estimate)
                            part R3
                            related: part FB1, part U3
                            share = 2 % (derived ANA-23 default)
                            copper thickness = 35 µm (assumed ANA-23.copper)
                            fix: sense lines of their own from the inner edges of the shunt's pads, or from the sense pads of a shunt with four terminals, with nothing in them that carries the current
                            input in1:20cc613666801f09
  suggestion ANA-23 #hdm    U2 does not measure right across the 5 mΩ shunt R2: the line from pad 1 leaves at its outer edge, so the current through the pad is measured too (estimate)
                            part R2
                            related: part U2
                            start of the line at pad 1 = x 107.8 y 120.6 (pcb ana-23_kelvin_lines.kicad_pcb)
                            copper thickness = 35 µm (assumed ANA-23.copper)
                            fix: sense lines of their own from the inner edges of the shunt's pads, or from the sense pads of a shunt with four terminals, with nothing in them that carries the current
                            input in1:e9705f2f98fb51b7
```

<!-- berc:generated-end -->
