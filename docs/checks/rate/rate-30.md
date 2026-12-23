# `RATE-30` Film capacitor dV/dt rating below the circuit's slew

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-23, CFG-5, CFG-7, RPT-3 |

**Missing:** resonant tanks, pulse discharge, real edge times.

**Data it needs:** graph, part classes, values, rail voltages, signal following, passive roles, passive technology. **Folds in:** [`PAS-12`](../pas/pas-12.md).

<!-- berc:facts-end -->

**Looks at.** Film capacitors in snubbers at a switching node, the resistor in series, the highest rail that the node switches, and the capacitor's rated dV/dt and voltage.

**What it catches.** A film capacitor in a snubber, a resonant tank, a pulse-discharge or a gate-drive coupling position whose dV/dt (pulse rise) rating, adjusted for the actual pulse voltage, is below the slew it sees.

**Why it matters.** dV/dt limits the peak current through a metallised film's thin electrodes and their contacts; above it the contacts heat and the film self-heals repeatedly, losing capacitance until it fails. Vishay specifies the steepest allowed edge per series and lets it rise in proportion when the pulse is below the rated voltage; film-foil types take far more. A snubber across a fast SiC or GaN switch sees tens of kV/µs.

**Example.** A 10 nF metallised polyester capacitor for 250 V in series with 10 Ω at a node that switches 48 V. The capacitor sees at least 300 V/µs. Its data sheet allows 35 V/µs at 250 V, which is 182 V/µs at 48 V.

**How to check.** The check takes the node to swing by its highest rail in `edge`, 100 ns by default, which is slow for a hard-switched MOSFET. A series resistor makes the capacitor follow with the time constant R × C, so its steepest slope is `V / edge × (1 − e^(−edge / RC))`. The rated dV/dt holds at the rated voltage. At a lower one the capacitor stands more, in proportion to `Urated / V`. Each order code whose limit is below the slope is reported. The length of the edge is an assumption, so a finding is an estimate until the project sets `edge`.

The check says nothing about a capacitor without a stated `dv_dt` in the part data, or at a node whose rails have no known voltage. Resonant tanks and pulse discharge circuits are not covered.

**Fix.** A pulse-rated polypropylene series or a film-foil construction, or a slower edge.

**References.** Keys of the [PAS page](../pas/index.md) reference list: VIS-FILM (du/dt definition and scaling).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-30"]`, or for one run with `--set RATE-30.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-30.edge` | 100 ns | how long a switched node takes from one end of its swing to the other; the default is slow for a MOSFET |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-30` reports on it.

### `rate-30_film_slew`

<div class="berc-sheet" markdown>
![The test schematic rate-30_film_slew](../../assets/schematics/rate-30_film_slew.svg#only-light){ width="2750" }
![The test schematic rate-30_film_slew](../../assets/schematics/rate-30_film_slew-dark.svg#only-dark){ width="2750" }
</div>

```text
  warning    RATE-30 #spq   C1 damps a node that switches the 48 V of +48V and sees at least 303 V/µs through R1 of 10 Ω: C1 MKS4F021002B stands 182 V/µs at that voltage (estimate) (also PAS-12)
                            part C1
                            related: net +48V, part R1
                            +48V voltage = 48 V (derived voltage from the net name)
                            switching edge = 100 ns (assumed RATE-30.edge)
                            C1 MKS4F021002B rated dV/dt = 35 V/µs (partdb builtin:wima/mks4.toml MKS4F0 10 nF to 22 nF dv_dt)
                            C1 MKS4F021002B rated voltage = 250 V (partdb builtin:wima/mks4.toml MKS4F0 10 nF to 22 nF rated_voltage)
                            fix: a pulse-rated polypropylene film or a C0G (NP0) ceramic capacitor, or more resistance in series
                            input in1:866bb9383924c543
```

<!-- berc:generated-end -->
