# `PAS-32` Unshielded or semi-shielded power inductor near circuits sensitive to magnetic fields

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-23, NET-24, TOOL-3 |

**Missing:** audio inputs, other inductors, the winding direction, designs without a board file; a board where shielding is the only passive fact known.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology, layout.

<!-- berc:facts-end -->

**Looks at.** The shielding of the inductors of switching converters, and the distance on the board from each to crystals, magnetic sensors, microphones and shunts that an IC measures across.

**What it catches.** Unshielded (drum, bobbin) or semi-shielded power inductors on boards with circuits a stray magnetic field disturbs: Hall sensors and current sensors, audio and microphone inputs, crystals, reed switches, current-sense loops, other inductors.

**Why it matters.** An open core's field returns through the air around it, couples into nearby loops and radiates. Würth: unshielded inductors are generally the worst offenders for EMI; semi-shielded parts suit boards where nothing nearby is very sensitive. A switching inductor's field also induces audible noise in audio paths and offsets in Hall sensors.

**Example.** A drum-core buck inductor 5 mm from a Hall current sensor: an offset that changes with the converter's load.

**How to check.** The shielding comes from the order code, the description or a drum core footprint; an inductor whose shielding nothing states is not judged. An unshielded one nearer than `unshielded` to a sensitive part is reported, and a semi-shielded one nearer than `semi_shielded`, from pad edge to pad edge. Magnetic sensors (Hall, magnetometer, reed, compass) and microphones are known by the description of the part or its symbol. Audio inputs, other inductors and the direction of the winding need a look by eye. Without a board file the check does not run.

The defaults of `unshielded` and `semi_shielded` are chosen values: no source states them.

**Fix.** A shielded or moulded inductor, more distance, or orientation that keeps the winding start on the switching node.

**References.** WE047; WE118.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-32"]`, or for one run with `--set PAS-32.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-32.unshielded` | 10 mm | how far an unshielded inductor stays from a sensitive part, from pad edge to pad edge |
| `PAS-32.semi_shielded` | 5 mm | how far a semi-shielded inductor stays from a sensitive part, from pad edge to pad edge |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-32` reports on it.

### `pas-32_stray_fields`

<div class="berc-sheet" markdown>
![The test schematic pas-32_stray_fields](../../assets/schematics/pas-32_stray_fields.svg#only-light){ width="2569" }
![The test schematic pas-32_stray_fields](../../assets/schematics/pas-32_stray_fields-dark.svg#only-dark){ width="2569" }
</div>

```text
  warning    PAS-32 #hfa    the unshielded power inductor L1 is 6 mm from the crystal Y1: its stray field reaches them
                            part L1
                            related: part Y1
                            shielding = unshielded (sch pas-32_stray_fields.kicad_sch)
                            positions = pad edge to pad edge (pcb pas-32_stray_fields.kicad_pcb)
                            distance = at least 10 mm (derived PAS-32 default)
                            fix: a shielded or moulded inductor, or more distance
                            input in1:9d06699d19121cb4
  warning    PAS-32 #pq6    the semi-shielded power inductor L2 is 3 mm from the magnetic sensor U5: its stray field reaches them
                            part L2
                            related: part U5
                            shielding = semi-shielded (sch pas-32_stray_fields.kicad_sch)
                            positions = pad edge to pad edge (pcb pas-32_stray_fields.kicad_pcb)
                            distance = at least 5 mm (derived PAS-32 default)
                            fix: a shielded or moulded inductor, or more distance
                            input in1:eb2ff621bb4ce18c
```

<!-- berc:generated-end -->
