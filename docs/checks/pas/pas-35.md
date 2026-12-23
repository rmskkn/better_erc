# `PAS-35` Ferrite bead feeding a low-ESR ceramic-only load: undamped resonance

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23, NET-24, RPT-9 |

**Missing:** peaking without a known converter frequency; real impedance curves.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data, passive roles, passive technology. **Folds in:** [`DEC-4`](../dec/dec-4.md), [`DEC-9`](../dec/dec-9.md).

<!-- berc:facts-end -->

**Looks at.** The bead's inductance or impedance, the capacitors on its load side and what they are made of, the switching frequency of the converter in front of it.

**What it catches.** A ferrite bead between a supply and a load whose only decoupling is low-ESR ceramics, without a damping element (a series resistor, a lossy capacitor, a resistor across the bead).

**Why it matters.** Below its resistive band the bead is an inductance; with the MLCCs it forms an LC with almost no damping. At the resonance the filter amplifies instead of attenuating: ADI's measurements show peaks of about 10 to 15 dB, and a peak at a nearby converter's switching frequency makes the "filtered" rail noisier than the unfiltered one. DC bias lowers the bead's inductance and moves the peak up. `DEC-4` is the general caution, `DEC-9` the DC current.

**Example.** A 60 Ω bead feeding an ADC's AVDD with one 100 nF MLCC, from a 2.2 MHz buck: about 0.1 µH and 100 nF resonate at 1.6 MHz without current, and at 3 MHz when the load current leaves 30 % of the inductance. The buck's frequency is in between.

**How to check.** For beads in role `RailFilter`, compute the resonance from the bead's low-frequency inductance (at the rail's DC current) and the load-side capacitance, and report when no damping element exists and the resonance falls in a range with a known noise source (a converter's frequency).

better_erc (`erc_checks/src/pas/pas_35.rs`) judges beads between the output of a switching converter with a known frequency and a rail that no other converter makes. Every capacitor from that rail to ground has to be a ceramic one by its order code, part data or footprint. A resistor across the bead, a resistor up to 10 Ω (`damping_max`) in series with a capacitor of at least the capacitance of the others (a chosen value), or a capacitor of another or unknown kind keeps the check quiet. The inductance is the one stated for the bead, else its impedance at 100 MHz taken as inductive. The resonance is a range: from the full inductance to the 30 % (`inductance_left`) that a DC current of a fifth of the rating leaves. The finding comes when the converter's frequency lies in this range, or so close to it that the filter doubles the ripple (`gain`). A resonance that meets no converter is `DEC-4`'s.

The defaults of `gain` and `damping_max` are chosen values: no source states them.

**Fix.** A series resistor of about the characteristic impedance with the capacitor, a resistor across the bead, an electrolytic or polymer capacitor with ESR, or a different bead.

**References.** Analog Devices AN-1368, Ferrite Bead Demystified, DC bias current considerations and LC resonance effects ([analog.com](https://www.analog.com/media/en/technical-documentation/application-notes/AN-1368.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-35"]`, or for one run with `--set PAS-35.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-35.gain` | 2 | how many times the filter may amplify the converter's ripple |
| `PAS-35.inductance_left` | 0.3 | the part of a bead's inductance that is left at a fifth of its rated current |
| `PAS-35.damping_max` | 10 Ω | the largest resistor in series with a capacitor that counts as damping |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-35` reports on it.

### `pas-35_undamped_beads`

<div class="berc-sheet" markdown>
![The test schematic pas-35_undamped_beads](../../assets/schematics/pas-35_undamped_beads.svg#only-light){ width="2704" }
![The test schematic pas-35_undamped_beads](../../assets/schematics/pas-35_undamped_beads-dark.svg#only-dark){ width="2704" }
</div>

```text
  warning    PAS-35 #h9s    FB1 resonates with the ceramic C11 on +3V3_A between 1.63 MHz and 2.97 MHz, by its DC current, and nothing damps it: the ripple of U1 at 2.2 MHz gets larger on +3V3_A than on +3V3 (estimate) (also DEC-4)
                            net +3V3_A, part FB1
                            related: net +3V3, part C11, part U1
                            FB1 impedance at 100 MHz = 60 Ω (sch pas-35_undamped_beads.kicad_sch)
                            FB1 inductance = 95.5 nH (assumed the impedance at 100 MHz is all inductive)
                            inductance left with a DC current = 0.3× (assumed PAS-35.inductance_left)
                            capacitance on +3V3_A = 100 nF (derived C11 together)
                            U1 switching frequency = 2.2 MHz (datasheet DS5760-04 p. 10)
                            fix: a capacitor with some series resistance beside the ceramic ones (or a small resistor in series with one of several times their value), or so much more capacitance that the resonance is far below the converter's frequency
                            input in1:582c12ccf9c6b78d
  warning    PAS-35 #wc8    FB7 resonates with the ceramic C71 on +3V3_G between 1.63 MHz and 2.97 MHz, by its DC current, and nothing damps it: the ripple of U1 at 2.2 MHz gets larger on +3V3_G than on +3V3 (estimate) (also DEC-4)
                            net +3V3_G, part FB7
                            related: net +3V3, part C71, part U1
                            FB7 impedance at 100 MHz = 60 Ω (sch pas-35_undamped_beads.kicad_sch)
                            FB7 inductance = 95.5 nH (assumed the impedance at 100 MHz is all inductive)
                            inductance left with a DC current = 0.3× (assumed PAS-35.inductance_left)
                            capacitance on +3V3_G = 100 nF (derived C71 together)
                            U1 switching frequency = 2.2 MHz (datasheet DS5760-04 p. 10)
                            fix: a capacitor with some series resistance beside the ceramic ones (or a small resistor in series with one of several times their value), or so much more capacitance that the resonance is far below the converter's frequency
                            input in1:582c12ccf9c6b78d
```

<!-- berc:generated-end -->
