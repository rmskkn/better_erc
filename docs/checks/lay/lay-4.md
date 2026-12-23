# `LAY-4` Check stackup

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-3 |

**Missing:** the distance between layers.

**Data it needs:** graph, rails, layout.

<!-- berc:facts-end -->

**Looks at.** The copper layers of the board file in their order, the outlines and nets of the zones on each, and the length of the tracks on each.

**What it catches.** A board of four copper layers or more on which signals run on a layer without a ground plane on a layer next to it: a 4-layer board with a power plane between ground and the bottom signals, or signals beside a plane that is split into several supplies. The recommendation for four layers is signal, ground, ground, signal (SGGS).

**Why it matters.** A signal's return current flows in the plane next to it. If that plane is a power plane, or a plane cut into several rails, the return path detours around the splits and through decoupling capacitors, and the loop radiates and couples. Two ground planes give every signal layer a solid adjacent reference; power is routed as wide traces or pours on the signal layers. It costs nothing at fabrication and saves EMC respins.

**Example.** A 4-layer board stacked signal / ground / 3.3 V / signal, with the 3.3 V plane split into 3.3 V, 1.8 V and 5 V areas: bottom-layer signals that cross the splits have no continuous return. With SGGS the same board has a solid reference under every layer.

**How to check.** A layer is a signal layer if it carries at least `signal_share` of the board's track length, and a ground plane if ground zones cover at least `plane_share` of the area between the pads of the board. Where zones overlap, the one with the higher priority counts. Each signal layer needs a ground plane on the layer above or below. A board on which no layer has a plane yet is not reported. The distances between the layers are not judged. The 50 % of `plane_share` and the 10 % of `signal_share` are chosen values.

**Fix.** For 4 layers, SGGS with power on the outer layers as pours and wide traces; for more layers, every signal layer next to a ground plane.

**References.** Eric Bogatin interviewed by Robert Feranec, *Do You Really Need Power Planes? Are you sure?* (video, linked in the catalogue: [youtu.be/kdCJxdR7L_I](https://youtu.be/kdCJxdR7L_I)); Ott chapter 16; KiCad PCB "Configuring board stackup and physical parameters".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-4"]`, or for one run with `--set LAY-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-4.plane_share` | 0.5 | share of the board that ground zones cover on a layer that counts as a ground plane |
| `LAY-4.signal_share` | 0.1 | share of the board's track length from which a layer counts as a signal layer |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-4` reports on it.

### `lay-4_split_power_plane`

<div class="berc-sheet" markdown>
![The test schematic lay-4_split_power_plane](../../assets/schematics/lay-4_split_power_plane.svg#only-light){ width="1131" }
![The test schematic lay-4_split_power_plane](../../assets/schematics/lay-4_split_power_plane-dark.svg#only-dark){ width="1131" }
</div>

```text
  suggestion LAY-4 #04e     the signals on B.Cu have no ground plane on a layer next to them: In2.Cu is filled with /+5V and /+3V3
                            board lay-4_split_power_plane
                            related: net /+3V3, net /+5V
                            B.Cu share of the track length = 43 % (pcb lay-4_split_power_plane.kicad_pcb)
                            In2.Cu share under ground zones = -0 % (pcb lay-4_split_power_plane.kicad_pcb)
                            fix: give each signal layer a ground plane next to it (signal, ground, ground, signal on four layers) and route the supplies as wide tracks and areas on the signal layers
                            input in1:4c651eed787a22c1
```

<!-- berc:generated-end -->
