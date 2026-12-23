# `PAS-12` Class 2 ceramic or polyester film in a high-dV/dt or high-AC-current position

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-6, NET-23, NET-24 |

**Missing:** resonant, class-D and dropper capacitors.

**Data it needs:** graph, part classes, values, rail voltages, signal following, passive roles, passive technology. **Folds in:** [`RATE-25`](../rate/rate-25.md).

<!-- berc:facts-end -->

**Looks at.** The capacitor's role (snubber), what each of its order codes is made of, and the highest rail that the damped node switches.

**What it catches.** X7R and other class 2 ceramics or PET (polyester) film capacitors in RC snubbers across switches and diodes, resonant capacitors of LLC and other resonant converters, class-D output filters, and capacitive droppers on mains.

**Why it matters.** These positions carry large AC currents at high frequency. Class 2 ceramics have a dissipation factor of a few percent and lose capacitance with AC voltage; PET film's loss rises with frequency and temperature. The part heats, its value moves (detuning a resonant tank), and it fails early. C0G and polypropylene have losses a hundred times lower.

**Example.** A 1 nF X7R snubber across a flyback's primary switch: it runs hot and its capacitance falls with the 400 V ringing, so the snubber damps less than designed.

**How to check.** For the capacitors in the role `Snubber`, the check takes the highest rail around the switching node: the input and output of its converter, the rail on the other side of the snubber, or the one behind an inductor. From `swing` on (30 V by default) it reports class 2 and 3 ceramics and polyester film. The losses grow with the square of the voltage, so an X7R snubber on a 12 V converter is not reported. A node whose rails have no known voltage is not judged. The dV/dt and ripple ratings themselves are `RATE-30` and `RATE-25`.

Resonant capacitors, class-D output filters and capacitive droppers are not recognized.

The default of `swing` is a chosen value: no source states it.

**Fix.** C0G/NP0 ceramics (high-voltage C0G series exist) or polypropylene film.

**References.** VIS-FILM; KEM-X7R and KEM-C0G (dissipation factor).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-12"]`, or for one run with `--set PAS-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-12.swing` | 30 V | the swing of a switched node from which the losses of its snubber capacitor matter; they grow with its square |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-12` reports on it.

### `pas-12_snubbers`

<div class="berc-sheet" markdown>
![The test schematic pas-12_snubbers](../../assets/schematics/pas-12_snubbers.svg#only-light){ width="1074" }
![The test schematic pas-12_snubbers](../../assets/schematics/pas-12_snubbers-dark.svg#only-dark){ width="1074" }
</div>

```text
  warning    PAS-12 #fsn    C1 (X7R ceramic) is a snubber capacitor at a node that switches the 48 V of +48V or more: the losses of such a dielectric heat it, and its capacitance falls with the voltage
                            part C1
                            related: net +48V
                            C1 = X7R ceramic (sch pas-12_snubbers.kicad_sch)
                            +48V voltage = 48.0 V (derived voltage from the net name)
                            fix: a C0G (NP0) ceramic of the voltage rating, or a polypropylene film capacitor
                            input in1:ea785a0db6ebfbb7
  warning    PAS-12 #7yg    C4 (X7R ceramic as CL10B471KB8NNNC) is a snubber capacitor at a node that switches the 48 V of +48V or more: the losses of such a dielectric heat it, and its capacitance falls with the voltage
                            part C4
                            related: net +48V
                            C4 = X7R ceramic (datasheet Samsung Electro-Mechanics, Multilayer Ceramic Capacitors catalog (Jan 2024), Part Numbering, p. 6-8)
                            +48V voltage = 48.0 V (derived voltage from the net name)
                            fix: a C0G (NP0) ceramic of the voltage rating, or a polypropylene film capacitor
                            input in1:a20f06f0498b72d6
```

PAS-12 also fires on the test schematics of other checks: `rate-30_film_slew`.

<!-- berc:generated-end -->
