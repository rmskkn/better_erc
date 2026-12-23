# `PAS-9` Passive that sings: audio-band excitation of a class 2 ceramic or an open-core inductor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-2, CFG-5 |

**Missing:** PWM dimming, motor drives, class D, pulsed loads.

**Data it needs:** graph, part classes, values, rail voltages, part data, passive roles, passive technology.

<!-- berc:facts-end -->

**Looks at.** `light_load_skips` in the [part data](../../part-database.md) of a converter, the dielectric, case size and series of its input and output capacitors, the shielding of its inductor, and `audio` under `[intent]` in the [project file](../../project-file.md).

**What it catches.** Class 2 MLCCs and unshielded or drum-core inductors that carry ripple in the audio band: the outputs of converters that enter PFM or burst mode at light load, PWM dimming and motor drive at audio frequencies, class-D amplifier outputs, rails feeding pulsed loads (a GSM modem's 217 Hz bursts).

**Why it matters.** Class 2 ceramics change their dimensions with voltage (electrostriction) and bend the board; inductors' windings and cores move with the current. At audio frequencies this is heard as a whine or buzz: a product defect in consumer devices, and a sign of stress.

**Example.** A buck converter in pulse-skipping mode at 3 kHz at standby with 22 µF 1206 X5R output capacitors: the board hums in a quiet room.

**How to check.** The check takes the converters whose part data says that they leave out pulses at light load. For each it reports in one finding the class 2 and 3 ceramics in the roles `InputCap` and `OutputCap` that are not of a low-acoustic-noise series, and a `PowerInductor` without a shield.

Without a word on `audio` in the project file it is a suggestion and names only capacitors at least as long as `case_length` (3 mm, so 1206 and larger). With `audio = true` it is a warning and covers every size, because a whine is a product defect there. With `audio = false` nothing is reported. PWM dimming, motor drives, class-D outputs and pulsed loads are not recognized.

The default of `case_length` is a chosen value: no source states it.

**Fix.** Forced PWM above 20 kHz, low-acoustic-noise MLCC series (Murata ZRA, ZRB, or KRM and KR3 with metal terminals), polymer or tantalum capacitors in the worst spot, moulded composite inductors.

**References.** TI-SSZTB09; MUR-NOISE; WE118 and TI946 (inductors, light-load ripple frequencies).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-9"]`, or for one run with `--set PAS-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-9.case_length` | 3 mm | the length of the ceramic capacitors that are reported on a board whose intent does not mention audio; smaller ones bend the board less |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-9` reports on it.

### `pas-9_singing_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-9_singing_capacitors](../../assets/schematics/pas-9_singing_capacitors.svg#only-light){ width="962" }
![The test schematic pas-9_singing_capacitors](../../assets/schematics/pas-9_singing_capacitors-dark.svg#only-dark){ width="962" }
</div>

```text
  suggestion PAS-9 #z6s     U1 leaves out pulses at light load, so its ripple comes into the audible band, where C1 (X5R ceramic) can be heard
                            part C1, part U1
                            C1 = X5R ceramic (sch pas-9_singing_capacitors.kicad_sch)
                            U1 skips pulses at light load = SNVSA49B section 7.3.3 p. 8, Eco-mode (partdb builtin:ti/lv2862.toml LV2862)
                            fix: forced PWM above 20 kHz, a ceramic capacitor of a low acoustic noise series or a polymer one, a shielded or moulded inductor
                            input in1:475c37cbd08d3745
```

PAS-9 also fires on the test schematics of other checks: `pas-16_ceramic_bulk`.

<!-- berc:generated-end -->
